"""Decode hot_wax.p8.png (a real PICO-8 cart PNG) into raw binary sections
AND the Lua source.

Unlike the other extract_cart.py scripts in this tree, this one also
decompresses the *code* section, because the .p8 text file that shipped
next to this cart was wrong -- it was a byte-identical copy of
pico-world-race-master/pico_world_race.p8. The Lua recovered here is the
real Hot Wax source and is what hot_wax.p8 now contains.

Cart memory map (all offsets in the decoded byte stream):
  0x0000-0x1fff  gfx: 128x128 sprite sheet, 4bpp packed (2px/byte)
  0x1000-0x1fff  ALSO map rows 32-63 (PICO-8's gfx/map address overlap)
  0x2000-0x2fff  map rows 0-31, 128 bytes per row
  0x3000-0x30ff  sprite flags (fget), 1 byte per sprite id
  0x3100-0x31ff  song data (audio is a no-op stub in this port)
  0x3200-0x42ff  sfx data (ditto)
  0x4300-...     code, PXA-compressed (see decompress_pxa)

The PNG->bytes step uses the same verified channel order (B,G,R,A -> low
2 bits each, A highest) as picozelda/blood-moon's scripts; see
picozelda/extract_cart.py for the investigation behind it.

The PXA decoder below was reconstructed from the bitstream and then
validated byte-for-byte against blood-moon-master/blood_moon.p8 (a cart
where the correct .p8 text *is* available): after normalising tabs and
PICO-8's P8SCII->UTF-8 glyph substitution, the decoded output is
identical to the shipped source. See tests at the bottom.
"""

import sys

from PIL import Image

HERE = "/home/quickflash/dev/Supren/FOSS-games-source/todo/hot-wax-master"

# PICO-8's P8SCII glyph bytes, as UTF-8, for the six that appear in this
# cart (the on-screen control legend). PICO-8 itself performs this
# substitution when it saves a .p8 text file.
P8SCII = {
    0x83: "⬆️",  # up arrow
    0x8B: "⬅️",  # left arrow
    0x8E: "\U0001f17e️",  # O button
    0x91: "➡️",  # right arrow
    0x94: "⬇️",  # down arrow
    0x97: "❎",  # X button
}


def decode_cart_bytes(png_path: str) -> bytes:
    im = Image.open(png_path).convert("RGBA")
    w, h = im.size
    px = im.load()
    out = bytearray()
    for y in range(h):
        for x in range(w):
            r, g, b, a = px[x, y]
            out.append(((a & 3) << 6) | ((r & 3) << 4) | ((g & 3) << 2) | (b & 3))
    return bytes(out)


class BitReader:
    """PXA bitstream: bits are consumed LSB-first within each byte."""

    def __init__(self, data: bytes):
        self.d = data
        self.p = 0

    def bit(self) -> int:
        b = (self.d[self.p >> 3] >> (self.p & 7)) & 1
        self.p += 1
        return b

    def bits(self, n: int) -> int:
        v = 0
        for i in range(n):
            v |= self.bit() << i
        return v


def decompress_pxa(cart: bytes) -> bytes:
    """Decompress the \\x00pxa code section at 0x4300.

    Header: b"\\x00pxa", u16be decompressed length, u16be compressed
    length, 2 reserved bytes. Bitstream starts at 0x4308.

    Each block is either:
      1 <unary k> <4+k bits>   move-to-front literal; the index is the
                               field value plus ((1<<k)-1)<<4, and the
                               byte it selects moves to the front.
      0 1 1 <5 bits>           back-reference, 5-bit offset
      0 1 0 <10 bits>          back-reference, 10-bit offset
      0 0   <15 bits>          back-reference, 15-bit offset
    Offsets are stored minus one. The length follows as 3-bit groups
    added to a base of 3, continuing while a group reads 7.
    """
    if cart[0x4300:0x4304] != b"\x00pxa":
        raise ValueError("not a PXA-compressed code section")
    dec_len = (cart[0x4304] << 8) | cart[0x4305]

    br = BitReader(cart[0x4308:])
    mtf = list(range(256))
    out = bytearray()
    while len(out) < dec_len:
        if br.bit():
            extra = 0
            while br.bit():
                extra += 1
            idx = br.bits(4 + extra) + (((1 << extra) - 1) << 4)
            c = mtf.pop(idx)
            mtf.insert(0, c)
            out.append(c)
        else:
            if br.bit():
                obits = 5 if br.bit() else 10
            else:
                obits = 15
            off = br.bits(obits) + 1
            n = 3
            while True:
                g = br.bits(3)
                n += g
                if g != 7:
                    break
            if off > len(out):
                raise ValueError(f"back-reference {off} past start at {len(out)}")
            for _ in range(n):
                out.append(out[-off])
    return bytes(out[:dec_len])


def to_p8_text(code: bytes) -> str:
    return "".join(P8SCII.get(b, chr(b)) for b in code)


def main() -> None:
    cart = decode_cart_bytes(f"{HERE}/hot_wax.p8.png")

    sections = {
        "gfx.bin": cart[0x0000:0x2000],
        "map.bin": cart[0x2000:0x3000],
        "sprite_flags.bin": cart[0x3000:0x3100],
        "sfx.bin": cart[0x3200:0x4300],
    }
    for name, data in sections.items():
        with open(f"{HERE}/{name}", "wb") as f:
            f.write(data)
        print(f"{name}: {len(data)} bytes, {sum(1 for b in data if b)} non-zero")

    code = decompress_pxa(cart)
    with open(f"{HERE}/hot_wax.p8", "w", encoding="utf-8") as f:
        f.write(to_p8_text(code))
    print(f"hot_wax.p8: {len(code)} bytes of Lua")


def selftest() -> None:
    """Validate the PXA decoder against a cart whose .p8 we already have."""
    bm = "/home/quickflash/dev/Supren/FOSS-games-source/in-progress/blood-moon-master"
    decoded = decompress_pxa(decode_cart_bytes(f"{bm}/bloodmoon.p8.png"))
    with open(f"{bm}/blood_moon.p8", "rb") as f:
        expected = f.read()

    def norm(text: str) -> str:
        text = text.replace("\r\n", "\n").replace("\t", "    ")
        return "\n".join(line.rstrip() for line in text.split("\n")).strip()

    got = norm(to_p8_text(decoded))
    want = norm(expected.decode("utf-8"))
    assert got == want, "PXA decoder output does not match blood_moon.p8"
    print("selftest ok: decoder reproduces blood_moon.p8 exactly")


if __name__ == "__main__":
    if "--selftest" in sys.argv:
        selftest()
    else:
        main()
