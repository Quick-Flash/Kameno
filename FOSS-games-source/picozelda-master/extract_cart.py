"""Decode picozelda.p8.png (a real PICO-8 cart PNG) into raw binary
sections for the Rust port's data-extraction phase.

PICO-8 cart PNG format: 160x205 RGBA pixels, one byte of cart data per
pixel packed into the low 2 bits of each channel:
    byte = (r&3) | (g&3)<<2 | (b&3)<<4 | (a&3)<<6
Verified this session by rendering the decoded gfx section back into an
image and visually confirming real Zelda-style sprite tiles (hearts,
sword, enemies), plus cross-checking known tile flags (byte 0x3000+id)
against the Lua source's own semantics (see PICOZELDA_PORT_PLAN.md).

Cart memory map (old PICO-8 format, all offsets in the decoded byte
stream):
  0x0000-0x1fff  gfx: 128x128 sprite sheet, 4bpp packed (2px/byte, high
                 nibble = left pixel of the pair -- matches celeste::data /
                 celeste2::data / just_one_boss::data's convention, see
                 render_gfx_preview()'s doc comment)
  0x1000-0x1fff  ALSO map rows 32-63 (PICO-8's documented gfx/map
                 address-space overlap) -- picozelda.p8 uses BOTH
                 interpretations of this range (spr() ids up to 177,
                 and mget/mset on map rows up to 49), with no
                 reload()/memcpy() bank-swap trick in the source, so
                 both readings are simply extracted once, statically.
  0x2000-0x2fff  map rows 0-31
  0x3000-0x30ff  sprite flags (fget), 1 byte/sprite id
  0x3100-0x31ff  song data (unused -- audio is a no-op stub in this port)
  0x3200-0x42ff  sfx data (unused -- audio is a no-op stub in this port)
  0x4300-...     code (unused -- the real Lua source is picozelda.p8)
"""

from PIL import Image

SRC = "/Supren/FOSS-games-source/picozelda-master/picozelda.p8.png"
OUT_DIR = "/Supren/FOSS-games-source/picozelda-master"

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
            data[i] = ((r & 0b11) << 0) | ((g & 0b11) << 2) | ((b & 0b11) << 4) | ((a & 0b11) << 6)
            i += 1
    return bytes(data)


def render_gfx_preview(gfx: bytes, out_path: str) -> None:
    """Renders using this codebase's established nibble convention: high
    nibble = left (even x) pixel, low nibble = right (odd x) pixel --
    matching celeste::data / celeste2::data / just_one_boss::data, all
    independently extracted from real .p8 carts' text __gfx__ section
    (see picozelda::data::GFX_DATA's doc comment for how this was
    verified and why an earlier pass here had it backwards)."""
    out = Image.new("RGB", (128, 128))
    opx = out.load()
    for i, byte in enumerate(gfx):
        row = i // 64
        col_pair = i % 64
        hi = (byte >> 4) & 0xF
        lo = byte & 0xF
        opx[col_pair * 2, row] = PICO8_PAL[hi]
        opx[col_pair * 2 + 1, row] = PICO8_PAL[lo]
    out.save(out_path)


def main() -> None:
    data = decode_cart_bytes(SRC)
    assert len(data) == 32800, f"unexpected cart size {len(data)}"

    gfx = data[0x0000:0x2000]  # 8192 bytes, full 128x128 sheet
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

    print("gfx.bin:", len(gfx), "bytes")
    print("map.bin:", len(map_combined), "bytes (rows 0-31 + rows 32-63)")
    print("tile_flags.bin:", len(tile_flags), "bytes")
    print("gfx_preview.png written for visual sanity check")


if __name__ == "__main__":
    main()
