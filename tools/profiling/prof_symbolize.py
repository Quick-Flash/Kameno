#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Symbolize the `PROF` lines of a pc-profile log into per-core tables.

usage: prof_symbolize.py LOG ELF [--top N]

Log lines (after ANSI colors are stripped):
  PROF core C total N
  PROF core C pc XXXXXXXX n COUNT      (32-byte block start)
Needs llvm-addr2line on PATH.
"""
import re
import subprocess
import sys
from collections import Counter

ANSI = re.compile(r"\x1b\[[0-9;]*m")
TOTAL = re.compile(r"PROF core (\d+) total (\d+)")
SAMPLE = re.compile(r"PROF core (\d+) pc ([0-9a-f]+) n (\d+)")


def main():
    args = sys.argv[1:]
    top = 25
    if "--top" in args:
        i = args.index("--top")
        top = int(args[i + 1])
        del args[i : i + 2]
    if len(args) != 2:
        sys.exit(__doc__)
    log, elf = args

    totals = {}
    samples = []  # (core, pc, n)
    with open(log, errors="replace") as f:
        for line in f:
            line = ANSI.sub("", line)
            m = TOTAL.search(line)
            if m:
                totals[int(m[1])] = int(m[2])
                continue
            m = SAMPLE.search(line)
            if m:
                samples.append((int(m[1]), int(m[2], 16), int(m[3])))
    if not samples:
        sys.exit("no PROF lines")

    pcs = sorted({pc for _, pc, _ in samples})
    out = subprocess.run(
        ["llvm-addr2line", "-f", "-C", "-e", elf] + [f"0x{pc:x}" for pc in pcs],
        check=True, capture_output=True, text=True,
    ).stdout.splitlines()
    # Two lines per address: function, then file:line.
    names = {pc: out[2 * i] for i, pc in enumerate(pcs)}

    for core in sorted(totals):
        by_func = Counter()
        for c, pc, n in samples:
            if c == core:
                by_func[names[pc]] += n
        total = totals[core]
        listed = sum(by_func.values())
        print(f"core {core}: {total} samples ({listed} in the listed top blocks)")
        for func, n in by_func.most_common(top):
            print(f"  {100.0 * n / total:5.1f}%  {n:6d}  {func[:110]}")
        print()


main()
