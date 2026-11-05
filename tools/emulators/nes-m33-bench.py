#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Count NES bench-cartridge instructions on Unicorn's Cortex-M33 model."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
CRATE = ROOT / "tools/emulators/m33-bench"
TARGET_DIR = ROOT / "target/emulators/m33-bench"
VENV = ROOT / "target/emulators/unicorn-venv"
PYTHON = VENV / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
CONFIG_ADDR = 0x20081000
RESULT_ADDR = 0x20081020
CONFIG_MAGIC = 0x4E455343
RESULT_MAGIC = 0x4E45534D
FLASH_BASE = 0x10000000
FLASH_SIZE = 0x00800000
RAM_BASE = 0x20000000
RAM_SIZE = 0x00082000
RAMFUNC_START = 0x20000000
RAMFUNC_LIMIT = 0x20070000
CASE_IDS = {
    "nes-busy-bg": 0,
    "nes-busy-spr": 1,
    "nes-busy-apu": 2,
    "nes-busy-mmc1": 3,
    "nes-busy-mmc3": 4,
}
HOST_DIGEST = re.compile(rb"digest=([0-9a-fA-F]{8}) state=([0-9a-fA-F]{8})\s*")


class ElfImage:
    def __init__(self, path: Path):
        self.path = path
        self.data = path.read_bytes()
        if self.data[:4] != b"\x7fELF" or self.data[4:6] != b"\x01\x01":
            raise RuntimeError("expected little-endian ELF32")
        fields = struct.unpack_from("<HHIIIIIHHHHHH", self.data, 16)
        self.machine = fields[1]
        self.entry = fields[3]
        phoff, shoff = fields[4], fields[5]
        phentsize, phnum = fields[8], fields[9]
        shentsize, shnum, shstrndx = fields[10], fields[11], fields[12]
        if self.machine != 40:
            raise RuntimeError(f"ELF machine is {self.machine}, expected ARM (40)")
        self.programs = []
        for index in range(phnum):
            p = struct.unpack_from("<IIIIIIII", self.data, phoff + index * phentsize)
            if p[0] == 1:
                self.programs.append(p)
        raw_sections = [
            struct.unpack_from("<IIIIIIIIII", self.data, shoff + i * shentsize)
            for i in range(shnum)
        ]
        names_header = raw_sections[shstrndx]
        names = self.data[names_header[4] : names_header[4] + names_header[5]]
        self.sections = {}
        self.raw_sections = raw_sections
        for section in raw_sections:
            name_offset = section[0]
            end = names.find(b"\0", name_offset)
            name = names[name_offset:end].decode("ascii", "replace") if name_offset else ""
            self.sections[name] = section
        self.functions = []
        for section in raw_sections:
            # ELF32 SHT_SYMTAB entries link to their symbol-name table.
            if section[1] != 2 or section[9] != 16 or section[6] >= len(raw_sections):
                continue
            strings_header = raw_sections[section[6]]
            strings = self.data[strings_header[4] : strings_header[4] + strings_header[5]]
            for offset in range(section[4], section[4] + section[5], section[9]):
                name_offset, value, size, info, _, index = struct.unpack_from("<IIIBBH", self.data, offset)
                if not name_offset or not size or info & 0x0F != 2 or index == 0:
                    continue
                end = strings.find(b"\0", name_offset)
                if end < 0:
                    continue
                name = strings[name_offset:end].decode("utf-8", "replace")
                address = value & ~1
                self.functions.append((address, address + size, name))

    def ramfunc_bytes(self) -> int:
        return self.sections.get(".nes_ramfunc", (0,) * 6)[5]

    def load(self, uc) -> None:
        for p in self.programs:
            _, offset, vaddr, paddr, filesz, _, _, _ = p
            if not filesz:
                continue
            address = paddr if FLASH_BASE <= paddr < FLASH_BASE + FLASH_SIZE else vaddr
            if not (FLASH_BASE <= address < FLASH_BASE + FLASH_SIZE):
                # RAM .data/.nes_ramfunc bytes live at their LMA until startup copy.
                if FLASH_BASE <= paddr < FLASH_BASE + FLASH_SIZE:
                    address = paddr
                else:
                    continue
            uc.mem_write(address, self.data[offset : offset + filesz])


def require_venv() -> dict[str, str | int]:
    if not PYTHON.exists():
        raise RuntimeError(
            "Unicorn venv missing; create target/emulators/unicorn-venv and install "
            "unicorn==2.1.2 capstone==5.0.3"
        )
    import capstone
    import unicorn
    from unicorn.arm_const import UC_CPU_ARM_CORTEX_M33

    if unicorn.__version__ != "2.1.2" or capstone.__version__ != "5.0.3":
        raise RuntimeError(
            f"pinned tools required: unicorn 2.1.2 + capstone 5.0.3; "
            f"found {unicorn.__version__} + {capstone.__version__}"
        )
    return {
        "unicorn": unicorn.__version__,
        "capstone": capstone.__version__,
        "cpu_model": "UC_CPU_ARM_CORTEX_M33",
        "cpu_model_id": UC_CPU_ARM_CORTEX_M33,
    }


def build_elf() -> Path:
    env = os.environ.copy()
    env["CARGO_TARGET_DIR"] = str(TARGET_DIR)
    env["CARGO_NET_OFFLINE"] = "true"
    env["CARGO_PROFILE_RELEASE_PANIC"] = "abort"
    # Root config adds RP2350 link.x/defmt.x scripts; this standalone ELF has
    # its own memory map from build.rs.
    env["RUSTFLAGS"] = ""
    config = TARGET_DIR / "cargo-config.toml"
    config.parent.mkdir(parents=True, exist_ok=True)
    config.write_text(
        "[target.'cfg(all(target_arch = \"arm\", target_os = \"none\", target_abi = \"eabihf\"))']\n"
        "rustflags = []\n",
        encoding="utf-8",
    )
    subprocess.run(
        [
            "cargo",
            "--config",
            str(config),
            "build",
            "--offline",
            "--release",
            "--manifest-path",
            str(CRATE / "Cargo.toml"),
            "--target",
            "thumbv8m.main-none-eabihf",
        ],
        cwd=ROOT,
        env=env,
        check=True,
    )
    executable = TARGET_DIR / "thumbv8m.main-none-eabihf/release/supren-nes-m33-bench"
    if os.name == "nt" and not executable.exists():
        executable = executable.with_suffix(".exe")
    return executable


def run_target(elf: ElfImage, case_id: int, frames: int, hot: bool):
    from capstone import Cs, CS_ARCH_ARM, CS_MODE_MCLASS, CS_MODE_THUMB
    from unicorn import Uc, UcError, UC_ARCH_ARM, UC_HOOK_BLOCK, UC_HOOK_INSN_INVALID, UC_HOOK_INTR, UC_MODE_MCLASS, UC_MODE_THUMB
    from unicorn.arm_const import UC_ARM_REG_PC, UC_ARM_REG_SP, UC_ARM_REG_XPSR, UC_CPU_ARM_CORTEX_M33

    engine = Uc(UC_ARCH_ARM, UC_MODE_THUMB | UC_MODE_MCLASS)
    engine.ctl_set_cpu_model(UC_CPU_ARM_CORTEX_M33)
    engine.mem_map(FLASH_BASE, FLASH_SIZE)
    engine.mem_map(RAM_BASE, RAM_SIZE)
    elf.load(engine)
    engine.mem_write(CONFIG_ADDR, struct.pack("<4I", CONFIG_MAGIC, case_id, frames, 0))
    engine.mem_write(RESULT_ADDR, b"\0" * 32)
    engine.reg_write(UC_ARM_REG_SP, 0x20080000)
    engine.reg_write(UC_ARM_REG_XPSR, 0x01000000)

    decoder = Cs(CS_ARCH_ARM, CS_MODE_THUMB | CS_MODE_MCLASS)
    # ELF code stays immutable after startup copies .nes_ramfunc into SRAM.
    decoded_blocks = {}
    total = 0
    ram_total = 0
    ram_section = elf.sections.get(".nes_ramfunc", (0,) * 6)
    ram_start, ram_end = ram_section[3], ram_section[3] + ram_section[5]
    blocks = {}
    failure = []

    def on_block(uc, address, size, _):
        nonlocal total, ram_total
        key = (address, size)
        count = decoded_blocks.get(key)
        if count is None:
            code = bytes(uc.mem_read(address, size))
            decoded = list(decoder.disasm(code, address))
            decoded_size = sum(instruction.size for instruction in decoded)
            if decoded_size != size:
                raw = code[:16].hex()
                failure.append(
                    f"Capstone decoded {decoded_size}/{size} bytes at "
                    f"PC={address:#010x} bytes={raw}"
                )
                uc.emu_stop()
                return
            count = len(decoded)
            decoded_blocks[key] = count
        total += count
        if ram_start <= address < ram_end:
            ram_total += count
        if hot:
            blocks[address] = blocks.get(address, 0) + count

    def on_interrupt(uc, number, _):
        if number == 7:  # Cortex-M BKPT exception.
            uc.emu_stop()
        else:
            pc = uc.reg_read(UC_ARM_REG_PC) & ~1
            raw = bytes(uc.mem_read(pc, 4)).hex()
            failure.append(f"unexpected interrupt {number} at PC={pc:#010x} bytes={raw}")
            uc.emu_stop()

    def on_invalid(uc, _):
        pc = uc.reg_read(UC_ARM_REG_PC) & ~1
        raw = bytes(uc.mem_read(pc, 4)).hex()
        decoded = list(decoder.disasm(bytes.fromhex(raw), pc))
        opcode = decoded[0].mnemonic + " " + decoded[0].op_str if decoded else "unknown"
        failure.append(f"M33 rejected PC={pc:#010x} opcode={opcode} bytes={raw}")
        return False

    engine.hook_add(UC_HOOK_BLOCK, on_block)
    engine.hook_add(UC_HOOK_INTR, on_interrupt)
    engine.hook_add(UC_HOOK_INSN_INVALID, on_invalid)
    engine.reg_write(UC_ARM_REG_PC, elf.entry | 1)
    try:
        engine.emu_start(elf.entry | 1, 0, timeout=60_000_000)
    except UcError as error:
        pc = engine.reg_read(UC_ARM_REG_PC) & ~1
        raw = bytes(engine.mem_read(pc, 4)).hex()
        decoded = list(decoder.disasm(bytes.fromhex(raw), pc))
        opcode = decoded[0].mnemonic + " " + decoded[0].op_str if decoded else "unknown"
        detail = failure[0] if failure else f"M33 execution error: {error}"
        raise RuntimeError(
            f"{detail}; PC={pc:#010x} opcode={opcode} bytes={raw}"
        ) from None
    if failure:
        raise RuntimeError(failure[0])
    raw_result = bytes(engine.mem_read(RESULT_ADDR, 32))
    values = struct.unpack("<8I", raw_result)
    result = {
        "magic": values[0],
        "case": values[1],
        "frames": values[2],
        "frame_digest": values[3],
        "state_digest": values[4],
        "audio_hash": values[5],
        "audio_samples": values[6],
        "ram_instructions": ram_total,
    }
    if result["magic"] != RESULT_MAGIC:
        pc = engine.reg_read(UC_ARM_REG_PC) & ~1
        raw = bytes(engine.mem_read(pc, 4)).hex()
        raise RuntimeError(
            f"target timed out before completion at PC={pc:#010x} bytes={raw} "
            f"instructions={total}"
        )
    if result["case"] != case_id or result["frames"] != frames:
        raise RuntimeError(f"target result identity/count mismatch: {result}")
    return total, blocks, result


def host_result(binary: str, case: str, frames: int):
    run = subprocess.run([binary, "--bench", case, str(frames)], capture_output=True, check=True)
    match = HOST_DIGEST.fullmatch(run.stdout)
    if match is None or run.stderr:
        raise RuntimeError(f"host runner output invalid: {run.stdout!r} {run.stderr!r}")
    return int(match.group(1), 16), int(match.group(2), 16)


def resolve_hot(elf_path: Path, blocks: dict[int, int], limit: int = 20) -> None:
    addresses = sorted(blocks, key=blocks.get, reverse=True)[:limit]
    if not addresses:
        return
    print("hot blocks (instructions, address, function/location):")
    for address in addresses:
        if shutil.which("llvm-addr2line"):
            args = ["llvm-addr2line", "-f", "-C", "-i", "-e", str(elf_path), f"{address:#x}"]
        else:
            args = ["llvm-symbolizer", "--functions", "--demangle", "--inlines", "--obj", str(elf_path), f"{address:#x}"]
        location = subprocess.check_output(args, text=True, stderr=subprocess.STDOUT).splitlines()
        print(f"  {blocks[address]:9d} {address:#010x} {' | '.join(location)}")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--case", choices=("all", *CASE_IDS), default="all")
    parser.add_argument("--frames", type=int, default=6)
    parser.add_argument("--warmup", type=int, default=3)
    parser.add_argument("--elf", type=Path, help="measure a preserved target ELF instead of rebuilding")
    candidate = ROOT / "target/release/nes_reference"
    if os.name == "nt":
        candidate = candidate.with_suffix(".exe")
    parser.add_argument("--candidate", default=str(candidate))
    parser.add_argument("--hot", action="store_true")
    parser.add_argument("--preflight", action="store_true", help="one-frame smoke before .nes_ramfunc placement is complete")
    args = parser.parse_args()
    if args.frames <= 0 or args.warmup <= 0:
        parser.error("--frames and --warmup must be positive")
    if args.preflight:
        args.frames = 1
        args.warmup = 1

    versions = require_venv()
    elf_path = args.elf.resolve() if args.elf is not None else build_elf()
    elf = ElfImage(elf_path)
    ramfunc_size = elf.ramfunc_bytes()
    if not args.preflight and ramfunc_size == 0:
        raise RuntimeError(".nes_ramfunc is empty; wait for D1 RAM placement before D3 acceptance")
    if not args.preflight and ramfunc_size:
        section = elf.sections[".nes_ramfunc"]
        if not RAMFUNC_START <= section[3] < RAMFUNC_LIMIT or section[3] + section[5] > RAMFUNC_LIMIT:
            raise RuntimeError(f".nes_ramfunc outside reserved executable SRAM range: {section[3]:#x}+{section[5]}")

    hot_symbols = {}
    functions = elf.functions
    for address, _, name in functions:
        if not RAMFUNC_START <= address < RAMFUNC_LIMIT:
            continue
        for expected in ("nes_opcode", "nes_apu_frame"):
            if name == expected or name.endswith("::" + expected) or f"{len(expected)}{expected}" in name:
                hot_symbols[expected] = address
    if not args.preflight:
        section = elf.sections[".nes_ramfunc"]
        if len(hot_symbols) != 2 or not all(section[3] <= address < section[3] + section[5] for address in hot_symbols.values()):
            raise RuntimeError(f"CPU/APU hot symbols not both in SRAM: {hot_symbols}")

    cases = CASE_IDS if args.case == "all" else {args.case: CASE_IDS[args.case]}
    report = {
        "schema": 1,
        "elf": str(elf_path),
        "elf_sha256": hashlib.sha256(elf.data).hexdigest(),
        "candidate_sha256": hashlib.sha256(Path(args.candidate).read_bytes()).hexdigest(),
        "rustc": subprocess.check_output(["rustc", "-Vv"], text=True).strip(),
        "tool_versions": versions,
        "options": {
            "case": args.case,
            "frames": args.frames,
            "warmup": args.warmup,
            "candidate": str(Path(args.candidate).resolve()),
            "hot": args.hot,
            "preflight": args.preflight,
            "prebuilt_elf": args.elf is not None,
        },
        "ramfunc": {
            "bytes": ramfunc_size,
            "vma": elf.sections.get(".nes_ramfunc", (0,) * 6)[3],
        },
        "hot_symbols": hot_symbols,
        "results": {},
    }
    for name, case_id in cases.items():
        warm_digest, warm_state = host_result(args.candidate, name, args.warmup)
        total_frames = args.warmup + args.frames
        expected_digest, expected_state = host_result(args.candidate, name, total_frames)

        warm_runs = [run_target(elf, case_id, args.warmup, args.hot) for _ in range(2)]
        full_runs = [run_target(elf, case_id, total_frames, args.hot) for _ in range(2)]
        for first, second in zip(warm_runs, warm_runs[1:]):
            if first[0] != second[0] or first[2] != second[2]:
                raise RuntimeError(f"{name}: warmup count/result changed between repeat runs")
        for first, second in zip(full_runs, full_runs[1:]):
            if first[0] != second[0] or first[2] != second[2]:
                raise RuntimeError(f"{name}: full count/result changed between repeat runs")
        warm_count, _, warm_result = warm_runs[0]
        full_count, full_blocks, full_result = full_runs[0]
        if (warm_result["frame_digest"], warm_result["state_digest"]) != (warm_digest, warm_state):
            raise RuntimeError(f"{name}: M33 warmup digest differs from host")
        if (full_result["frame_digest"], full_result["state_digest"]) != (expected_digest, expected_state):
            raise RuntimeError(f"{name}: M33 digest differs from host")
        instructions = full_count - warm_count
        per_frame = instructions / args.frames
        milliseconds = per_frame * 1.4 / 275_000
        report["results"][name] = {
            "host_warmup": {"frame_digest": f"{warm_digest:08x}", "state_digest": f"{warm_state:08x}"},
            "host_full": {"frame_digest": f"{expected_digest:08x}", "state_digest": f"{expected_state:08x}"},
            "warmup_repeats": [
                {"instructions": count, "result": result}
                for count, _, result in warm_runs
            ],
            "full_repeats": [
                {"instructions": count, "result": result}
                for count, _, result in full_runs
            ],
            "instruction_delta": instructions,
            "instructions_per_frame": per_frame,
            "estimated_ms_per_frame": milliseconds,
            "ram_instructions_per_frame": (full_result["ram_instructions"] - warm_result["ram_instructions"]) / args.frames,
        }
        print(
            f"{name}: {per_frame:.0f} instructions/frame, {milliseconds:.3f} ms/frame "
            f"at 1.4 CPI / 275 MHz; digest={expected_digest:08x} state={expected_state:08x} "
            f"ramfunc={ramfunc_size} bytes",
            flush=True,
        )
        if args.hot:
            warm_blocks = warm_runs[0][1]
            delta_blocks = {
                address: count - warm_blocks.get(address, 0)
                for address, count in full_blocks.items()
                if count - warm_blocks.get(address, 0) > 0
            }
            report["results"][name]["hot_blocks"] = {f"{address:#x}": count for address, count in delta_blocks.items()}
            # Resolve inlining too: otherwise renderer code inlined into the
            # harness's `_start` is incorrectly attributed to harness overhead.
            locations = subprocess.run(
                ["llvm-symbolizer", "--output-style=JSON", "--inlines", "--demangle",
                 "--obj", str(elf_path)],
                input="".join(f"{address:#x}\n" for address in delta_blocks),
                capture_output=True, text=True, check=True,
            )
            inline_functions = {}
            for line in locations.stdout.splitlines():
                location = json.loads(line)
                names = [symbol["FunctionName"] for symbol in location["Symbol"]]
                inline_functions[int(location["Address"], 16)] = next(
                    (function for function in names if "supren_nes::" in function),
                    names[0] if names else "unknown",
                )
            groups = {}
            function_counts = {}
            for address, count in delta_blocks.items():
                function = inline_functions.get(address) or next(
                    (n for start, end, n in functions if start <= address < end), "unknown"
                )
                group = "other"
                for module, label in (("nes_cpu", "CPU"), ("nes_apu", "APU"),
                                      ("nes_ppu", "PPU/render"), ("nes_mapper", "mapper"),
                                      ("bench", "host"), ("instance", "host"),
                                      ("nes", "PPU/render")):
                    if f"supren_nes::{module}::" in function:
                        group = label
                        break
                groups[group] = groups.get(group, 0) + count
                function_counts[function] = function_counts.get(function, 0) + count
            report["results"][name]["subsystem_instructions_per_frame"] = {
                group: count / args.frames for group, count in sorted(groups.items())
            }
            report["results"][name]["function_instructions_per_frame"] = {
                function: count / args.frames
                for function, count in sorted(function_counts.items(), key=lambda item: -item[1])
            }
            print("subsystems (instructions/frame): " + ", ".join(
                f"{group}={count / args.frames:.0f}" for group, count in sorted(groups.items())
            ))
            resolve_hot(elf_path, delta_blocks)
        if args.preflight:
            print("PREFLIGHT ONLY: `.nes_ramfunc` placement/gate remains pending")
    TARGET_DIR.mkdir(parents=True, exist_ok=True)
    report_name = "m33-bench-preflight.json" if args.preflight else "m33-bench-results.json"
    report_path = TARGET_DIR.parent / "nes-m33" / report_name
    report_path.parent.mkdir(parents=True, exist_ok=True)
    report_path.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(f"report: {report_path}")
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (OSError, subprocess.CalledProcessError, RuntimeError) as error:
        sys.exit(str(error))
