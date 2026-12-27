#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Measure NES benchmark cartridges and verify deterministic frame digests.

Candidates use NAME=PATH. First candidate supplies timing ratio baseline.
Each timing includes process startup and host-side output hashing.
"""

import argparse
import re
import subprocess
import sys
import time

CASES = ("nes-busy-bg", "nes-busy-spr", "nes-busy-apu")
DIGEST = re.compile(rb"digest=([0-9a-fA-F]{8}) state=([0-9a-fA-F]{8})\s*")


def run(binary: str, case: str, frames: int) -> tuple[float, str]:
    start = time.perf_counter()
    result = subprocess.run(
        [binary, "--bench", case, str(frames)],
        check=True,
        capture_output=True,
        timeout=180,
    )
    elapsed = time.perf_counter() - start
    match = DIGEST.fullmatch(result.stdout)
    if match is None or result.stderr:
        raise RuntimeError(
            f"{binary} {case}: expected only digest output; "
            f"stdout={result.stdout!r}, stderr={result.stderr!r}"
        )
    return elapsed, "/".join(match.group(i).decode("ascii").lower() for i in (1, 2))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate", action="append", required=True, help="NAME=PATH")
    parser.add_argument("--frames", type=int, default=6000)
    parser.add_argument("--runs", type=int, default=3)
    args = parser.parse_args()
    if args.frames <= 0 or args.runs <= 0:
        parser.error("--frames and --runs must be positive")

    candidates = []
    for value in args.candidate:
        name, sep, path = value.partition("=")
        if not sep or not name or not path:
            parser.error(f"invalid candidate {value!r}; expected NAME=PATH")
        candidates.append((name, path))

    total_seconds = [0.0] * len(candidates)
    for case in CASES:
        times = []
        digests = []
        for _, binary in candidates:
            best = float("inf")
            stable_digest = None
            for _ in range(args.runs):
                elapsed, digest = run(binary, case, args.frames)
                best = min(best, elapsed)
                if stable_digest is not None and digest != stable_digest:
                    raise RuntimeError(f"{binary} {case}: digest changed between runs")
                stable_digest = digest
            times.append(best)
            digests.append(stable_digest)
        if len(set(digests)) != 1:
            raise RuntimeError(f"{case}: candidates produced different digests: {digests}")
        for index, elapsed in enumerate(times):
            total_seconds[index] += elapsed
        cells = [
            f"{name} {elapsed * 1e6 / args.frames:8.2f} us/frame "
            f"{times[0] / elapsed:5.2f}x {digest}"
            for (name, _), elapsed, digest in zip(candidates, times, digests)
        ]
        print(f"{case:14} | " + " | ".join(cells), flush=True)

    cells = [
        f"{name} {elapsed:7.2f} s {total_seconds[0] / elapsed:5.2f}x"
        for (name, _), elapsed in zip(candidates, total_seconds)
    ]
    print("total          | " + " | ".join(cells))
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (OSError, subprocess.CalledProcessError, subprocess.TimeoutExpired, RuntimeError) as error:
        sys.exit(str(error))
