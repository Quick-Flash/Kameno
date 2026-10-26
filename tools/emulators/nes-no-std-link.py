#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Link supren-nes as a no_std RP2350 dependency with a non-slice ROM host."""
import os
import json
import re
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
TARGET = "thumbv8m.main-none-eabihf"
TARGET_DIR = ROOT / "target/emulators/nes-no-std-link"

MANIFEST = """\
[package]
name = "supren-nes-no-std-link"
version = "0.1.0"
edition = "2024"

[workspace]

[dependencies]
supren-nes = {{ path = "{crate}", default-features = false, features = ["mapper0", "mapper1", "mapper2", "mapper3", "mapper4", "mapper7", "mapper9"] }}

[profile.dev]
panic = "abort"
"""

SOURCE = """\
#![no_std]
#![no_main]
use core::{mem::MaybeUninit, ptr};
use supren_nes::{Nes, Host};
struct Computed;
static mut PRG: [u8;8192] = [0;8192];
static mut CHR: [u8;8192] = [0;8192];
static mut VM: MaybeUninit<Nes<Computed>> = MaybeUninit::uninit();
impl Host for Computed {
    fn rom_len(&self) -> u32 { 16+16384+8192 }
    fn rom_read(&mut self, offset: u32) -> u8 {
        const HEADER: [u8;16] = [b'N',b'E',b'S',0x1a,1,1,0,0,0,0,0,0,0,0,0,0];
        if offset < 16 { return HEADER[(offset & 15) as usize]; }
        match offset-16 {
            0 => 0x4c, 1 => 0, 2 => 0x80,
            0x3ffa | 0x3ffc | 0x3ffe => 0,
            0x3ffb | 0x3ffd | 0x3fff => 0x80,
            n => (n ^ (n >> 8)) as u8,
        }
    }
    fn prg_ram_len(&self) -> u32 { 8192 }
    fn prg_ram_read(&mut self, offset: u16) -> u8 { unsafe { *ptr::addr_of!(PRG).cast::<u8>().add((offset & 8191) as usize) } }
    fn prg_ram_write(&mut self, offset: u16, value: u8) { unsafe { *ptr::addr_of_mut!(PRG).cast::<u8>().add((offset & 8191) as usize) = value; } }
    fn chr_ram_len(&self) -> u32 { 8192 }
    fn chr_ram_read(&mut self, offset: u32) -> u8 { unsafe { *ptr::addr_of!(CHR).cast::<u8>().add((offset & 8191) as usize) } }
    fn chr_ram_write(&mut self, offset: u32, value: u8) { unsafe { *ptr::addr_of_mut!(CHR).cast::<u8>().add((offset & 8191) as usize) = value; } }
    fn draw_line(&mut self, y: u16, indices: &[u8;256], mask: u8) { core::hint::black_box((y, indices, mask)); }
    fn audio(&mut self, samples: &[u8]) { core::hint::black_box(samples); }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! { loop {} }
#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    let result = unsafe { Nes::init_in_place(ptr::addr_of_mut!(VM).cast::<Nes<Computed>>(), Computed) };
    if let Ok(mut vm) = result {
        vm.as_mut().run_frame();
        core::hint::black_box(vm.context());
    }
    loop {}
}
"""


def main():
    env = os.environ.copy()
    env["CARGO_TARGET_DIR"] = str(TARGET_DIR)
    env["CARGO_NET_OFFLINE"] = "true"

    reports = []
    with tempfile.TemporaryDirectory(prefix="nes-no-std-link-") as temporary:
        root = Path(temporary)
        (root / "src").mkdir()
        (root / "Cargo.toml").write_text(
            MANIFEST.format(crate=(ROOT / "supren/crates/supren-nes").as_posix())
        )
        (root / "src/main.rs").write_text(SOURCE)
        manifest = root / "Cargo.toml"
        for profile in ([], ["--release"]):
            subprocess.run(
                [
                    "cargo",
                    "build",
                    "--offline",
                    "--manifest-path",
                    str(manifest),
                    "--target",
                    TARGET,
                    *profile,
                ],
                cwd=root,
                env=env,
                check=True,
            )
            profile_name = "release" if profile else "debug"
            elf = TARGET_DIR / TARGET / profile_name / "supren-nes-no-std-link"
            sections = subprocess.check_output(["llvm-size", "-A", str(elf)], text=True)
            symbols = subprocess.check_output(["llvm-nm", "--demangle", "--print-size", str(elf)], text=True)
            forbidden = [line for line in symbols.splitlines() if re.search(
                r"\b(?:std::|alloc::)|__rust_(?:alloc|dealloc|realloc)\b|\b(?:malloc|calloc|realloc|free|nes_malloc|nes_free|__aeabi_[fd]\w*)$", line)]
            if forbidden:
                raise SystemExit("Forbidden runtime symbols:\n" + "\n".join(forbidden))
            sizes = {}
            hot_bytes = 0
            for line in sections.splitlines():
                fields = line.split()
                if len(fields) == 3 and fields[0] in (".text", ".rodata", ".data", ".bss"):
                    sizes[fields[0]] = int(fields[1])
                if len(fields) == 3 and fields[0].startswith(".nes_ramfunc"):
                    hot_bytes += int(fields[1])
            sizes["hot_code_bytes"] = hot_bytes
            sizes["total_code_bytes"] = sizes.get(".text", 0) + hot_bytes
            instance_sizes = [int(fields[1], 16) for line in symbols.splitlines()
                              if len(fields := line.split()) == 4 and fields[3].endswith("::VM")]
            if len(instance_sizes) != 1 or instance_sizes[0] >= 30 * 1024:
                raise SystemExit("Owned instance symbol missing or exceeds 30 KiB gate")
            (TARGET_DIR / (profile_name + "-symbols.txt")).write_text(symbols)
            reports.append({"profile": profile_name, "elf": str(elf), "sections": sizes,
                            "instance_bytes": instance_sizes[0], "forbidden_symbols": forbidden})
            print(profile_name + ": " + json.dumps(sizes), flush=True)
    (TARGET_DIR / "report.json").write_text(json.dumps(reports, indent=2) + "\n")
    print("PASS: no_std RP2350 link probe, debug and release; no allocator/std/soft-float symbols")


if __name__ == "__main__":
    main()
