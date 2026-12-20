#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Compare host GB runner speed and trace identity on the pinned fixtures.

Each candidate is NAME=PATH to a runner with the gb_reference command line
(`<rom> <frames>`, trace on stdout). The first candidate is the speed baseline.
Timings are best-of-N wall clock for the whole process, including the
runner's per-frame hashing, so ratios understate core-only differences.
"""
import argparse
import hashlib
from pathlib import Path
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[2]
FIXTURES = ROOT / "target/emulators/fixtures"
ROMS = [
    "instr_timing.gb",
    "09-op r,r.gb",
    "11-op a,(hl).gb",
    "kameno-dmg-acid2.gb",
    "kameno-cgb-acid2.gbc",
    "cgb-sound.gb",
]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate", action="append", required=True, help="NAME=PATH")
    parser.add_argument("--frames", type=int, default=6000)
    parser.add_argument("--runs", type=int, default=5)
    args = parser.parse_args()
    candidates = [c.split("=", 1) for c in args.candidate]

    totals = [0.0] * len(candidates)
    for rom in ROMS:
        path = FIXTURES / rom
        if not path.exists():
            sys.exit(f"missing {path}; run `tools/emulators/check.py emulator-fetch` first")
        times, digests = [], []
        for _, binary in candidates:
            best = float("inf")
            for _ in range(args.runs):
                start = time.perf_counter()
                result = subprocess.run([binary, str(path), str(args.frames)], capture_output=True, check=True)
                best = min(best, time.perf_counter() - start)
            times.append(best)
            digests.append(hashlib.sha256(result.stdout).hexdigest()[:12])
        cells = [
            f"{name} {t * 1e6 / args.frames:6.1f} us/frame {times[0] / t:4.2f}x {d}"
            for (name, _), t, d in zip(candidates, times, digests)
        ]
        print(f"{rom:22} | " + " | ".join(cells), flush=True)
        totals = [a + b for a, b in zip(totals, times)]
    print("total                  | " + " | ".join(
        f"{name} {t:6.2f} s {totals[0] / t:4.2f}x" for (name, _), t in zip(candidates, totals)))


if __name__ == "__main__":
    main()
