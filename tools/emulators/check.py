#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Frozen host references. Network access exists only in explicit fetch command."""
import argparse
import csv
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import urllib.parse
import urllib.request

ROOT = Path(__file__).resolve().parents[2]
HERE = ROOT / "tools/emulators"
OUT = ROOT / "target/emulators"
VENDOR = ROOT / "tools/emulators/reference"


def run(args, **kwargs):
    return subprocess.run([str(a) for a in args], check=True, timeout=180, **kwargs)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def verify_sources():
    for name, expected in json.loads((HERE / "sources.sha256.json").read_text()).items():
        if digest((ROOT / name).read_bytes()) != expected:
            raise RuntimeError(f"frozen input changed: {name}")


def commands(core, directory, sanitize=False, unit=False):
    flags = ["-std=gnu11", "-O1" if sanitize else "-O2", "-g", "-fno-strict-aliasing"]
    if sanitize:
        flags += ["-fsanitize=address,undefined", "-fno-sanitize-recover=all", "-fno-omit-frame-pointer"]
    if core == "gb":
        base = VENDOR / "walnut"
        apu = base / "examples/sdl2/minigb_apu"
        sources = [HERE / "gb_reference.c", apu / "minigb_apu.c"]
        flags += ["-DMINIGB_APU_AUDIO_FORMAT_S16SYS", "-DWALNUT_GB_USE_INTRINSICS=0",
                  "-I" + str(base), "-I" + str(apu)]
    else:
        base = VENDOR / "nes"
        sources = sorted((base / "src").rglob("*.c"))
        if unit:
            for subdir in ["runner", "unit", "stress"]:
                sources += sorted((base / "test" / subdir).glob("*.c"))
            flags += ["-I" + str(base / "test/runner"), "-I" + str(base / "test/unit")]
            flags += ["-DNES_TEST_MODE=1", "-DNES_ENABLE_EXPANSION_AUDIO=1"]
        else:
            sources = [p for p in sources if p.name != "nes_test.c"]
            sources += [HERE / "nes_reference.c"]
            flags += ["-I" + str(HERE)]
        flags += ["-I" + str(base / "inc")]
    directory.mkdir(parents=True, exist_ok=True)
    entries = []
    for i, source in enumerate(sources):
        args = [os.environ.get("CC", "clang"), *flags, "-c", str(source), "-o", str(directory / f"{i}.o")]
        entries.append(dict(directory=str(ROOT), file=str(source), arguments=args))
    (directory / "compile_commands.json").write_text(json.dumps(entries, indent=2) + "\n")
    return entries


def build(core, sanitize=False, unit=False):
    directory = OUT / (core + ("-unit" if unit else "") + ("-san" if sanitize else ""))
    entries = commands(core, directory, sanitize, unit)
    log = directory / "build.log"
    with log.open("w") as stream:
        # Compile together for speed; keep per-TU database for C2Rust.
        args = entries[0]["arguments"][:-4]
        args += [e["file"] for e in entries] + ["-o", str(directory / "reference")]
        try:
            run(args, stdout=stream, stderr=subprocess.STDOUT)
        except subprocess.CalledProcessError:
            raise RuntimeError(f"C build failed: {log}") from None
    return directory / "reference"


def fetch(fixtures):
    directory = OUT / "fixtures"
    directory.mkdir(parents=True, exist_ok=True)
    for case in fixtures:
        path = directory / case["file"]
        if path.exists() and digest(path.read_bytes()) == case["sha256"]:
            continue
        print("fetch", case["id"], flush=True)
        url = urllib.parse.quote(case["url"], safe=":/%")
        with urllib.request.urlopen(url, timeout=60) as response:
            data = response.read()
        if digest(data) != case["sha256"]:
            raise RuntimeError(f"download checksum mismatch: {case['id']}")
        path.write_bytes(data)


def difference(expected, actual):
    for i, (left, right) in enumerate(zip(expected.splitlines(), actual.splitlines()), 1):
        if left != right:
            return f"checkpoint {i}: expected {left!r}, got {right!r}"
    if expected != actual:
        return f"trace length changed: {len(expected)} -> {len(actual)} bytes"
    return None


def check_case(binary, case, directory):
    fixture = OUT / "fixtures" / case["file"]
    if digest(fixture.read_bytes()) != case["sha256"]:
        raise RuntimeError(f"fixture checksum mismatch: {fixture}")
    image = directory / (case["id"] + ".raw")
    args = [binary, fixture, str(case["frames"])]
    if case["core"] == "gb":
        args += [image]
    result = subprocess.run([str(a) for a in args], timeout=180, capture_output=True)
    trace, serial = result.stdout, result.stderr
    (directory / (case["id"] + ".trace")).write_bytes(trace)
    (directory / (case["id"] + ".serial")).write_bytes(serial)
    if result.returncode:
        raise RuntimeError(f"runner exit {result.returncode}; see {directory / (case['id'] + '.serial')}")
    if len(trace.splitlines()) != case["frames"]:
        raise RuntimeError("wrong frame count")
    repeat = run(args, capture_output=True)
    mismatch = difference(trace, repeat.stdout)
    if mismatch or serial != repeat.stderr:
        raise RuntimeError("nondeterministic output: " + str(mismatch))
    # Negative control uses same comparator as differential replay.
    lines = trace.splitlines(keepends=True)
    fields = lines[0].split()
    index = 2 if case["core"] == "gb" else 5  # AF / P contains CPU flags.
    fields[index] = f"{int(fields[index], 16) ^ 0x10:0{len(fields[index])}x}".encode()
    altered = b" ".join(fields) + b"\n" + b"".join(lines[1:])
    if not difference(trace, altered):
        raise RuntimeError("comparator accepted deliberate corruption")
    protocol = case["protocol"]
    if protocol == "gb-memory":
        passed = b"status=0 " in serial
    elif protocol == "gb-serial":
        passed = b"Passed" in serial and b"Failed" not in serial
    elif protocol == "nes-status":
        passed = trace.splitlines()[-1].endswith(b"00deb061")
    else:
        expected = (HERE / "expected" / (case["id"] + ".raw")).read_bytes()
        passed = image.read_bytes() == expected
    golden = HERE / "expected" / (case["id"] + ".trace")
    mismatch = difference(golden.read_bytes(), trace)
    if mismatch:
        raise RuntimeError(mismatch)
    return dict(id=case["id"], passed=passed, required=case["required"],
                trace_sha256=digest(trace), serial_sha256=digest(serial), frames=case["frames"])


def check(fixtures, consoles, sanitize, candidate):
    failures = []
    results = []
    for core in consoles:
        binary = Path(candidate).resolve() if candidate else build(core, sanitize)
        suffix = ("-candidate-" + Path(candidate).resolve().parent.name) if candidate else ""
        directory = OUT / (core + suffix + ("-san" if sanitize else ""))
        directory.mkdir(parents=True, exist_ok=True)
        (directory / "sizes.txt").write_bytes(run([binary, "--sizes"], capture_output=True).stdout)
        for case in fixtures:
            if case["core"] != core:
                continue
            try:
                result = check_case(binary, case, directory)
            except (RuntimeError, OSError, subprocess.SubprocessError) as error:
                result = dict(id=case["id"], passed=False, required=case["required"], error=str(error))
            results.append(result)
            label = "PASS" if result["passed"] else "FAIL" if result["required"] else "PROBE-FAIL"
            print(label, case["id"], result.get("error", ""), flush=True)
            if not result["passed"] and result["required"]:
                failures.append(case["id"])
        if core == "nes" and not candidate:
            binary = build("nes", sanitize, unit=True)
            report = directory / "unit.csv"
            scratch = OUT / "nes-unit-root"
            (scratch / "test/out").mkdir(parents=True, exist_ok=True)
            for target, original in [(scratch / "src", VENDOR / "nes/src"),
                                     (scratch / "test/runner", VENDOR / "nes/test/runner")]:
                if not target.exists():
                    target.symlink_to(original, target_is_directory=True)
            with (directory / "unit.log").open("w") as log:
                try:
                    run([binary, "--filter", "all", "--root", scratch, "--report", report],
                        stdout=log, stderr=subprocess.STDOUT)
                except subprocess.SubprocessError:
                    failures.append("nes-unit")
            print("NES upstream tests:", directory / "unit.log", flush=True)
            if report.exists():
                rows = list(csv.reader(report.read_text().splitlines()))
                actual = [[r[0], r[1], r[2]] for r in rows]
                expected = json.loads((HERE / "expected/nes-unit.json").read_text())
                if actual != expected:
                    failures.append("nes-unit-membership-or-status")
    label = "-".join(consoles) + ("-candidate-" + Path(candidate).resolve().parent.name if candidate else "")
    report = OUT / (label + ("-sanitizer-results.json" if sanitize else "-results.json"))
    report.write_text(json.dumps(results, indent=2) + "\n")
    print("Report:", report)
    if failures:
        raise RuntimeError("required failures: " + ", ".join(failures))


def translate(consoles):
    tool = os.environ.get("C2RUST", "c2rust")
    version = run([tool, "transpile", "--version"], capture_output=True, text=True).stdout.strip()
    if version != "transpile 0.22.1":
        raise RuntimeError(f"expected C2Rust 0.22.1, got {version}")
    for core in consoles:
        source = OUT / core
        commands(core, source)
        output = OUT / (core + "-translated")
        output.mkdir(parents=True, exist_ok=True)
        with (output / "translate.log").open("w") as log:
            run([tool, "transpile", source / "compile_commands.json", "--fail-on-error",
                 "--binary", core + "_reference", "--output-dir", output,
                 "--overwrite-existing"], stdout=log, stderr=subprocess.STDOUT)
        manifest = output / "Cargo.toml"
        text = manifest.read_text()
        if "[workspace]" not in text:
            manifest.write_text(text + "\n[workspace]\n")
        shutil.copyfile(HERE / (core + ".Cargo.lock"), output / "Cargo.lock")
        if core == "nes":
            # C2Rust drops nes_mapper.c when its basename matches nes_mapper/.
            # Restore dispatcher module alongside generated mapper submodules.
            lib = output / "lib.rs"
            text = lib.read_text()
            marker = "pub mod nes_mapper {"
            if text.count(marker) != 1:
                raise RuntimeError("unexpected generated mapper module layout")
            text = text.replace(marker, marker + '\ninclude!("src/tools/emulators/reference/nes/src/nes_mapper.rs");', 1)
            lib.write_text(text)
        for profile in [[], ["--release"]]:
            with (output / ("release-build.log" if profile else "debug-build.log")).open("w") as log:
                run(["cargo", "build", "--offline", "--locked", "--manifest-path", manifest, "--bin", core + "_reference", *profile],
                    stdout=log, stderr=subprocess.STDOUT)
        print("Translation emitted:", output, flush=True)


def accept(fixtures, consoles):
    for core in consoles:
        manifest = ROOT / "firmware/emulators" / core / "Cargo.toml"
        if not manifest.is_file():
            raise RuntimeError(f"Rust library not created yet: {manifest}")
        target = OUT / (core + "-rust")
        for profile in ["debug", "release"]:
            args = ["cargo", "build", "--locked", "--offline", "--manifest-path", manifest,
                    "--target-dir", target, "--bin", core + "_reference"]
            if profile == "release":
                args += ["--release"]
            run(args)
            check(fixtures, [core], False, str(target / profile / (core + "_reference")))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("command", choices=["emulator-fetch", "emulator-check", "emulator-sanitize", "emulator-translate", "emulator-accept"])
    parser.add_argument("--console", choices=["gb", "nes"])
    parser.add_argument("--candidate", help="standalone Rust runner using frozen C runner CLI/output contract")
    args = parser.parse_args()
    # LeakSanitizer requires ptrace access unavailable in Codex sandbox. ASan
    # bounds/use-after-free and UBSan remain enabled, with fatal diagnostics.
    if args.command == "emulator-sanitize":
        os.environ.setdefault("ASAN_OPTIONS", "detect_leaks=0")
    if args.candidate and (not args.console or args.command not in ["emulator-check", "emulator-sanitize"]):
        parser.error("--candidate requires --console and a check command")
    OUT.mkdir(parents=True, exist_ok=True)
    verify_sources()
    fixtures = json.loads((HERE / "fixtures.json").read_text())
    consoles = [args.console] if args.console else ["gb", "nes"]
    if args.command == "emulator-fetch":
        fetch(fixtures)
    elif args.command == "emulator-translate":
        translate(consoles)
    elif args.command == "emulator-accept":
        accept(fixtures, consoles)
    else:
        check(fixtures, consoles, args.command == "emulator-sanitize", args.candidate)


if __name__ == "__main__":
    try:
        main()
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
