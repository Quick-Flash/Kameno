#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Pinned local PAL commercial smoke, repeatability and profile comparison."""
import argparse
import importlib.util
import json
from pathlib import Path
import sys
import zipfile

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("nes_smoke", HERE / "nes-smoke.py")
smoke = importlib.util.module_from_spec(spec)
spec.loader.exec_module(smoke)
PINS = [
    {
        "name": "Super Mario Bros. (Europe)",
        "archive_sha256": "cb878f6e50b17cafca9fa5c200d7028a06e7592a6689f40018d1fb9bc6f0886e",
        "rom_sha256": "ff69421b584ce898b3d4b3ab57202900c079c45cdface84d654d0368ad796ffe",
        "header": "4e45531a020101080000000001000001"
    },
    {
        "name": "Super Mario Bros. 3 (Europe)",
        "archive_sha256": "73429f7e9adcfc83e5cccce9ed5d5f05f78706d971334c5a7d4b48788bfce8e4",
        "rom_sha256": "6c950f9864db8621bebbcc5e61fc3a8ff92437478b262a303c3d0dbd68d897f1",
        "header": "4e45531a101040080000070001000001"
    },
    {
        "name": "Mega Man 2 (Europe)",
        "archive_sha256": "4a219106bf552bdff8cd9052d1074ab7f1ec270502c021c96c45d723af471b8d",
        "rom_sha256": "953fa3cb57c1dd62afbd0a390ecbf888a99f7fe14f4d59fdf4ad2b5b1aa3fcd9",
        "header": "4e45531a100010080000000701000001"
    }
]


def verify(library, pin):
    archive = library / (pin["name"] + ".zip")
    if smoke.sha256(archive.read_bytes()) != pin["archive_sha256"]:
        raise RuntimeError(f"archive digest mismatch: {archive}")
    with zipfile.ZipFile(archive) as z:
        names = [name for name in z.namelist() if name.lower().endswith(".nes")]
        if names != [pin["name"] + ".nes"]:
            raise RuntimeError(f"unexpected archive members: {archive}")
        data = z.read(names[0])
    if smoke.sha256(data) != pin["rom_sha256"] or data[:16].hex() != pin["header"]:
        raise RuntimeError(f"ROM/header digest mismatch: {archive}")
    if (data[7] & 12) != 8 or (data[12] & 3) != 1:
        raise RuntimeError(f"pinned cartridge is not NES 2.0 PAL: {archive}")


def captures(result):
    return [(i["frame"], i.get("raw_sha256"), i.get("png_sha256")) for i in result.get("images", [])]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate", type=Path, action="append", required=True)
    parser.add_argument("--library", type=Path, default=Path.home() / "Downloads/NES/NES")
    parser.add_argument("--frames", type=int, default=3600)
    parser.add_argument("--output", type=Path, default=Path("target/emulators/nes-pal/results.json"))
    args = parser.parse_args()
    if args.frames < 1:
        parser.error("frames must be positive")
    library = args.library.expanduser().resolve()
    output = args.output.resolve()
    output.parent.mkdir(parents=True, exist_ok=True)
    for pin in PINS:
        verify(library, pin)
    results = []
    baseline = {}
    for index, path in enumerate(args.candidate):
        candidate = path.resolve()
        root = output.parent / f"candidate-{index+1}-{candidate.parent.name}"
        for pin in PINS:
            first = smoke.run_one(candidate, library, root, pin["name"], args.frames)
            repeat = smoke.run_one(candidate, library, root / "repeat", pin["name"], args.frames)
            first["repeat_trace_sha256"] = repeat.get("trace_sha256")
            first["repeatable"] = (repeat.get("passed", False)
                and first.get("trace_sha256") == repeat.get("trace_sha256")
                and captures(first) == captures(repeat))
            signature = (first.get("trace_sha256"), captures(first))
            if index == 0:
                baseline[pin["name"]] = signature
            first["profile_equal"] = baseline[pin["name"]] == signature
            first["passed"] = first.get("passed", False) and first["repeatable"] and first["profile_equal"]
            command = [str(candidate), first["rom"], str(args.frames),
                       "--input", str(root / "roms" / pin["name"] / "input.txt"), "--stats"]
            stats_run = smoke.subprocess.run(command, capture_output=True, timeout=180)
            stats_lines = [line.removeprefix("NES_STATS ") for line in stats_run.stderr.decode("utf-8", "replace").splitlines() if line.startswith("NES_STATS ")]
            stats = json.loads(stats_lines[0]) if len(stats_lines) == 1 else {}
            expected = {"frames": args.frames, "lines": args.frames * 240,
                        "audio_samples": args.frames * 882, "region": "pal",
                        "samples_per_frame": 882, "cpu_clock": 1662607,
                        "line_clocks": 106, "remainder_add": 9, "remainder_mod": 16,
                        "vblank_lines": 70}
            first["stats"] = stats
            first["stats_command"] = command
            first["stats_trace_sha256"] = smoke.sha256(stats_run.stdout)
            first["accounting_ok"] = stats_run.returncode == 0 and stats == expected and first["stats_trace_sha256"] == first["trace_sha256"]
            first["passed"] = first["passed"] and first["accounting_ok"]
            first["candidate"] = str(candidate)
            first["candidate_sha256"] = smoke.sha256(candidate.read_bytes())
            results.append(first)
            print(f"{candidate.parent.name}: {pin['name']}: {'PASS' if first['passed'] else 'FAIL'}", flush=True)
    passed = len(results) == len(PINS) * len(args.candidate) and all(r["passed"] for r in results)
    report = {"frames": args.frames, "expected_region": "PAL", "header_pins": PINS,
              "results": results, "passed": passed}
    output.write_text(json.dumps(report, indent=2) + "\n")
    print(output)
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
