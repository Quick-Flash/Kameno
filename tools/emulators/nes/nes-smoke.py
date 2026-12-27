#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Run deterministic commercial NES smoke checks and export review PNGs."""

import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import sys
import time
import zlib
import zipfile


ROM_NAMES = [
    "Super Mario Bros. (World)",
    "Super Mario Bros. 3 (USA) (Rev 1)",
    "Legend of Zelda, The (USA) (Rev 1)",
    "Mega Man 2 (USA)",
    "Mega Man 3 (USA)",
    "Kirby's Adventure (USA) (Rev 1)",
    "Castlevania (USA) (Rev 1)",
    "Metroid (USA)",
    "Punch-Out!! (USA)",
    "Tetris (USA)",
    "Dr. Mario (Japan, USA) (En) (Rev 1)",
    "DuckTales (USA)",
    "Contra (USA)",
    "Ninja Gaiden (USA)",
    "Final Fantasy (USA)",
]
CAPTURE_FRAMES = (300, 1200, 3600)
FRAME_BYTES = 256 * 240 * 4


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def write_png(path, rgba_le):
    rows = []
    for y in range(8, 232):
        row = bytearray([0])
        for x in range(8, 248):
            i = (y * 256 + x) * 4
            # Raw words are little-endian ARGB u32: memory bytes are B, G, R, A.
            row.extend((rgba_le[i + 2], rgba_le[i + 1], rgba_le[i]))
        rows.append(bytes(row))

    def chunk(kind, payload):
        return struct.pack(">I", len(payload)) + kind + payload + struct.pack(">I", zlib.crc32(kind + payload) & 0xFFFFFFFF)

    image = b"\x89PNG\r\n\x1a\n"
    image += chunk(b"IHDR", struct.pack(">IIBBBBB", 240, 224, 8, 2, 0, 0, 0))
    image += chunk(b"IDAT", zlib.compress(b"".join(rows), 9))
    image += chunk(b"IEND", b"")
    path.write_bytes(image)


def input_script(frames, path):
    # Controller 1 bits in imported core: A=15, Start=12, Right=8.
    masks = [0] * (frames + 1)
    for frame in range(120, frames + 1):
        mask = 0
        if frame < 126:
            mask |= 1 << 12
        if frame >= 120 and (frame - 120) % 120 < 6:
            mask |= 1 << 15
        if ((frame - 120) // 600) % 2 == 0:
            mask |= 1 << 8
        masks[frame] = mask
    path.write_text("".join(f"{frame} {mask:04x}\n" for frame, mask in enumerate(masks)), encoding="ascii")
    return {
        "start": {"first_frame": 120, "duration_frames": 6},
        "a": {"first_frame": 120, "period_frames": 120, "duration_frames": 6},
        "right": {"first_frame": 120, "alternating_spell_frames": 600},
        "mask_encoding": "controller 1, A=0x8000, Start=0x1000, Right=0x0100",
    }


def find_archive(library, name):
    matches = [p for p in library.rglob("*.zip") if p.stem == name]
    if len(matches) != 1:
        raise RuntimeError(f"{name}: expected exactly one matching zip, found {len(matches)}")
    return matches[0]


def extract_rom(archive, destination):
    with zipfile.ZipFile(archive) as zf:
        bad = zf.testzip()
        if bad is not None:
            raise RuntimeError(f"{archive}: corrupt zip member {bad}")
        entries = [info for info in zf.infolist() if not info.is_dir() and info.filename.lower().endswith(".nes")]
        if len(entries) != 1:
            raise RuntimeError(f"{archive}: expected one .nes member, found {len(entries)}")
        info = entries[0]
        data = zf.read(info)
    if len(data) < 16 or data[:4] != b"NES\x1a":
        raise RuntimeError(f"{archive}: invalid or truncated iNES header")
    trainer = 512 if data[6] & 4 else 0
    prg = data[4] * 16384
    chr_size = data[5] * 8192
    if len(data) < 16 + trainer + prg + chr_size:
        raise RuntimeError(f"{archive}: truncated ROM ({len(data)} bytes, header requires {16 + trainer + prg + chr_size})")
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_bytes(data)
    return data


def run_one(candidate, library, root, name, frames):
    archive = find_archive(library, name)
    out_dir = root / "roms" / name
    raw_dir = out_dir / "raw"
    raw_dir.mkdir(parents=True, exist_ok=True)
    rom_path = root / "roms" / f"{name}.nes"
    rom = extract_rom(archive, rom_path)
    script_path = out_dir / "input.txt"
    script_info = input_script(frames, script_path)
    captures = tuple(frame for frame in CAPTURE_FRAMES if frame <= frames)
    for frame in captures:
        (raw_dir / f"frame-{frame}.argb").unlink(missing_ok=True)
    command = [str(candidate), str(rom_path), str(frames), "--raw", str(raw_dir), "--at", ",".join(map(str, captures)), "--input", str(script_path)]
    started = time.monotonic()
    record = {
        "name": name,
        "archive": str(archive),
        "archive_sha256": sha256(archive.read_bytes()),
        "rom": str(rom_path),
        "rom_sha256": sha256(rom),
        "frames_requested": frames,
        "command": command,
        "input_script": script_info,
    }
    try:
        completed = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=180, check=False)
        record.update({"exit_code": completed.returncode, "timed_out": False, "elapsed_seconds": round(time.monotonic() - started, 3), "stderr": completed.stderr.decode("utf-8", "replace")[-4000:]})
        (out_dir / "trace.txt").write_bytes(completed.stdout)
        record["trace_sha256"] = sha256(completed.stdout)
        trace_lines = completed.stdout.decode("utf-8", "replace").splitlines()
        trace_frames = []
        try:
            trace_frames = [int(line.split()[0]) for line in trace_lines]
        except (IndexError, ValueError):
            trace_frames = []
        record["trace_line_count"] = len(trace_lines)
        record["trace_final_frame"] = trace_frames[-1] if trace_frames else None
        record["trace_valid"] = len(trace_frames) == frames and trace_frames == list(range(1, frames + 1))
    except subprocess.TimeoutExpired as error:
        record.update({"exit_code": None, "timed_out": True, "elapsed_seconds": round(time.monotonic() - started, 3), "stderr": (error.stderr or b"").decode("utf-8", "replace")[-4000:]})
        (out_dir / "trace.txt").write_bytes(error.stdout or b"")
    images = []
    for frame in captures:
        raw_path = raw_dir / f"frame-{frame}.argb"
        if not raw_path.exists():
            images.append({"frame": frame, "raw": str(raw_path), "missing": True})
            continue
        raw = raw_path.read_bytes()
        if len(raw) != FRAME_BYTES:
            images.append({"frame": frame, "raw": str(raw_path), "size": len(raw), "invalid_size": True})
            continue
        png_path = out_dir / f"frame-{frame}.png"
        write_png(png_path, raw)
        cropped_colors = set((raw[i + 2], raw[i + 1], raw[i]) for y in range(8, 232) for x in range(8, 248) for i in ((y * 256 + x) * 4,))
        images.append({"frame": frame, "raw": str(raw_path), "raw_sha256": sha256(raw), "png": str(png_path), "png_sha256": sha256(png_path.read_bytes()), "distinct_cropped_pixels": len(cropped_colors), "nonblank": len(cropped_colors) > 1})
    record["images"] = images
    record["nonblank_by_1200"] = any(img.get("nonblank") for img in images if img["frame"] <= 1200)
    record["passed"] = record["exit_code"] == 0 and not record["timed_out"] and record.get("trace_valid", False) and record["nonblank_by_1200"] and all("png" in img for img in images)
    return record


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate", type=Path, default=Path("target/debug/nes_reference"))
    parser.add_argument("--library", type=Path, default=Path.home() / "Downloads/NES/NES")
    parser.add_argument("--frames", type=int, default=3600)
    parser.add_argument("--only", choices=ROM_NAMES)
    parser.add_argument("--output", type=Path, default=Path("target/emulators/nes-smoke/report.json"))
    args = parser.parse_args()
    if args.frames <= 0:
        parser.error("--frames must be positive")
    candidate = args.candidate.resolve()
    library = args.library.expanduser().resolve()
    if not candidate.is_file():
        parser.error(f"candidate not found: {candidate}")
    if not library.is_dir():
        parser.error(f"ROM library not found: {library}")
    root = Path("target/emulators/nes-smoke").resolve()
    root.mkdir(parents=True, exist_ok=True)
    names = [args.only] if args.only else ROM_NAMES
    results = []
    for name in names:
        try:
            results.append(run_one(candidate, library, root, name, args.frames))
        except Exception as error:
            results.append({"name": name, "passed": False, "error": str(error)})
    report = {"candidate": str(candidate), "candidate_sha256": sha256(candidate.read_bytes()), "library": str(library), "frames": args.frames, "timeout_seconds": 180, "capture_frames": [frame for frame in CAPTURE_FRAMES if frame <= args.frames], "results": results, "passed": len(results) == len(names) and all(result.get("passed") for result in results)}
    report_path = args.output.resolve()
    report_path.parent.mkdir(parents=True, exist_ok=True)
    report_path.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(report_path)
    print(f"{sum(bool(r.get('passed')) for r in results)}/{len(results)} ROMs passed")
    return 0 if report["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
