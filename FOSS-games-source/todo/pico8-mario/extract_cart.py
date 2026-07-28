"""Extract binary sections from smbp8.p8.png for the Rust Mario port.

PICO-8 cart PNG format: 160x205 RGBA pixels, one byte of cart data per
pixel packed into the low 2 bits of each channel. Channel order is
B,G,R,A -> bits (0-1, 2-3, 4-5, 6-7):
    byte = (b&3) | (g&3)<<2 | (r&3)<<4 | (a&3)<<6

Nibble order in gfx.bin: **high nibble = left (even x) pixel**, matching
the shared Pico8Screen renderer convention (same as Celeste/JustOneBoss/
PicoZelda). The raw PNG cart stores low-nibble-left, so every byte is
nibble-swapped before writing gfx.bin.

Cart memory map (offsets in decoded byte stream):
  0x0000-0x1fff  gfx: 128x128 sprite sheet, 4bpp packed (8192 bytes)
  0x2000-0x2fff  map rows 0-31 (4096 bytes)
  0x3000-0x30ff  sprite flags (256 bytes)
"""

import struct
import sys

try:
    from PIL import Image
except ImportError:
    print("PIL not found. Install: pip install Pillow", file=sys.stderr)
    sys.exit(1)

import os

SRC = os.path.join(os.path.dirname(__file__), "smbp8.p8.png")
OUT_DIR = os.path.join(
    os.path.dirname(__file__),
    "..", "..", "..",
    "supren", "crates", "games", "src", "mario", "data"
)
OUT_DIR = os.path.normpath(OUT_DIR)


def decode_cart_bytes(png_path: str) -> bytes:
    im = Image.open(png_path).convert("RGBA")
    w, h = im.size
    print(f"PNG size: {w}x{h} = {w*h} pixels")
    px = im.load()
    data = bytearray(w * h)
    i = 0
    for y in range(h):
        for x in range(w):
            r, g, b, a = px[x, y]
            data[i] = ((b & 3) << 0) | ((g & 3) << 2) | ((r & 3) << 4) | ((a & 3) << 6)
            i += 1
    return bytes(data)


PICO8_PAL = [
    (0, 0, 0), (29, 43, 83), (126, 37, 83), (0, 135, 81),
    (171, 82, 54), (95, 87, 79), (194, 195, 199), (255, 241, 232),
    (255, 0, 77), (255, 163, 0), (255, 236, 39), (0, 228, 54),
    (41, 173, 255), (131, 118, 156), (255, 119, 168), (255, 204, 170),
]


def gfx_pixel(gfx: bytes, x: int, y: int) -> int:
    """High nibble = left (even x), low nibble = right (odd x) — post-swap."""
    byte = gfx[y * 64 + x // 2]
    return (byte >> 4) if x % 2 == 0 else (byte & 0xF)


def render_gfx_preview(gfx: bytes, out_path: str) -> None:
    out = Image.new("RGB", (128, 128))
    opx = out.load()
    for y in range(128):
        for x in range(128):
            opx[x, y] = PICO8_PAL[gfx_pixel(gfx, x, y)]
    out.save(out_path)


def extract_code_section(data: bytes) -> str:
    """Extract the Lua code section (0x4300 onward) as a string."""
    code_bytes = data[0x4300:]
    # Trim null terminator and trailing zeros
    end = len(code_bytes)
    while end > 0 and code_bytes[end - 1] == 0:
        end -= 1
    try:
        return code_bytes[:end].decode("utf-8", errors="replace")
    except Exception:
        return ""


def find_dg_binary(data: bytes) -> bytes:
    """Find the dg= assignment in the code section and return raw bytes.

    dg is a Lua binary string literal. In the cart PNG code section,
    it appears as: dg="<binary bytes>"
    We locate 'dg="' and read until the closing unescaped quote.
    """
    code_raw = data[0x4300:]
    # Find b'dg="' as raw bytes
    marker = b'dg="'
    idx = code_raw.find(marker)
    if idx == -1:
        return b""
    start = idx + len(marker)
    result = bytearray()
    i = start
    while i < len(code_raw):
        b = code_raw[i]
        if b == ord('"'):
            break
        if b == ord('\\'):
            i += 1
            if i >= len(code_raw):
                break
            nb = code_raw[i]
            if nb == ord('n'):
                result.append(ord('\n'))
            elif nb == ord('r'):
                result.append(ord('\r'))
            elif nb == ord('0'):
                result.append(0)
            else:
                result.append(nb)
        else:
            result.append(b)
        i += 1
    return bytes(result)


def main() -> None:
    os.makedirs(OUT_DIR, exist_ok=True)

    print(f"Reading: {SRC}")
    data = decode_cart_bytes(SRC)
    print(f"Cart data: {len(data)} bytes")

    # GFX: 128x128 sprite sheet, 4bpp, low-nibble-left in raw cart.
    # Nibble-swap to match Pico8Screen's high-nibble-left convention.
    gfx_raw = data[0x0000:0x2000]
    gfx = bytes(((b >> 4) | ((b & 0xF) << 4)) for b in gfx_raw)

    # Sprite flags: 1 byte per sprite, 256 sprites.
    sprite_flags = data[0x3000:0x3100]

    gfx_out = os.path.join(OUT_DIR, "gfx.bin")
    flags_out = os.path.join(OUT_DIR, "sprite_flags.bin")
    preview_out = os.path.join(OUT_DIR, "gfx_preview.png")

    with open(gfx_out, "wb") as f:
        f.write(gfx)
    with open(flags_out, "wb") as f:
        f.write(sprite_flags)

    render_gfx_preview(gfx, preview_out)

    print(f"gfx.bin:          {len(gfx)} bytes  -> {gfx_out}")
    print(f"sprite_flags.bin: {len(sprite_flags)} bytes -> {flags_out}")
    print(f"gfx_preview.png written for visual sanity check")

    # el_src: bytes at cart addresses 0x2000-0x30D5 (map + partial flags).
    # In _init(), PICO-8 loops n=8192..12501 and builds the el nibble array:
    #   add(el, peek(n) >> 4)   -- high nibble
    #   add(el, peek(n) & 0xF)  -- low nibble
    # 8192 = 0x2000, 12501 = 0x30D5, so 4310 bytes → 8620 nibbles.
    el_src = data[0x2000:0x30D6]
    el_src_out = os.path.join(OUT_DIR, "el_src.bin")
    with open(el_src_out, "wb") as f:
        f.write(el_src)
    print(f"el_src.bin:       {len(el_src)} bytes -> {el_src_out}")

    # Sanity-check: last nibble index referenced is dx[44]=8619 (1-indexed).
    # el has 2*4310=8620 entries, so el[8619] is valid (1-indexed).
    assert len(el_src) * 2 >= 8620, "el_src too short"

    # dg: compressed tile/entity blob
    dg = find_dg_binary(data)
    if dg:
        dg_out = os.path.join(OUT_DIR, "dg.bin")
        with open(dg_out, "wb") as f:
            f.write(dg)
        print(f"dg.bin:           {len(dg)} bytes -> {dg_out}")
    else:
        print("WARNING: dg= not found in code section — dumping code snippet for inspection")
        code = extract_code_section(data)
        snippet_path = os.path.join(OUT_DIR, "code_section_snippet.txt")
        with open(snippet_path, "w", encoding="utf-8", errors="replace") as f:
            f.write(code[:8000])
        print(f"  Wrote first 8000 chars of code section to {snippet_path}")

    print("Done.")


if __name__ == "__main__":
    main()
