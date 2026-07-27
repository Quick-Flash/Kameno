"""Write the extended-memory blob (0x8000-0xA69F) that `load_mem()`
produces to `ext_mem.bin`, for embedding via `include_bytes!`. Addressed
as `ext_mem[addr - 0x8000]` in Rust.
"""

import decode_mem as dm

OUT = "/home/quickflash/dev/Supren/FOSS-games-source/blood-moon-master/ext_mem.bin"
BASE = 0x8000


def main() -> None:
    mem = dm.extract_mem_string()
    poked = dm.load_mem(mem)
    addrs = sorted(poked)
    lo, hi = addrs[0], addrs[-1]
    print(f"range: 0x{lo:04X}-0x{hi:04X} ({len(addrs)} addresses)")
    assert lo == BASE, f"expected base 0x{BASE:04X}, got 0x{lo:04X}"

    gaps = []
    prev = addrs[0]
    for a in addrs[1:]:
        if a != prev + 1:
            gaps.append((prev, a))
        prev = a
    print("gaps:", gaps)
    assert not gaps, "extended-memory blob must be contiguous"

    size = hi - lo + 1
    buf = bytearray(size)
    for addr, val in poked.items():
        buf[addr - BASE] = val

    with open(OUT, "wb") as f:
        f.write(bytes(buf))
    print(f"wrote {OUT}: {len(buf)} bytes")


if __name__ == "__main__":
    main()
