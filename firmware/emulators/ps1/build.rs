/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Assembles the ESP32-P4 assembly kernels (`jit_stack.S` and PIE SIMD
//! routines in `unai/`, `cspace/`, `vram/`, `pie/`). Host builds are 100%
//! pure Rust and skip this step.

use std::env;
use std::path::PathBuf;
use std::process::Command;

const PIE_ASM: &[&str] = &[
    "unai/unai_poly_esp_pie.S",
    "unai/unai_poly_esp_pie_b0.S",
    "unai/unai_poly_esp_pie_a2.S",
    "unai/unai_poly_lit8_pie.S",
    "unai/unai_poly_8bpp.S",
    "unai/unai_fill_pie.S",
    "unai/unai_poly_rows.S",
    "unai/unai_poly_rows_il.S",
    "unai/unai_poly_rows_ap.S",
    "unai/unai_poly_rows_ap_il.S",
    "unai/unai_poly_gt.S",
    "unai/unai_poly_gt_il.S",
    "cspace/cspace_rgb565_esp_pie.S",
    "vram/vram_copy48_esp_pie.S",
    "pie/pie_cfg.S",
    "pie/mdec_rgb24_esp_pie.S",
];

const FRAME_DEFINES: &[&str] = &[
    "RV32REC",
    "CONFIG_PCSX_RV32REC=1",
    "CONFIG_PCSX_IRAM_MORE_HOT=1",
    "PCSX_CPU0_STACK_REGS",
    "PCSX_VRAM_STRIDE=1056",
    "PCSX_UNAI_PIE",
    "PCSX_UNAI_ROWS_ASM",
    "PCSX_GPU_APPROX",
    "PCSX_CSPACE_ESP_PIE",
    "PCSX_VRAM_COPY48",
    "PCSX_MDEC_RGB24",
];

/// Espressif's GCC: clang does not know the ESP32-P4 PIE vector instructions.
fn esp_gcc() -> PathBuf {
    println!("cargo:rerun-if-env-changed=KAMENO_RISCV_ESP_GCC");
    env::var_os("KAMENO_RISCV_ESP_GCC")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let home = PathBuf::from(env::var_os("HOME").expect("HOME"));
            home.join(".espressif/tools/riscv32-esp-elf/bin/riscv32-esp-elf-gcc")
        })
}

fn run(command: &mut Command) {
    let status = command
        .status()
        .unwrap_or_else(|e| panic!("cannot run {command:?}: {e}"));
    assert!(status.success(), "failed: {command:?}");
}

fn main() {
    let frame = env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("none");
    if !frame {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    for path in ["jit_stack.S", "unai", "cspace", "vram", "pie"] {
        println!("cargo:rerun-if-changed={path}");
    }

    let mut objects = Vec::new();

    // Assemble `jit_stack.S` with clang.
    let jit_obj = out.join("jit_stack_S.o");
    let mut clang = Command::new("clang");
    clang.args([
        "--target=riscv32-unknown-elf",
        "-march=rv32imafc_zicsr_zifencei_zba_zbb_zbs_zcb",
        "-mtune=rocket",
        "-mabi=ilp32f",
        "-ffreestanding",
        "-ffunction-sections",
        "-fdata-sections",
    ]);
    clang.args(FRAME_DEFINES.iter().map(|d| format!("-D{d}")));
    run(clang.arg("-c").arg("jit_stack.S").arg("-o").arg(&jit_obj));
    objects.push(jit_obj);

    // Assemble ESP32-P4 PIE vector kernels with Espressif GCC.
    for &source in PIE_ASM {
        let object = out.join(source.replace(['/', '.'], "_") + ".o");
        let mut gcc = Command::new(esp_gcc());
        // 2.2: the vector instructions of chip v3, as `hardware/pie` writes them.
        gcc.args([
            "-march=rv32imafc_zicsr_zifencei_zaamo_zalrsc_zba_zbb_zbs_zcb_xesploop_xespv2p2",
            "-mabi=ilp32f",
        ]);
        gcc.args(FRAME_DEFINES.iter().map(|d| format!("-D{d}")));
        gcc.args(["-Ipie", "-Iunai", "-Ivram", "-Icspace"]);
        run(gcc.arg("-c").arg(source).arg("-o").arg(&object));
        objects.push(object);
    }

    let library = out.join("libps1core.a");
    let _ = std::fs::remove_file(&library);
    run(Command::new("llvm-ar")
        .arg("crs")
        .arg(&library)
        .args(&objects));
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=ps1core");
}
