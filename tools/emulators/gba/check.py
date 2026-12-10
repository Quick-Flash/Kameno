#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Run small GBA acceptance fixtures with an already-built headless executable."""

import argparse
import hashlib
import struct
import subprocess
import tempfile
from pathlib import Path

from fixture import cartridge

JSMOLKA_REV = "a7113b67e63f83a9b321696ddd7042ccfad6c881"
PASSED_SCREEN = "59ce42abae9825c2d2579c5cd838e47d88be917e37ea36ff162d46fc5d0991e3"
PUBLIC_CASES = {
    "arm/arm": PASSED_SCREEN,
    "thumb/thumb": PASSED_SCREEN,
    "memory/memory": PASSED_SCREEN,
    "ppu/hello": "56cd131fb3915fe7e410be228a8c09e99132064799f148583636ca75745bedf7",
    "ppu/shades": "da5336215e6c56d30146c42d81ad828a819214c307682903a5bcc87be8c0538e",
    "ppu/stripes": "4600c4f2749300b40f34dea969165d4d08d652543620076fb5cae249426f238d",
    "save/none": PASSED_SCREEN,
    "save/sram": PASSED_SCREEN,
    "save/flash64": PASSED_SCREEN,
    "save/flash128": PASSED_SCREEN,
}


def render(executable, rom, count, output):
    subprocess.run([executable, rom, str(count), output], check=True, timeout=20)
    return output.read_bytes()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("headless", type=Path)
    parser.add_argument("--jsmolka", type=Path, help="checkout pinned in the GBA handoff")
    parser.add_argument("--mgba", type=Path, help="compiled mGBA headless reference")
    args = parser.parse_args()
    headless = args.headless.resolve()

    with tempfile.TemporaryDirectory(prefix="supren-gba-") as directory:
        directory = Path(directory)
        rom = directory / "fixture.gba"
        output = directory / "frame.rgb555"
        rom.write_bytes(cartridge())
        actual = render(headless, rom, 8, output)
        expected = struct.pack("<HH", 0x03E0, 0x7C00) + struct.pack("<H", 0x001F) * (240 * 160 - 2)
        if actual != expected:
            raise SystemExit("ARM/Thumb DMA fixture differs from its expected bitmap")
        if args.mgba is not None:
            reference = render(args.mgba.resolve(), rom, 8, directory / "mgba.rgb555")
            if actual != reference:
                raise SystemExit("ARM/Thumb DMA fixture differs from the mGBA reference")
        print("ARM/Thumb DMA fixture passed")

        if args.jsmolka is not None:
            checkout = args.jsmolka.resolve()
            rev = subprocess.check_output(["git", "-C", checkout, "rev-parse", "HEAD"], text=True).strip()
            if rev != JSMOLKA_REV:
                raise SystemExit(f"Expected jsmolka/gba-tests {JSMOLKA_REV}, got {rev}")
            failed = []
            for case, expected_hash in PUBLIC_CASES.items():
                actual = render(headless, checkout / f"{case}.gba", 120, output)
                digest = hashlib.sha256(actual).hexdigest()
                if digest == expected_hash:
                    print(f"{case} passed")
                else:
                    failed.append(f"{case} | expected {expected_hash}, got {digest}")
            if failed:
                raise SystemExit("\n".join(failed))


if __name__ == "__main__":
    main()
