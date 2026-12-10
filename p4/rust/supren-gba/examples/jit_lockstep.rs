/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Runs the interpreter and the block translator side by side in small
//! cycle slices and reports the first slice where their states differ.
//!
//! `jit_lockstep ROM FRAMES [SLICE] [--bench-input]`

use std::{env, fs};
use supren_gba::{Boot, GameBoyAdvance, RunResult, jit, rom_words};

type Error = Box<dyn std::error::Error>;

static DUMP_DIR: std::sync::OnceLock<String> = std::sync::OnceLock::new();

fn bench_buttons(frame: u32) -> u16 {
    if (240..650).contains(&frame) && frame % 90 < 4 {
        1 << 3
    } else if (650..1250).contains(&frame) && frame % 90 < 4 {
        1
    } else if frame >= 1500 && frame % 120 < 24 {
        if frame % 240 < 120 { 1 << 4 } else { 1 << 5 }
    } else {
        0
    }
}

fn state(machine: &GameBoyAdvance<Vec<u32>>) -> (u64, u32, u32, [u32; 15]) {
    let status = machine.cpu_status();
    (machine.cycles(), status.pc, status.cpsr, machine.registers())
}

fn main() -> Result<(), Error> {
    let args: Vec<String> = env::args().skip(1).collect();
    let bench = args.iter().any(|arg| arg == "--bench-input");
    let positional: Vec<&String> = args.iter().filter(|arg| !arg.starts_with("--")).collect();
    let rom = fs::read(positional.first().ok_or("usage: jit_lockstep ROM FRAMES [SLICE]")?)?;
    let frames: u32 = positional.get(1).map_or(Ok(60), |f| f.parse())?;
    let slice: u32 = positional.get(2).map_or(Ok(16), |s| s.parse())?;
    let mut a = GameBoyAdvance::new(rom_words(&rom), Boot::Cartridge).map_err(|e| format!("{e:?}"))?;
    let mut b = GameBoyAdvance::new(rom_words(&rom), Boot::Cartridge).map_err(|e| format!("{e:?}"))?;
    a.set_rendering(false);
    b.set_rendering(false);
    // JIT_RUN=bytes: keep blocks within runs, like the device's chunks.
    let run = env::var("JIT_RUN").ok().and_then(|r| r.parse().ok()).unwrap_or(8 << 20);
    let arena = env::var("JIT_ARENA").ok().and_then(|r| r.parse().ok()).unwrap_or(8 << 20);
    b.enable_jit(Box::new(jit::code::HeapCode::with_runs(arena, jit::emu::CODE_BASE, run)));
    if let Ok(dir) = env::var("JIT_DUMP") {
        DUMP_DIR.set(dir).ok();
        b.set_jit_dump(|key, base, words| {
            let path = format!("{}/{key:08x}-{base:08x}.bin", DUMP_DIR.get().unwrap());
            println!("    translated {key:08x} at {base:08x}, {} words", words.len());
            fs::write(path, words.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<_>>()).ok();
        });
    }
    if env::var("JIT_TRACE").is_ok() {
        b.set_jit_trace(|entry, info, r15, cycles| println!("    run {entry:08x} -> exit {:#x} at {r15:08x}, {cycles} cycles left", info));
    }
    if let Some(blocks) = env::var("JIT_BUDGET").ok().and_then(|n| n.parse().ok()) {
        b.set_jit_frame_budget(blocks);
    }
    if !args.iter().any(|arg| arg == "--liveness") {
        b.set_jit_flag_liveness(false);
    }
    let mut history = std::collections::VecDeque::new();
    let mut slices = 0u64;
    for frame in 0..frames {
        let keys = if bench { bench_buttons(frame) } else { 0 };
        a.set_keys(keys);
        b.set_keys(keys);
        loop {
            let ra = a.run(slice);
            let rb = b.run(slice);
            slices += 1;
            let (sa, sb) = (state(&a), state(&b));
            if sa != sb || ra != rb {
                println!("divergence in frame {frame}, slice {slices}");
                for (i, s) in history.iter().enumerate() {
                    println!("  before[{}]: {:x?}", history.len() - i, s);
                }
                println!("  interp: {ra:?} {:x?}", sa);
                println!("  jit:    {rb:?} {:x?}", sb);
                for r in 0..15 {
                    if sa.3[r] != sb.3[r] {
                        println!("  r{r}: interp {:#x} jit {:#x}", sa.3[r], sb.3[r]);
                    }
                }
                return Ok(());
            }
            history.push_back(sa);
            if history.len() > 6 {
                history.pop_front();
            }
            if ra == RunResult::FrameReady {
                break;
            }
        }
    }
    println!("no divergence in {frames} frames ({slices} slices); jit {:?}, code writes {:?}", b.jit_stats(), b.jit_code_writes());
    Ok(())
}
