/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with
 * this file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Development PC sampler (feature `pc-profile`). Once any emulator has run
//! `WARMUP_FRAMES` frames, samples both cores for `SAMPLE_SECS`, then logs
//! the top blocks per core on lines starting `PROF`. Symbolize with
//! `p4/tools/prof_symbolize.py`.

use alloc::vec;
use alloc::vec::Vec;
use core::sync::atomic::Ordering::Relaxed;
use embassy_time::{Duration, Timer};
use log::info;

const HZ: u32 = 2000;
const WARMUP_FRAMES: u32 = 300;
const SAMPLE_SECS: u64 = 10;
const SLOTS: usize = 8192;
const TOP: usize = 40;

fn frames() -> u32 {
    crate::gameboy::FRAMES
        .load(Relaxed)
        .max(crate::nes::FRAMES.load(Relaxed))
        .max(crate::gba::FRAMES.load(Relaxed))
        .max(crate::pico8::FRAMES.load(Relaxed))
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
