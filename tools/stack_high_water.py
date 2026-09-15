# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Measure reset-painted stacks from halted-target raw binary dumps."""

import argparse
from pathlib import Path

PAINT = 0xCC
REQUIRED_MARGIN = 8 * 1024


def stack_margin(data: bytes) -> int:
    """Return contiguous painted bytes at low end of a descending stack."""
    if not data or len(data) % 4:
        raise ValueError("stack dump must contain a nonempty, word-aligned region")
    for offset, value in enumerate(data):
        if value != PAINT:
            # Round down to a complete untouched word.
            return offset & ~3
    raise ValueError("stack entirely painted: confirm core ran and dump bounds match ELF")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("dumps", nargs="+", type=Path, help="raw stacks, low address first")
    args = parser.parse_args()
    failed = False
    for path in args.dumps:
        try:
            data = path.read_bytes()
            margin = stack_margin(data)
        except (OSError, ValueError) as error:
            print(f"{path}: INVALID: {error}")
            failed = True
            continue
        passed = margin >= REQUIRED_MARGIN
        print(
            f"{path}: size={len(data)} touched_span={len(data) - margin} "
            f"painted_margin={margin} bytes; 8192-byte gate={'PASS' if passed else 'FAIL'}"
        )
        failed |= not passed
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
