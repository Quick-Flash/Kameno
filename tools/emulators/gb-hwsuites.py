#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Run hardware-verified GB/GBC test suites and report coverage by area.

Source: the pinned c-sp/game-boy-test-roms release, which bundles prebuilt
suites whose expected results come from real hardware:

* Mooneye (Gekkio): register protocol; DMG-applicable tests run as DMG.
* SameSuite (LIJI): register protocol; APU tests target CPU CGB E.
* AGE (c-sp): register protocol; names list verified CGB revisions (B, C, E).
* Gambatte (sinamas): hex result drawn on screen; names give the CGB-C
  (`cgb04c`) and DMG (`dmg08`) outputs. DMG runs clear the header CGB flag,
  as a DMG ignores it, and fix the header checksum.
* Blargg dmg_sound/cgb_sound singles: result status in cartridge RAM.

`fetch` downloads and verifies the release; `run` writes per-test results to
target/emulators/gbtr/results.json and prints pass counts per area and model.
"""
import argparse
import collections
import concurrent.futures
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "target/emulators/gbtr"
RELEASE = "v7.0"
URL = f"https://github.com/c-sp/game-boy-test-roms/releases/download/{RELEASE}/game-boy-test-roms-{RELEASE}.zip"
SHA256 = "b9a9d7a1075aa35a3d07c07c34974048672d8520dca9e07a50178f5860c3832c"
SUITES = OUT / RELEASE
FIB = ("0305", "080d", "1522")
FIB_SERIAL = bytes((3, 5, 8, 13, 21, 34))
FAIL_SERIAL = bytes((0x42,)) * 6
REGISTER_FRAMES = 600
GAMBATTE_FRAMES = 15

# Mooneye model suffixes; a test with none runs on every model.
DMG_TAGS = {"G", "GS", "dmgABC", "dmgABCmgb", "dmgABCmgbS"}


def fetch():
    OUT.mkdir(parents=True, exist_ok=True)
    archive = OUT / f"game-boy-test-roms-{RELEASE}.zip"
    if not archive.is_file() or hashlib.sha256(archive.read_bytes()).hexdigest() != SHA256:
        with urllib.request.urlopen(URL, timeout=120) as response:
            data = response.read()
        if hashlib.sha256(data).hexdigest() != SHA256:
            sys.exit("download identity mismatch")
        archive.write_bytes(data)
    with zipfile.ZipFile(archive) as bundle:
        bundle.extractall(SUITES)
    print(f"Fetched and verified {RELEASE} to {SUITES}")


def area(path):
    name = str(path).lower()
    if any(k in name for k in ("speedchange", "speed-switch", "speed_change", "_ds_", "_ds.", "double")):
        return "double speed"
    if any(k in name for k in ("dma",)):
        return "dma"
    if any(k in name for k in ("interrupt", "irq", "intr", "halt", "ei_", "di_", "if_ie", "reti", "rapid_di")):
        return "interrupts"
    if any(k in name for k in ("apu", "sound", "/channel_", "audio")):
        return "audio"
    if any(k in name for k in ("timer", "tima", "div", "/tim")):
        return "timers"
    return "other"


def cases():
    """(suite, rom, model, protocol, expected) for every evaluable test."""
    found = []
    mooneye = SUITES / "mooneye-test-suite"
    for rom in sorted(mooneye.rglob("*.gb")):
        if "manual-only" in rom.parts or "utils" in rom.parts:
            continue
        tag = rom.stem.rsplit("-", 1)[1] if "-" in rom.stem else None
        if tag is None or tag in DMG_TAGS:
            found.append(("mooneye", rom, "DMG", "fib", None))
    for rom in sorted((SUITES / "same-suite").rglob("*.gb")):
        if "sgb" in rom.parts:
            continue
        tag = rom.stem.rsplit("-", 1)[1] if "-" in rom.stem else None
        model = "CGB-" + tag[3:] if tag and tag.startswith("cgb") else ("AGB" if tag == "A" else "CGB-E")
        found.append(("same-suite", rom, model, "fib", None))
    for rom in sorted((SUITES / "age-test-roms").rglob("*.gb")):
        if rom.with_suffix(".png").exists() or list(rom.parent.glob(rom.stem + "*.png")):
            continue  # screenshot-only
        tag = rom.stem.rsplit("-", 1)[1]
        if tag.startswith("cgb"):
            for revision in tag[3:]:
                found.append(("age", rom, "CGB-" + revision, "fib", None))
        elif tag.startswith("dmg"):
            found.append(("age", rom, "DMG", "fib", None))
    for rom in sorted((SUITES / "gambatte").rglob("*.gb*")):
        for model, key in (("CGB-C", "cgb04c"), ("DMG", "dmg08")):
            match = re.search(key + r"_out([0-9A-Fa-f]+)(?=[_.])", rom.name)
            if match and "audio" not in match[0]:
                found.append(("gambatte", rom, model, "hex", match[1].upper()))
    for kind in ("dmg_sound", "cgb_sound"):
        for rom in sorted((SUITES / "blargg" / kind / "rom_singles").glob("*.gb")):
            found.append(("blargg", rom, "DMG" if kind == "dmg_sound" else "CGB", "status", None))
    return found


def as_dmg(rom, scratch):
    """The same cartridge as a DMG sees it: CGB flag cleared, checksum fixed."""
    data = bytearray(rom.read_bytes())
    if data[0x143] & 0x80 == 0:
        return rom
    data[0x143] = 0
    checksum = 0
    for byte in data[0x134:0x14d]:
        checksum = (checksum - byte - 1) & 0xff
    data[0x14d] = checksum
    path = Path(scratch) / (hashlib.sha256(bytes(data)).hexdigest()[:16] + ".gb")
    path.write_bytes(data)
    return path


def decode(image, rom, digits, cgb):
    """Reads the hex digits drawn with the ROM's own font at 0x7a00."""
    font = rom[0x7a00:0x7b00]
    if len(image) != 160 * 144 * 2 or len(font) != 256:
        return None
    black, white = (0x0000, 0xffff) if cgb else (3, 0)
    value = ""
    for digit in range(digits):
        matches = []
        for nibble in range(16):
            same = True
            for y in range(8):
                low, high = font[nibble * 16 + y * 2:nibble * 16 + y * 2 + 2]
                for x in range(8):
                    shade = ((low >> (7 - x)) & 1) | (((high >> (7 - x)) & 1) << 1)
                    offset = (y * 160 + digit * 8 + x) * 2
                    pixel = int.from_bytes(image[offset:offset + 2], "little")
                    same &= pixel == (black if shade == 3 else white)
            if same:
                matches.append(f"{nibble:X}")
        value += matches[0] if len(matches) == 1 else "?"
    return value


def run_case(binary, case, scratch):
    suite, rom, model, protocol, expected = case
    path = as_dmg(rom, scratch) if model == "DMG" and suite == "gambatte" else rom
    if protocol == "hex":
        frames = GAMBATTE_FRAMES
    elif protocol == "status":
        frames = 1200  # Blargg sweep-details tests need more than 600 frames.
    else:
        frames = REGISTER_FRAMES
    image = Path(scratch) / (hashlib.sha256(f"{path}{model}".encode()).hexdigest()[:16] + ".raw")
    try:
        result = subprocess.run([str(binary), str(path), str(frames), str(image)],
                                capture_output=True, timeout=300)
    except subprocess.TimeoutExpired:
        return "timeout"
    if result.returncode != 0:
        return f"exit {result.returncode}"
    lines = result.stdout.splitlines()
    if protocol == "fib":
        # Quit routines may overwrite registers while drawing results. Prefer
        # terminal serial signatures, emitted by the hardware test protocol.
        passed = result.stderr.rfind(FIB_SERIAL)
        failed = result.stderr.rfind(FAIL_SERIAL)
        if passed >= 0 or failed >= 0:
            return "pass" if passed > failed else "fail"
        fields = lines[-1].decode().split() if lines else []
        return "pass" if tuple(fields[3:6]) == FIB else "no pass signature"
    if protocol == "status":
        status = re.search(rb"status=(\d+)", result.stderr)
        if status is None:
            return "no status"
        if status[1] == b"128":
            return "unfinished"
        return "pass" if status[1] == b"0" else f"fail (status {status[1].decode()})"
    actual = decode(image.read_bytes(), path.read_bytes(), len(expected), model != "DMG")
    return "pass" if actual == expected else f"fail ({actual})"


def run(binary, only):
    selected = [c for c in cases() if not only or c[0] in only]
    results = []
    with tempfile.TemporaryDirectory(prefix="gb-hwsuites-") as scratch:
        with concurrent.futures.ThreadPoolExecutor(os.cpu_count() or 4) as pool:
            for case, outcome in zip(selected, pool.map(lambda c: run_case(binary, c, scratch), selected)):
                suite, rom, model, protocol, expected = case
                results.append(dict(suite=suite, rom=str(rom.relative_to(SUITES)), model=model,
                                    area=area(rom.relative_to(SUITES)), result=outcome))
    (OUT / "results.json").write_text(json.dumps(results, indent=1) + "\n")
    table = collections.defaultdict(lambda: [0, 0])
    for r in results:
        key = (r["area"], r["suite"], r["model"])
        table[key][1] += 1
        table[key][0] += r["result"] == "pass"
    print(f"{'area':13} {'suite':11} {'model':7} pass/total")
    for key in sorted(table):
        passed, total = table[key]
        print(f"{key[0]:13} {key[1]:11} {key[2]:7} {passed}/{total}")
    passed = sum(r["result"] == "pass" for r in results)
    print(f"total {passed}/{len(results)}; details in {OUT / 'results.json'}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=["fetch", "run"])
    parser.add_argument("--candidate", type=Path)
    parser.add_argument("--suite", action="append", default=[])
    args = parser.parse_args()
    if args.command == "fetch":
        fetch()
    else:
        if args.candidate is None:
            parser.error("run needs --candidate")
        run(args.candidate.resolve(), set(args.suite))


if __name__ == "__main__":
    main()
