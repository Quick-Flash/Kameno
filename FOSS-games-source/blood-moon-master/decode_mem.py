"""Replicate `load_mem()` (blood_moon.p8:305-314) exactly, decoding the
giant embedded `mem` hex string literal into the two extended-memory
blobs it produces, then cross-reference every peek/mget address found
while reading the source against the real decoded bytes -- Phase 0 of
BLOODMOON_PORT_PLAN.md. Nothing here is guessed; every printed value is
read directly from either this decode or the cart-PNG-derived map.bin.

load_mem()'s exact algorithm:
    for i = 0,18432,2 do
        st = sub(mem,i+1,i+2)
        poke(32768 + i/2,tonum("0x"..st))
    end
    for i = 18432,#mem do
        st = sub(mem,i+1,i+1)
        poke(41984 + i-18432,tonum("0x0"..st))
    end
-- first 18432 chars: pairs of hex digits, one full byte each, written to
   32768 (0x8000) onward. i/2 goes 0..9216, so this writes 9217 addresses
   (32768..41984 inclusive) -- 9217 bytes from 9216 byte-pairs (i=0..18430
   step 2 is 9216 iterations; PICO-8's `for i=0,18432,2` is inclusive of
   the endpoint 18432 itself as one more iteration, an off-by-one worth
   keeping faithfully rather than "fixing").
-- remainder of the string (from char 18432 to the end): single hex
   digits, one nibble-as-a-whole-byte each, written to 41984 onward.
"""

import re

SRC = "/home/quickflash/dev/Supren/FOSS-games-source/blood-moon-master/blood_moon.p8"
MAP_BIN = "/home/quickflash/dev/Supren/FOSS-games-source/blood-moon-master/map.bin"


def extract_mem_string() -> str:
    text = open(SRC, encoding="utf-8", errors="replace").read()
    m = re.search(r'^mem = "([0-9a-fA-F]*)"', text, re.MULTILINE)
    if not m:
        raise SystemExit("could not find `mem = \"...\"` line in source")
    return m.group(1)


def load_mem(mem: str) -> dict[int, int]:
    """Returns {absolute_address: byte_value} exactly matching every
    poke() the real load_mem() would perform."""
    out: dict[int, int] = {}
    # First loop: i = 0, 2, 4, ..., 18432 (inclusive endpoint, PICO-8 `for`
    # semantics) -- pairs of hex chars, 1-indexed sub() in the source.
    i = 0
    while i <= 18432:
        st = mem[i:i + 2]
        if len(st) == 2:
            out[32768 + i // 2] = int(st, 16)
        i += 2
    # Second loop: i = 18432 .. len(mem)-1, single hex chars.
    for i in range(18432, len(mem)):
        st = mem[i:i + 1]
        if st:
            out[41984 + i - 18432] = int(st, 16)
    return out


def main() -> None:
    mem = extract_mem_string()
    print(f"mem string length: {len(mem)} chars")
    poked = load_mem(mem)
    addrs = sorted(poked)
    print(f"poked address range: 0x{addrs[0]:04X}-0x{addrs[-1]:04X} ({len(poked)} bytes)")

    def peek(addr: int) -> int:
        if addr in poked:
            return poked[addr]
        raise KeyError(f"0x{addr:04X} not written by load_mem()")

    map_bin = open(MAP_BIN, "rb").read()

    def map_peek(addr: int) -> int:
        """peek() into the STANDARD cart map region (0x1000-0x2FFF),
        addressed the same way as map.bin's [rows0-31][rows32-63] layout."""
        if 0x2000 <= addr < 0x3000:
            return map_bin[addr - 0x2000]
        if 0x1000 <= addr < 0x2000:
            return map_bin[0x1000 + (addr - 0x1000)]
        raise ValueError(f"0x{addr:04X} outside standard map region")

    print("\n=== 0x2040/0x2044: random-move offset LUTs (es_table[1], peek(8256+dir)/peek(8260+dir), dir=0..3) ===")
    for base, name in [(8256, "x (hsp)"), (8260, "y (vsp)")]:
        vals = [map_peek(base + d) for d in range(4)]
        print(f"  {name}: raw={vals}  as (-1+v): {[v - 1 for v in vals]}")

    print("\n=== 0x2800 (10240): enemy stat table, 16 bytes/type ===")
    print("  ind+0 sp, +1/+2 s_table idx, +3 af, +4..7 timer ranges, +8 hp, +9 pj, +11 bspd*2, +12 solid")
    for n in range(1, 13):
        ind = 10240 + (n - 1) * 16
        try:
            row = [map_peek(ind + k) for k in range(16)]
        except ValueError:
            break
        print(f"  n={n:2d} ind=0x{ind:04X}: {row}")

    print("\n=== 0x2F80 (12160): custom base palette, peek(12160+i) for i=1..15 ===")
    pal = [map_peek(12160 + i) for i in range(1, 16)]
    print(f"  values: {pal}")
    print(f"  all < 16 (same-palette reorder)? {all(v < 16 for v in pal)}")
    print(f"  any >= 128 (secondary/dark bank)? {any(v >= 128 for v in pal)}")

    print("\n=== in_map_table data: mget(64+i, 2+y) for y=0,1,2 (columns 64-74) ===")
    for y in range(0, 3):
        row = [map_peek(0x2000 + (2 + y) * 128 + (64 + i)) for i in range(11)]
        print(f"  y={y} (map row {2+y}): {row}")

    print("\n=== projectile velocity LUT: mget(64+dir,1) / mget(68+dir,1), dir=0..3 ===")
    hsp = [map_peek(0x2000 + 1 * 128 + (64 + d)) for d in range(4)]
    vsp = [map_peek(0x2000 + 1 * 128 + (68 + d)) for d in range(4)]
    print(f"  hsp raw={hsp} as (v-2): {[v-2 for v in hsp]}")
    print(f"  vsp raw={vsp} as (v-2): {[v-2 for v in vsp]}")

    print("\n=== 0x8000 (32768): room column-pattern table, first few 14-byte columns ===")
    for n in range(6):
        col = [peek(32768 + n * 14 + j) for j in range(14)]
        print(f"  pattern {n}: {col}")

    print("\n=== 0x8E00 (36352): per-room 16-col pattern-id row, room (mx=0,my=0) and (7,5) [new-game spawn room] ===")
    for memx, memy in [(0, 0), (7, 5), (1, 0), (4, 0)]:
        offset = memx * 288 + memy * 18
        row = [peek(36352 + i + offset) for i in range(16)]
        ret = peek(36368 + offset)
        print(f"  room ({memx},{memy}) offset={offset}: cols={row} return-byte(0x8E10+off)={ret}")

    print("\n=== 0xA200 (41472): secrets table, a few rooms, 2 bytes/room ===")
    for loc in range(0, 20):
        ind = 41472 + loc * 2
        b0 = peek(ind)
        b1 = peek(ind + 1)
        spx = b0 % 16
        spy = b0 // 16
        st = f"{b1:02d}"
        n1 = int(st[-2], 16) if len(st) >= 2 else int(st, 16)
        n2 = int(st[-1], 16)
        print(f"  loc={loc:3d} ind=0x{ind:04X}: b0={b0:3d}(spx={spx},spy={spy}) b1={b1:3d} tostr(b1,1)={st!r} n1={n1} n2={n2}")

    print("\n=== 0xA400 (41984): per-room draw-palette table, ids 0..15, 4 bytes each ===")
    for n in range(16):
        row = [peek(41984 + n * 4 + i) for i in range(4)]
        print(f"  n={n:2d}: {row}")

    print("\n=== 0xA440 (42048): enemy-spawn-pair table, rooms 0..20 ===")
    for room in range(21):
        e1 = peek(42048 + room * 2)
        e2 = peek(42048 + room * 2 + 1)
        print(f"  room={room:3d}: e1={e1} e2={e2}")

    print("\n=== 0xA640 (42560): animation lookup table, af=0..3, dir=0..3, 6 bytes each ===")
    for af in range(4):
        for d in range(4):
            ind = 42560 + af * 24 + d * 6
            row = [peek(ind + k) for k in range(6)]
            print(f"  af={af} dir={d} ind=0x{ind:04X}: {row}")

    print("\n=== save-slot area (0x5E00/24064): not in load_mem() or cart map -- persistent cartdata, starts zeroed ===")
    print("  (nothing to decode here; this is runtime-persistent storage, not cart-baked data)")


if __name__ == "__main__":
    main()
