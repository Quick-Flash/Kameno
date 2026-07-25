"""Decode picozelda.p8.png (a real PICO-8 cart PNG) into raw binary
sections for the Rust port's data-extraction phase.

PICO-8 cart PNG format: 160x205 RGBA pixels, one byte of cart data per
pixel packed into the low 2 bits of each channel. **Channel order is
B,G,R,A -> bits (0-1, 2-3, 4-5, 6-7)**, i.e.:
    byte = (b&3) | (g&3)<<2 | (r&3)<<4 | (a&3)<<6
This is NOT the "obvious" R,G,B,A-in-order guess (which an earlier pass
here used, `(r&3) | (g&3)<<2 | (b&3)<<4 | (a&3)<<6` -- R and B swapped
relative to the real format). That bug wasn't visually obvious: a wrong
channel order still decodes to a *plausible-looking* sprite sheet and a
*plausible-looking but subtly wrong* map (some byte values happen to
survive the R/B swap unchanged when a pixel's R and B channel values are
equal; others get scrambled into a different tile id entirely -- not a
constant offset, so no simple visual "it's shifted" tell). Caught and
fixed by cross-referencing against `picotool`
(https://github.com/dansanderson/picotool, an independently-written,
mature PICO-8 cart parser) -- see `get_picodata_from_pngdata` in its
`pico8/game/formatter/p8png.py`, and PICOZELDA_PORT_PLAN.md for the full
investigation. `map()`'s tile ids at a known room were dumped via
picotool's own `Map.get_rect_tiles` and diffed byte-for-byte against
this script's output as the actual regression check, not just eyeballing
a render.

Nibble order within a *raw cart* gfx byte (2 pixels/byte): **low nibble
= left (even x) pixel, high nibble = right (odd x) pixel** -- per
picotool's `pico8/gfx/gfx.py` module doc: "the RAM representation uses
the most significant nibble for the right pixel of each pixel pair."
This is the opposite of `celeste::data`/`celeste2::data`/
`just_one_boss::data`'s convention in the Rust codebase -- those were
extracted from a `.p8` cart's *text* `__gfx__` hex section (a different
serialization with the nibbles swapped relative to raw cart memory/PNG
bytes), not a raw PNG cart like this one.

**`gfx.bin`'s on-disk nibble order does NOT match the raw cart above.**
`main()` nibble-swaps every gfx byte before writing `gfx.bin`, so it
matches `celeste::renderer::Pico8Screen`'s hardcoded high-nibble-left
unpacking (shared, unmodified, by Celeste/Celeste2/JustOneBoss/
PicoZelda's rendering) instead of the raw cart's own low-nibble-left
packing. Missing this swap silently transposed every horizontally
adjacent pixel pair on screen -- see the swap's own comment in `main()`
for the full incident. `map.bin`/`tile_flags.bin` are untouched (not
nibble-packed at all -- one whole byte per tile id / flag set).

Cart memory map (old PICO-8 format, all offsets in the decoded byte
stream):
  0x0000-0x1fff  gfx: 128x128 sprite sheet, 4bpp packed (2px/byte)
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

SRC = "/home/quickflash/dev/Supren/FOSS-games-source/picozelda-master/picozelda.p8.png"
OUT_DIR = "/home/quickflash/dev/Supren/FOSS-games-source/picozelda-master"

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
    """High nibble = left (even x), low nibble = right (odd x) -- see
    this module's own doc comment. Matches `gfx.bin`'s on-disk convention
    (post nibble-swap), NOT the raw PNG cart's native packing."""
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
    assert len(data) == 32800, f"unexpected cart size {len(data)}"

    gfx_raw = data[0x0000:0x2000]  # 8192 bytes, full 128x128 sheet
    # The raw PNG cart packs each byte low-nibble-left (verified against
    # picotool, see this module's doc comment) -- but the Rust renderer
    # this feeds (`celeste::renderer::Pico8Screen`, shared by Celeste,
    # Celeste2, JustOneBoss and PicoZelda) hardcodes the *opposite*
    # convention (high-nibble-left), because those other three games
    # extract `GFX_DATA` from a `.p8` cart's *text* `__gfx__` hex section,
    # a different serialization that really is nibble-swapped relative to
    # raw PNG/memory bytes. Feeding PicoZelda's raw-PNG-convention bytes
    # into that shared renderer silently swapped every horizontally
    # adjacent pixel pair in every sprite (reported as "the 8x8 texture
    # is shifted 1 to the left and it overflows to the right" -- not a
    # coordinate bug, a byte-packing mismatch). Swapping each byte's
    # nibbles here makes `gfx.bin` match the shared renderer's convention
    # -- purely a repacking, the decoded image is pixel-identical (every
    # byte's nibbles just trade places, verified byte-for-byte against
    # the pre-swap image before this was applied).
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
