"""Extract dg binary blob and dx offset table from mario.p8 (raw Lua source).

mario.p8 stores dg as a raw binary Lua string literal using the
single-quote delimiter.  Non-ASCII bytes in the Lua string are stored as
their raw byte values (no UTF-8 re-encoding) because mario.p8 is the
native PICO-8 text format (Latin-1 / binary-clean).

The closing quote is the first unescaped "'" after the opening one.
We also handle \\ and \0 but NOT multi-byte escape sequences.
"""

import os, sys

SRC = os.path.join(os.path.dirname(__file__), "mario.p8")
OUT_DIR = os.path.normpath(os.path.join(
    os.path.dirname(__file__),
    "..", "..", "..",
    "supren", "crates", "games", "src", "mario", "data"
))


def extract_lua_string(raw: bytes, varname: bytes, quote: int) -> bytes:
    """Find varname=<quote>...<quote> and return decoded content bytes."""
    marker = varname + bytes([ord("="), quote])
    idx = raw.find(marker)
    if idx == -1:
        return b""
    i = idx + len(marker)
    result = bytearray()
    while i < len(raw):
        b = raw[i]
        if b == quote:
            break
        if b == ord("\\"):
            i += 1
            if i >= len(raw):
                break
            nb = raw[i]
            if nb == ord("0"):
                result.append(0)
            elif nb == ord("n"):
                result.append(10)
            elif nb == ord("r"):
                result.append(13)
            elif nb == ord("\\"):
                result.append(ord("\\"))
            else:
                result.append(nb)
        else:
            result.append(b)
        i += 1
    return bytes(result)


def main():
    os.makedirs(OUT_DIR, exist_ok=True)
    with open(SRC, "rb") as f:
        raw = f.read()
    print(f"mario.p8: {len(raw)} bytes")

    # dg uses single-quote delimiters
    dg = extract_lua_string(raw, b"dg", ord("'"))
    if not dg:
        dg = extract_lua_string(raw, b"dg", ord('"'))
    if dg:
        out = os.path.join(OUT_DIR, "dg.bin")
        with open(out, "wb") as f:
            f.write(dg)
        print(f"dg.bin: {len(dg)} bytes -> {out}")
        print(f"  dg[1]={dg[0]} dg[2]={dg[1]} dg[3]={dg[2]}")
        print(f"  dg[5..8]={list(dg[4:8])} (tile type 0 record)")
    else:
        print("ERROR: dg not found")

    # dx is a split() call with ASCII numbers - easy to read
    dx_marker = b'dx=split"'
    idx = raw.find(dx_marker)
    if idx != -1:
        end = raw.find(b'"', idx + len(dx_marker))
        dx_str = raw[idx + len(dx_marker):end].decode("ascii")
        vals = [int(x) for x in dx_str.split(",")]
        print(f"dx table: {len(vals)} entries, last={vals[-1]}")
        print(f"  {vals}")
    else:
        print("dx not found")


if __name__ == "__main__":
    main()
