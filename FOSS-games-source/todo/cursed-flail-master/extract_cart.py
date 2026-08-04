# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Extract old-format PICO-8 cart data from cursed_flail.p8.png."""

from pathlib import Path

from PIL import Image


ROOT = Path(__file__).parent


def decode_cart(path: Path) -> bytes:
    image = Image.open(path).convert("RGBA")
    data = bytearray()
    for r, g, b, a in image.getdata():
        data.append((b & 3) | ((g & 3) << 2) | ((r & 3) << 4) | ((a & 3) << 6))
    return bytes(data)


def main() -> None:
    cart = decode_cart(ROOT / "cursed_flail.p8.png")
    if len(cart) < 0x3100:
        raise ValueError(f"cart decoded to {len(cart)} bytes")

    # Preserve raw PNG-cart packing. Pico8Screen::with_raw_cart_gfx reads
    # low nibble as left pixel and converts it during drawing.
    gfx = cart[0x0000:0x2000]
    map_data = cart[0x2000:0x3000] + cart[0x1000:0x2000]
    flags = cart[0x3000:0x3100]

    out = ROOT / "extracted"
    out.mkdir(exist_ok=True)
    (out / "gfx.bin").write_bytes(gfx)
    (out / "map.bin").write_bytes(map_data)
    (out / "sprite_flags.bin").write_bytes(flags)
    print(f"gfx={len(gfx)} map={len(map_data)} flags={len(flags)} cart={len(cart)}")


if __name__ == "__main__":
    main()
