"""Decode bloodmoon.p8.png (a real PICO-8 cart PNG) into raw binary
sections, using the exact same verified algorithm as picozelda's
`extract_cart.py` (channel order B,G,R,A -> bits, high-nibble-left gfx
repacking for `celeste::renderer::Pico8Screen`'s convention). See that
script's own doc comment for the full investigation of why this specific
channel order and nibble-swap are correct (cross-checked against
`picotool`, an independent PICO-8 cart parser) -- reused verbatim here
rather than re-derived, to avoid repeating the same investigation (or the
same bug) twice.

Cart memory map (old PICO-8 format, all offsets in the decoded byte
stream) -- standard for any old-format .p8.png cart, not blood-moon
specific:
  0x0000-0x1fff  gfx: 128x128 sprite sheet, 4bpp packed (2px/byte)
  0x1000-0x1fff  ALSO map rows 32-63 (PICO-8's documented gfx/map
                 address-space overlap)
  0x2000-0x2fff  map rows 0-31
  0x3000-0x30ff  sprite flags (fget), 1 byte/sprite id
  0x3100-0x31ff  song data (unused -- audio is a no-op stub in this port)
  0x3200-0x42ff  sfx data (unused -- audio is a no-op stub in this port)
  0x4300-...     code (unused -- the real Lua source is blood_moon.p8)
"""

from PIL import Image

SRC = "/home/quickflash/dev/Supren/FOSS-games-source/blood-moon-master/bloodmoon.p8.png"
OUT_DIR = "/home/quickflash/dev/Supren/FOSS-games-source/blood-moon-master"

PICO8_PAL = [
    (0, 0, 0), (29, 43, 83), (126, 37, 83), (0, 135, 81),
    (171, 82, 54), (95, 87, 79), (194, 195, 199), (255, 241, 232),
    (255, 0, 77), (255, 163, 0), (255, 236, 39), (0, 228, 54),
    (41, 173, 255), (131, 118, 156), (255, 119, 168), (255, 204, 170),
]


def decode_cart_bytes(png_path: str) -> bytes:
    im = Image.open(png_path).convert("RGBA")
    w, h = im.size
    px = im.load()
    data = bytearray(w * h)
    i = 0
    for y in range(h):
        for x in range(w):
            r, g, b, a = px[x, y]
            data[i] = ((b & 0b11) << 0) | ((g & 0b11) << 2) | ((r & 0b11) << 4) | ((a & 0b11) << 6)
            i += 1
    return bytes(data)


def gfx_pixel(gfx: bytes, x: int, y: int) -> int:
    """High nibble = left (even x), low nibble = right (odd x) -- matches
    `gfx.bin`'s on-disk convention (post nibble-swap), NOT the raw PNG
    cart's native packing."""
    byte = gfx[y * 64 + x // 2]
    return (byte >> 4) if x % 2 == 0 else (byte & 0xF)


def render_gfx_preview(gfx: bytes, out_path: str) -> None:
    out = Image.new("RGB", (128, 128))
    opx = out.load()
    for y in range(128):
        for x in range(128):
            opx[x, y] = PICO8_PAL[gfx_pixel(gfx, x, y)]
    out.save(out_path)


def render_map_preview(gfx: bytes, map_combined: bytes, out_path: str) -> None:
    out = Image.new("RGB", (128 * 8, 64 * 8))
    opx = out.load()
    for ty in range(64):
        for tx in range(128):
            sp = map_combined[ty * 128 + tx]
            sx = (sp % 16) * 8
            sy = (sp // 16) * 8
            for py in range(8):
                for px in range(8):
                    c = gfx_pixel(gfx, sx + px, sy + py)
                    opx[tx * 8 + px, ty * 8 + py] = PICO8_PAL[c]
    out.save(out_path)


def main() -> None:
    data = decode_cart_bytes(SRC)
    print("total decoded bytes:", len(data))

    gfx_raw = data[0x0000:0x2000]  # 8192 bytes, full 128x128 sheet
    gfx = bytes(((b >> 4) | ((b & 0xF) << 4)) for b in gfx_raw)
    map_rows_0_31 = data[0x2000:0x3000]
    map_rows_32_63 = data[0x1000:0x2000]
    map_combined = map_rows_0_31 + map_rows_32_63  # 8192 bytes, 128x64
    tile_flags = data[0x3000:0x3100]  # 256 bytes

    with open(f"{OUT_DIR}/gfx.bin", "wb") as f:
        f.write(gfx)
    with open(f"{OUT_DIR}/map.bin", "wb") as f:
        f.write(map_combined)
    with open(f"{OUT_DIR}/tile_flags.bin", "wb") as f:
        f.write(tile_flags)

    render_gfx_preview(gfx, f"{OUT_DIR}/gfx_preview.png")
    render_map_preview(gfx, map_combined, f"{OUT_DIR}/map_preview.png")

    print("gfx.bin:", len(gfx), "bytes")
    print("map.bin:", len(map_combined), "bytes (rows 0-31 + rows 32-63)")
    print("tile_flags.bin:", len(tile_flags), "bytes")
    print("gfx_preview.png / map_preview.png written for visual sanity check")


if __name__ == "__main__":
    main()
