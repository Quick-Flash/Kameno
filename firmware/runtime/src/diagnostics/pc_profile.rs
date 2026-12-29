/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with
 * this file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Development PC sampler (feature `pc-profile`). Once any emulator has run
//! `WARMUP_FRAMES` frames, samples both cores for `SAMPLE_SECS`, then logs
//! the top blocks per core on lines starting `PROF`. Symbolize with
//! `tools/profiling/prof_symbolize.py`.

use alloc::vec;
use alloc::vec::Vec;
use core::sync::atomic::Ordering::Relaxed;
use embassy_time::{Duration, Timer};
use log::info;

const HZ: u32 = 2000;
/// Frames to wait before sampling; `KAMENO_PROFILE_WARMUP` at build time
/// sets it (to reach gameplay with scripted input, say).
const WARMUP_FRAMES: u32 = match option_env!("KAMENO_PROFILE_WARMUP") {
    Some(frames) => parse_u32(frames),
    None => 300,
};

const fn parse_u32(text: &str) -> u32 {
    let bytes = text.as_bytes();
    let mut value = 0u32;
    let mut i = 0;
    while i < bytes.len() {
        value = value * 10 + (bytes[i] - b'0') as u32;
        i += 1;
    }
    value
}
const SAMPLE_SECS: u64 = 10;
const SLOTS: usize = 8192;
const TOP: usize = 40;

fn frames() -> u32 {
    #[cfg(feature = "ps1")]
    if crate::games::ps1::FRAMES.load(Relaxed) > 0 {
        return crate::games::ps1::FRAMES.load(Relaxed);
    }
    crate::games::gameboy::FRAMES
        .load(Relaxed)
        .max(crate::games::nes::FRAMES.load(Relaxed))
        .max(crate::games::gba::FRAMES.load(Relaxed))
        .max(crate::games::pico8::FRAMES.load(Relaxed))
        .max(crate::games::snes::FRAMES.load(Relaxed))
}

/// Count `pc`'s 32-byte block in an open-addressed table of (block | 1, count).
fn add(table: &mut [(u32, u32)], pc: u32) {
    let block = (pc & !31) | 1;
    let mut slot = (block >> 5) as usize % SLOTS;
    for _ in 0..SLOTS {
        let Some(entry) = table.get_mut(slot) else { break };
        if entry.0 == block || entry.0 == 0 {
            *entry = (block, entry.1.saturating_add(1));
            break;
        }
        slot = (slot + 1) % SLOTS;
    }
}

#[embassy_executor::task]
pub async fn run() {
    // Allocated before a game starts and takes most of the heap. On the
    // heap: the task future lives in internal RAM, which is short.
    let mut counts = [vec![(0u32, 0u32); SLOTS], vec![(0u32, 0u32); SLOTS]];
    let mut buffer = vec![0u32; 1024];
    info!("PROF: tables ready, waiting for {WARMUP_FRAMES} frames");
    while frames() < WARMUP_FRAMES {
        Timer::after(Duration::from_millis(100)).await;
    }

    let mut seen = [0u32; 2];
    info!("PROF: sampling");
    platform::profile::start(HZ);
    for tick in 0..SAMPLE_SECS * 10 {
        Timer::after(Duration::from_millis(100)).await;
        if tick + 1 == SAMPLE_SECS * 10 {
            platform::profile::stop();
        }
        for core in 0..2 {
            let n = platform::profile::drain(core, &mut seen[core], &mut buffer);
            for &pc in buffer.iter().take(n) {
                add(&mut counts[core], pc);
            }
        }
    }
    // One last drain after the timers stopped.
    for core in 0..2 {
        let n = platform::profile::drain(core, &mut seen[core], &mut buffer);
        for &pc in buffer.iter().take(n) {
            add(&mut counts[core], pc);
        }
    }

    for (core, table) in counts.iter().enumerate() {
        let total: u32 = table.iter().map(|&(_, n)| n).sum();
        info!("PROF core {core} total {total}");
        let mut top: Vec<(u32, u32)> =
            table.iter().filter(|&&(_, n)| n != 0).map(|&(block, n)| (n, block & !31)).collect();
        top.sort_unstable_by(|a, b| b.cmp(a));
        for &(n, pc) in top.iter().take(TOP) {
            info!("PROF core {core} pc {pc:08x} n {n}");
        }
    }
}
