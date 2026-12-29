/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Builds the C core with clang: for the frame against `libc/`, and for a PC
//! against the system's headers.

use std::env;
use std::path::PathBuf;
use std::process::Command;

const C: &[&str] = &[
    "libpcsxcore/cdrom.c",
    "libpcsxcore/cdrom-async.c",
    "libpcsxcore/cheat.c",
    "libpcsxcore/database.c",
    "libpcsxcore/misc.c",
    "libpcsxcore/plugins.c",
    "libpcsxcore/ppf.c",
    "libpcsxcore/psxbios.c",
    "libpcsxcore/psxcommon.c",
    "libpcsxcore/psxinterpreter.c",
    "libpcsxcore/new_dynarec/emu_if.c",
    "plugins/dfsound/dma.c",
    "plugins/dfsound/freeze.c",
    "plugins/dfsound/registers.c",
    "plugins/dfsound/spu.c",
    "plugins/dfsound/out.c",
    "plugins/dfsound/nullsnd.c",
    "plugins/gpulib/gpu.c",
    "plugins/gpulib/prim.c",
    "plugins/gpulib/vout_pl.c",
    "plugins/gpu_unai/gpulib_if.cpp",
    "frontend/plugin.c",
];

/// On the frame the RV32 recompiler takes the ARM recompiler's place; a PC
/// runs the interpreter.
const RECOMPILER: &[&str] = &[
    "rv32rec/rv32rec.c",
    "rv32rec/rv32rec_gen.c",
    "rv32rec/rv32rec_decode.c",
    "rv32rec/rv32rec_rvc.c",
    "rv32rec/rv32rec_gte.c",
    "jit_stack.S",
];
/// The frame's drawing, colour conversion and video-memory copy, on the
/// vector instructions (from midworld/pcsx-esp32). A PC draws with the plain C
/// code and unpadded video memory, so the two pictures check each other.
const FAST: &[&str] = &[
    "unai/unai_sprite.c",
    "unai/unai_fill.c",
    "unai/unai_poly.c",
    "cspace/cspace_rgb565.c",
    "unai/unai_poly_esp_pie.S",
    "unai/unai_poly_esp_pie_b0.S",
    "unai/unai_poly_lit8_pie.S",
    "unai/unai_poly_rows.S",
    "unai/unai_poly_rows_il.S",
    "unai/unai_poly_gt.S",
    "unai/unai_poly_gt_il.S",
    "cspace/cspace_rgb565_esp_pie.S",
    "vram/vram_copy48_esp_pie.S",
    "pie/pie_cfg.S",
    "pie/mdec_rgb24_esp_pie.S",
];
/// The GPU worker, for the second core.
const WORKER: &str = "plugins/gpulib/gpu_async.c";
const INTERPRETER_ONLY: &str = "libpcsxcore/new_dynarec/emu_if.c";

const DEFINES: &[&str] = &[
    "HAVE_LIBRETRO",
    "SIO_MCD_SAVE_HOOK=kameno_mcd_written",
    "NO_FRONTEND",
    "NO_DYLIB",
    "HAVE_NO_LANGEXTRA",
    "GPU_UNAI",
    "GPU_UNAI_NO_OLD",
    "USE_GPULIB=1",
    "REARMED",
    "BUILTIN_GPU=unai",
    "USE_MINIZ",
    "P_HAVE_MMAP=0",
    "P_HAVE_POSIX_MEMALIGN=0",
    "DISABLE_MEM_LUTS=0",
];
const FRAME_DEFINES: &[&str] = &[
    "RV32REC",
    "RV32REC_CODE_KB=4096",
    "GTE_CTC2_HOOK=rv32rec_gte_ctc2",
    "PCSX_CPU0_STACK_REGS",
    "CONFIG_PCSX_RV32REC=1",
    "CONFIG_PCSX_IRAM_MORE_HOT=1",
    "GPULIB_USE_MMAP=1",
    "PCSX_VRAM_STRIDE=1056",
    "PCSX_UNAI_PIE",
    "PCSX_UNAI_ROWS_ASM",
    "PCSX_UNAI_FAST_SPRITES",
    "PCSX_UNAI_FAST_POLYS",
    "PCSX_UNAI_FAST_FILL",
    "PCSX_CSPACE_ESP_PIE",
    "PCSX_VRAM_COPY48",
    "USE_ASYNC_GPU",
    "KAMENO_FLAT",
    "PCSX_MDEC_RGB24",
    "PCSX_MDEC_SPLIT",
];

/// Espressif's GCC: clang does not know the vector instructions.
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
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    let frame = env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("none");
    for path in [
        "core",
        "inc",
        "libc",
        "glue.c",
        "rv32rec",
        "jit_stack.S",
        "unai",
        "cspace",
        "vram",
        "pie",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    let mut objects = Vec::new();
    let core = C
        .iter()
        .chain(frame.then_some(&WORKER))
        .filter(|&&s| !(frame && s == INTERPRETER_ONLY))
        .map(|s| format!("core/{s}"));
    let extra: Vec<&str> = if frame {
        [RECOMPILER, FAST].concat()
    } else {
        Vec::new()
    };
    for source in core
        .chain(extra.iter().map(|s| s.to_string()))
        .chain(["glue.c".into()])
    {
        let cpp = source.ends_with(".cpp");
        let object = out.join(source.replace(['/', '.'], "_") + ".o");
        if source.ends_with(".S") && source != "jit_stack.S" {
            let mut gcc = Command::new(esp_gcc());
            // 2.2: the vector instructions of chip v3, as `hardware/pie` writes them.
            gcc.args([
                "-march=rv32imafc_zicsr_zifencei_zaamo_zalrsc_zba_zbb_zbs_zcb_xesploop_xespv2p2",
                "-mabi=ilp32f",
            ]);
            gcc.args(FRAME_DEFINES.iter().map(|d| format!("-D{d}")));
            gcc.args(["-Ipie", "-Iunai", "-Ivram", "-Icspace"]);
            run(gcc.arg("-c").arg(&source).arg("-o").arg(&object));
            objects.push(object);
            continue;
        }
        let mut clang = Command::new(if cpp { "clang++" } else { "clang" });
        if cpp {
            clang.args(["-fno-exceptions", "-fno-rtti"]);
        }
        if frame {
            clang.args([
                "--target=riscv32-unknown-elf",
                "-march=rv32imafc_zicsr_zifencei_zba_zbb_zbs_zcb",
                "-mtune=rocket",
                "-mabi=ilp32f",
                "-ffreestanding",
                "-nostdlibinc",
                "-isystem",
                "libc",
                "-ffunction-sections",
                "-fdata-sections",
            ]);
        }
        clang.args([
            "-O2",
            "-w",
            "-fno-strict-aliasing",
            "-Iinc",
            "-Icore",
            "-Icore/include",
        ]);
        clang.args(DEFINES.iter().map(|d| format!("-D{d}")));
        if frame {
            clang.args(FRAME_DEFINES.iter().map(|d| format!("-D{d}")));
            if cfg!(feature = "profile") {
                clang.arg("-DKAMENO_PS1_PROFILE");
            }
            clang.args(["-Ipie", "-Iunai", "-Ivram", "-Icspace"]);
        } else {
            clang.arg("-DDRC_DISABLE");
        }
        run(clang.arg("-c").arg(&source).arg("-o").arg(&object));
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
