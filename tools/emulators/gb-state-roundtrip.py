#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Check that save-state continuation matches uninterrupted execution.

For every pinned GB/GBC fixture and cached Mooneye ROM, the runner's trace and
serial/status output with `--roundtrip-at N` must equal an uninterrupted run.
At frame N the runner saves a state and a battery, restores both into a fresh
instance (checking that the battery re-saves to identical bytes) and continues
there.
"""
import argparse
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
FIXTURES = ROOT / "target/emulators/fixtures"
MOONEYE = ROOT / "target/emulators/mooneye"


def run(binary, rom, frames, round_trip_at=None):
    command = [str(binary)]
    if round_trip_at is not None:
        command += ["--roundtrip-at", str(round_trip_at)]
    command += [str(rom), str(frames)]
    result = subprocess.run(command, capture_output=True, timeout=600)
    return result.returncode, result.stdout, result.stderr


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate", type=Path, action="append", required=True)
    parser.add_argument("--frames", type=int, default=1200)
    args = parser.parse_args()
    points = [1, args.frames // 4, args.frames // 2, args.frames - 1]

    roms = sorted(FIXTURES.glob("*.gb")) + sorted(FIXTURES.glob("*.gbc"))
    roms += sorted(MOONEYE.rglob("*.gb"))
    if not roms:
        sys.exit("no ROMs found; run `tools/emulators/check.py emulator-fetch` and mooneye.py first")

    failures = 0
    checks = 0
    for binary in args.candidate:
        for rom in roms:
            baseline = run(binary, rom, args.frames)
            if baseline[0] != 0:
                print(f"FAIL {binary.name} {rom.name}: baseline exit {baseline[0]}")
                failures += 1
                continue
            for point in points:
                checks += 1
                if run(binary, rom, args.frames, point) != baseline:
                    print(f"FAIL {binary} {rom.name}: round trip at frame {point} diverges")
                    failures += 1
    print(f"State round trips: {checks - failures}/{checks} match uninterrupted execution "
          f"({len(roms)} ROMs x {len(points)} points x {len(args.candidate)} profiles)")
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
