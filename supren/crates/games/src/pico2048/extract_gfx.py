#!/usr/bin/env python3
"""Extract PICO-8 sprite data from 2048.p8.png for Pico8Screen."""

from pathlib import Path
import sys

from PIL import Image


def main() -> None:
    source = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(
        "FOSS-games-source/todo/2048-master/2048.p8.png"
    )
    output = Path(sys.argv[2]) if len(sys.argv) > 2 else Path(
        "supren/crates/games/src/pico2048/data/gfx.bin"
    )
    image = Image.open(source).convert("RGBA")
    if image.size != (160, 205):
        raise ValueError(f"unexpected cart image size: {image.size}")

    raw = bytearray()
    for r, g, b, a in image.getdata():
        raw.append((b & 3) | ((g & 3) << 2) | ((r & 3) << 4) | ((a & 3) << 6))
    if len(raw) != 32800:
        raise ValueError(f"unexpected cart data size: {len(raw)}")

    # Raw PNG cart bytes store left pixel in low nibble. Pico8Screen expects
    # left pixel in high nibble, matching all other shared PICO-8 assets.
    gfx = bytes((byte >> 4) | ((byte & 0x0F) << 4) for byte in raw[:8192])
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_bytes(gfx)


if __name__ == "__main__":
    main()
