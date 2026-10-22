#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Run pinned Mooneye GB system tests against a standalone runner."""
import argparse
import hashlib
from pathlib import Path
import subprocess
import tarfile
import urllib.request

ROOT = Path(__file__).resolve().parents[2]
CACHE = ROOT / "target/emulators/mooneye"
ARCHIVE = "mts-20240926-1737-443f6e1.tar.gz"
URL = f"https://gekkio.fi/files/mooneye-test-suite/mts-20240926-1737-443f6e1/{ARCHIVE}"
ARCHIVE_SHA256 = "e5b1ed3d928d879263f5b852e4ba20514550d5bc7559775b140e8df4ab4dd4b3"
ROOT_PREFIX = "mts-20240926-1737-443f6e1/"
PASS = bytes([3, 5, 8, 13, 21, 34])
CASES = [
    "acceptance/timer/div_write.gb",
    "acceptance/timer/rapid_toggle.gb",
    "acceptance/timer/tim00.gb",
    "acceptance/timer/tim00_div_trigger.gb",
    "acceptance/timer/tim01.gb",
    "acceptance/timer/tim01_div_trigger.gb",
    "acceptance/timer/tim10.gb",
    "acceptance/timer/tim10_div_trigger.gb",
    "acceptance/timer/tim11.gb",
    "acceptance/timer/tim11_div_trigger.gb",
    "acceptance/timer/tima_reload.gb",
    "acceptance/timer/tima_write_reloading.gb",
    "acceptance/timer/tma_write_reloading.gb",
    "acceptance/intr_timing.gb",
    "acceptance/reti_intr_timing.gb",
    "acceptance/halt_ime0_ei.gb",
    "acceptance/halt_ime0_nointr_timing.gb",
    "acceptance/halt_ime1_timing.gb",
    "acceptance/halt_ime1_timing2-GS.gb",
    "acceptance/oam_dma/basic.gb",
    "acceptance/oam_dma/reg_read.gb",
    "acceptance/oam_dma/sources-GS.gb",
    "acceptance/oam_dma_restart.gb",
    "acceptance/oam_dma_start.gb",
    "acceptance/oam_dma_timing.gb",
]


def digest(data):
    return hashlib.sha256(data).hexdigest()


def suite_files():
    CACHE.mkdir(parents=True, exist_ok=True)
    archive_path = CACHE / ARCHIVE
    if not archive_path.exists() or digest(archive_path.read_bytes()) != ARCHIVE_SHA256:
        print("fetch pinned Mooneye archive", flush=True)
        with urllib.request.urlopen(URL, timeout=60) as response:
            data = response.read()
        if digest(data) != ARCHIVE_SHA256:
            raise RuntimeError("Mooneye archive checksum mismatch")
        archive_path.write_bytes(data)

    files = {}
    with tarfile.open(archive_path, "r:gz") as archive:
        for case in CASES:
            member_name = ROOT_PREFIX + case
            member = archive.extractfile(member_name)
            if member is None:
                raise RuntimeError(f"missing Mooneye ROM: {case}")
            data = member.read()
            path = CACHE / case
            path.parent.mkdir(parents=True, exist_ok=True)
            if not path.exists() or path.read_bytes() != data:
                path.write_bytes(data)
            files[case] = path
    return files


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary", type=Path, help="standalone GB runner binary")
    parser.add_argument("--frames", type=int, default=600)
    args = parser.parse_args()
    if args.frames < 1:
        parser.error("--frames must be positive")

    failures = []
    for case, rom in suite_files().items():
        result = subprocess.run(
            [str(args.binary.resolve()), str(rom), str(args.frames)],
            capture_output=True,
            timeout=180,
        )
        passed = result.returncode == 0 and result.stderr == PASS
        state = "PASS" if passed else "FAIL"
        print(f"{state} {case}: expected {PASS.hex(' ')}, actual {result.stderr.hex(' ')}")
        if result.returncode:
            print(f"  runner exit: {result.returncode}")
        if not passed:
            failures.append(case)
    print(f"Mooneye: {len(CASES) - len(failures)}/{len(CASES)} pass")
    return bool(failures)


if __name__ == "__main__":
    raise SystemExit(main())
