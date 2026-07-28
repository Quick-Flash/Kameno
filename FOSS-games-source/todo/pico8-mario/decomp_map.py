"""Decompress the PICO-8 map and sprite-remapping data from smbp8.p8.png
using the PX9 Huffman algorithm (mario's dh() function).

mario's _init() does:
  memcpy(32768, 8192, 8960)          -- copy cart[0x2000..0x43FF] to RAM
  dh(37077, mget, mset)              -- decompress map via RAM[37077..]
  dh(37881, sget, sset)              -- decompress sprite via RAM[37881..]

RAM address 37077 = 32768 + 4309, so reads from cart[8192+4309] = cart[12501].
RAM address 37881 = 32768 + 5113, so reads from cart[8192+5113] = cart[13305].

Outputs:
  map.bin       -- 128x64 bytes (8192 bytes), one tile ID per cell
"""

import os
import sys
try:
    from PIL import Image
except ImportError:
    print("Install Pillow: pip install Pillow", file=sys.stderr)
    sys.exit(1)

SRC_PNG = os.path.join(os.path.dirname(__file__), "smbp8.p8.png")
OUT_DIR = os.path.normpath(os.path.join(
    os.path.dirname(__file__),
    "..", "..", "..",
    "supren", "crates", "games", "src", "mario", "data"
))

MAP_W = 128
MAP_H = 64


# ── PNG → cart bytes ──────────────────────────────────────────────────────

def decode_cart_bytes(png_path: str) -> bytearray:
    """Decode the 160x205 PICO-8 cart PNG to raw cart bytes."""
    im = Image.open(png_path).convert("RGBA")
    w, h = im.size
    px = im.load()
    data = bytearray(w * h)
    i = 0
    for y in range(h):
        for x in range(w):
            r, g, b, a = px[x, y]
            data[i] = ((b & 3) << 0) | ((g & 3) << 2) | ((r & 3) << 4) | ((a & 3) << 6)
            i += 1
    return data


# ── PX9 bit-stream ────────────────────────────────────────────────────────

class BitStream:
    """Bit-level reader over a byte slice.  LSB-first within each byte,
    matching PICO-8's dh() bit ordering (lshr / shl operations)."""

    def __init__(self, data: bytearray, start_byte: int):
        self.data = data
        self.bit_pos = start_byte * 8

    def read(self, num_bits: int) -> int:
        """Read num_bits bits from the stream (LSB first)."""
        if num_bits == 0:
            return 0
        val = 0
        for i in range(num_bits):
            byte_i = self.bit_pos // 8
            bit_i = self.bit_pos % 8
            if byte_i < len(self.data):
                val |= ((self.data[byte_i] >> bit_i) & 1) << i
            self.bit_pos += 1
        return val

    def read_gn(self, base: int = 0) -> int:
        """Self-delimiting integer decode: read 1 bit, then 2, then 3, ...
        until the value is strictly less than 2^n - 1.  Start accumulating
        from `base` (n(0) → base 0, n(1) → base 1 in mario's dh)."""
        n = 0
        acc = base
        while True:
            n += 1
            d = self.read(n)
            acc += d
            if d < (1 << n) - 1:
                return acc


# ── PX9 decompressor (mario's dh()) ──────────────────────────────────────

def dh_decompress(cart: bytearray, start_cart_addr: int,
                  write_fn) -> None:
    """Port of mario's dh(n, a_fn, r_fn).

    cart             -- decoded cart byte array
    start_cart_addr  -- byte address in cart where compressed data starts
    write_fn         -- callable(col, row, tile_id) for output
    """
    bs = BitStream(cart, start_cart_addr)

    def move_to_front(lst: list, val):
        try:
            idx = lst.index(val)
        except ValueError:
            return
        lst.insert(0, lst.pop(idx))

    width  = bs.read_gn(0)   # number of columns - 1
    height = bs.read_gn(0)   # number of rows - 1
    bits   = bs.read_gn(1)   # bits per symbol
    count  = bs.read_gn(1)   # number of distinct symbols

    el = [bs.read(bits) for _ in range(count)]

    predictions: dict = {}
    run_counter = 0
    predicted = False  # t in Lua

    for row in range(height + 1):
        for col in range(width + 1):
            run_counter -= 1
            if run_counter < 1:
                run_counter = bs.read_gn(1)
                predicted = not predicted

            # Context = value above (row > 0) via read-back
            context = 0  # filled below after first write

            pred_list = predictions.get(context)
            if pred_list is None:
                pred_list = list(el)
                predictions[context] = pred_list

            if predicted:
                idx = 0
            else:
                idx = bs.read_gn(2)  # n"2" in mario = base-2 self-delimiting

            val = pred_list[idx]
            move_to_front(pred_list, val)
            move_to_front(el, val)
            write_fn(col, row, val)


# The context ('a') in dh() is the value at (col, row-1), read via the
# `a` callback (which is mget/sget).  We need a 2-pass approach or we
# track it ourselves.
# Re-implementing with proper context tracking:

def dh_decompress_v2(cart: bytearray, start_cart_addr: int,
                     grid_w: int, grid_h: int) -> bytearray:
    """Full faithful port of dh() with context tracking.

    Returns a bytearray of grid_w * grid_h bytes (row-major).
    """
    bs = BitStream(cart, start_cart_addr)

    def move_to_front(lst: list, val):
        try:
            idx = lst.index(val)
        except ValueError:
            return
        lst.insert(0, lst.pop(idx))

    width  = bs.read_gn(0)
    height = bs.read_gn(0)
    bits   = bs.read_gn(1)
    count  = bs.read_gn(1)

    el = [bs.read(bits) for _ in range(count)]

    print(f"  PX9 header: width={width+1} height={height+1} "
          f"bits={bits} symbols={count} el={el[:8]}...")

    # output grid
    out = bytearray((width + 1) * (height + 1))

    def vget(col, row):
        if row < 0 or col < 0:
            return 0
        return out[row * (width + 1) + col]

    def vset(col, row, val):
        out[row * (width + 1) + col] = val

    predictions: dict = {}
    run_counter = 0
    predicted = False

    for row in range(height + 1):
        for col in range(width + 1):
            run_counter -= 1
            if run_counter < 1:
                run_counter = bs.read_gn(1)
                predicted = not predicted

            context = vget(col, row - 1) if row > 0 else 0

            pred_list = predictions.get(context)
            if pred_list is None:
                pred_list = list(el)
                predictions[context] = pred_list

            if predicted:
                idx = 0
            else:
                # n"2" in Lua gives values >=2 (1-indexed); convert to 0-indexed
                idx = max(0, min(bs.read_gn(2) - 1, len(pred_list) - 1))

            val = pred_list[idx]
            move_to_front(pred_list, val)
            move_to_front(el, val)
            vset(col, row, val)

    return out


def main():
    os.makedirs(OUT_DIR, exist_ok=True)
    print(f"Reading cart: {SRC_PNG}")
    cart = decode_cart_bytes(SRC_PNG)
    print(f"Cart: {len(cart)} bytes")

    # memcpy(32768, 8192, 8960): cart[8192..17152] → RAM[32768..41728]
    # dh(37077,...) → starts at RAM[37077] = cart[8192 + (37077-32768)] = cart[12501]
    map_start = 8192 + (37077 - 32768)   # = 12501
    print(f"\nDecompressing map data (cart byte {map_start})...")
    map_data = dh_decompress_v2(cart, map_start, MAP_W, MAP_H)

    out_path = os.path.join(OUT_DIR, "map.bin")
    with open(out_path, "wb") as f:
        f.write(map_data)
    print(f"  map.bin: {len(map_data)} bytes -> {out_path}")

    # Sanity check: count unique tile IDs
    unique = set(map_data)
    print(f"  Unique tile IDs: {sorted(unique)[:20]}{'...' if len(unique)>20 else ''}")

    print("\nDone.")


if __name__ == "__main__":
    main()
