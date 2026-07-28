"""Find and extract dg binary string from mario_readable.lua."""
import os

SRC = os.path.join(os.path.dirname(__file__), "mario_readable.lua")
OUT = os.path.join(
    os.path.dirname(__file__),
    "..", "..", "..",
    "supren", "crates", "games", "src", "mario", "data", "dg.bin"
)
OUT = os.path.normpath(OUT)

with open(SRC, "rb") as f:
    raw = f.read()

# Try single-quote variant first
for marker, quote_byte in [(b"dg='", ord("'")), (b'dg="', ord('"'))]:
    idx = raw.find(marker)
    if idx != -1:
        print(f"Found '{marker}' at byte offset {idx}")
        start = idx + len(marker)
        end = raw.find(bytes([quote_byte]), start)
        print(f"String span: [{start}, {end}), length = {end - start}")
        dg_bytes = raw[start:end]
        print(f"First 30 raw bytes: {list(dg_bytes[:30])}")
        print(f"Last  10 raw bytes: {list(dg_bytes[-10:])}")
        with open(OUT, "wb") as fout:
            fout.write(dg_bytes)
        print(f"Written to: {OUT}")
        break
else:
    print("ERROR: dg= not found")

# Also verify dx values from the source
dx_marker = b'dx=split"'
idx2 = raw.find(dx_marker)
if idx2 != -1:
    end2 = raw.find(b'"', idx2 + len(dx_marker))
    dx_str = raw[idx2 + len(dx_marker):end2].decode("ascii", errors="replace")
    dx_vals = [int(x) for x in dx_str.split(",")]
    print(f"\ndx table ({len(dx_vals)} entries): {dx_vals}")
    print(f"dx[1] = {dx_vals[0]}, dx[43] = {dx_vals[-1]}")
