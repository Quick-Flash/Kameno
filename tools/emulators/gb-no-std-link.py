#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Link supren-gb as a no_std RP2350 dependency with a non-slice ROM host."""
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
TARGET = "thumbv8m.main-none-eabihf"
TARGET_DIR = ROOT / "target/emulators/gb-no-std-link"

MANIFEST = """\
[package]
name = "supren-gb-no-std-link"
version = "0.1.0"
edition = "2024"

[workspace]

[dependencies]
supren-gb = {{ path = "{crate}" }}

[profile.dev]
panic = "abort"
"""

SOURCE = """\
#![no_std]
#![no_main]

use supren_gb::core::{Gb, Host};

/// Stands in for a flash- or SD-backed cartridge: bytes come from a function
/// of the address, not from a slice.
struct Computed;

impl Host for Computed {
    fn rom_read(&mut self, addr: u32) -> u8 {
        (addr ^ (addr >> 8)) as u8
    }
    fn rom_len(&self) -> u32 {
        0x8000
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! { loop {} }

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    let mut gb = Gb::new(Computed);
    let _ = core::hint::black_box(gb.init());
    gb.run_frame();
    core::hint::black_box(&gb);
    loop {}
}
"""


def main():
    env = os.environ.copy()
    env["CARGO_TARGET_DIR"] = str(TARGET_DIR)
    env["CARGO_NET_OFFLINE"] = "true"

    with tempfile.TemporaryDirectory(prefix="gb-no-std-link-") as temporary:
        root = Path(temporary)
        (root / "src").mkdir()
        (root / "Cargo.toml").write_text(
            MANIFEST.format(crate=(ROOT / "supren/crates/supren-gb").as_posix())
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
    print("PASS: no_std RP2350 link probe, debug and release")


if __name__ == "__main__":
    main()
