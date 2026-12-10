#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Build and run the pinned mGBA suite ROM headlessly with scripted input."""

import argparse
import os
import subprocess
import tempfile
from pathlib import Path


ROOT = Path(__file__).resolve().parents[3]
SOURCE = Path(__file__).with_name("suite_headless.c")
HEADER = Path("/tmp/supren-gba-mgba/src/platform/libretro")
SUITE_COUNT = 14
DEFAULT_MAX_FRAMES = 36_000


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rom", type=Path, help="suite.gba from pinned suite source")
    parser.add_argument("--core", type=Path, required=True,
                        help="built mGBA libretro core (mgba_libretro.so)")
    parser.add_argument("--header", type=Path, default=HEADER,
                        help="directory containing libretro.h")
    parser.add_argument("--cc", default=os.environ.get("CC", "cc"))
    parser.add_argument("--log", type=Path, default=Path("suite-results.log"))
    parser.add_argument("--max-frames", type=int, default=DEFAULT_MAX_FRAMES)
    args = parser.parse_args()

    core = args.core.resolve()
    header = args.header.resolve()
    rom = args.rom.resolve()
    log_path = args.log.resolve()
    if not core.is_file() or not header.joinpath("libretro.h").is_file() or not rom.is_file():
        parser.error("ROM, core, and libretro.h must exist")
    if args.max_frames < 1:
        parser.error("--max-frames must be positive")
    log_path.parent.mkdir(parents=True, exist_ok=True)

    with tempfile.TemporaryDirectory(prefix="supren-gba-suite-") as directory:
        runner = Path(directory) / "suite-headless"
        subprocess.run(
            [
                args.cc,
                "-std=c11",
                "-O2",
                "-Wall",
                "-Wextra",
                f"-I{header}",
                str(SOURCE),
                f"-L{core.parent}",
                f"-Wl,-rpath,{core.parent}",
                f"-l:{core.name}",
                "-o",
                str(runner),
            ],
            cwd=ROOT,
            check=True,
        )
        result = subprocess.run(
            [str(runner), str(rom), str(log_path), str(args.max_frames)],
            cwd=ROOT,
            check=False,
        )

    print(f"Suite log: {log_path}")
    if log_path.is_file():
        for line in log_path.read_text(errors="replace").splitlines():
            if "BEGIN:" in line or "END:" in line or "FAIL:" in line:
                print(line)
    if result.returncode == 0:
        print(f"All {SUITE_COUNT} suites completed without logged FAIL records.")
    return result.returncode


if __name__ == "__main__":
    raise SystemExit(main())
