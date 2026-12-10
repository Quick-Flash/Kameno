/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with
 * this file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Bounded development PC sampler. It is inert unless both the `pc-profile`
//! feature and `SUPREN_GBA_PC_PROFILE` are enabled for this build. Sampling
//! covers gameplay frames 1800..3300 and prints two compact per-core
//! histograms after the benchmark ends.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt::Write as _;
use embassy_time::{Duration, Timer};
use log::info;

unsafe extern "C" {
    fn supren_profile_start(hz: u32);
    fn supren_profile_set_enabled(enabled: u32);
    fn supren_profile_drain(core: u32, seen: *mut u32, out: *mut u32, max: u32) -> u32;
}

const HZ: u32 = 250;
const FIRST_FRAME: u32 = 1800;
const END_FRAME: u32 = 3300;
const RING_DRAIN_CAPACITY: usize = 512;

#[embassy_executor::task]
pub async fn run() {
    if option_env!("SUPREN_GBA_BENCH_FRAMES").is_none()
        || option_env!("SUPREN_GBA_PC_PROFILE").is_none()
    {
        return;
    }

    // Wait until the GBA session has warmed up. Timers are not allocated and
    // no sampling interrupts run during normal boot or the baseline frames.
    // A session may start any time after boot (from the library or the
    // protocol), so wait for one rather than giving up.
    loop {
        if !crate::gba::RUNNING.load(core::sync::atomic::Ordering::Acquire) {
            Timer::after(Duration::from_millis(500)).await;
            continue;
        }
        if crate::gba::FRAMES.load(core::sync::atomic::Ordering::Relaxed) >= FIRST_FRAME {
            break;
        }
        Timer::after(Duration::from_millis(100)).await;
    }

    // SAFETY: starts one independent timer on each P4 HP core. The callback
    // writes only to that core's ring; the task drains after each interval.
    unsafe { supren_profile_start(HZ) };
    unsafe { supren_profile_set_enabled(1) };

    let mut seen = [0u32; 2];
    const SLOTS: usize = 8192;
    // [phase][core]: phase 1 while translated code runs (`gba-jit`).
    let mut counts = [
        [vec![(0u32, 0u32); SLOTS], vec![(0u32, 0u32); SLOTS]],
        [vec![(0u32, 0u32); SLOTS], vec![(0u32, 0u32); SLOTS]],
    ];
    let mut in_arena = [[0u32; 2]; 2];
    // On the heap: the task future lives in internal RAM, which is short.
    let mut buffer = vec![0u32; RING_DRAIN_CAPACITY];
    let mut active = true;
    loop {
        Timer::after(Duration::from_millis(100)).await;
        let frame = crate::gba::FRAMES.load(core::sync::atomic::Ordering::Relaxed);
        if active
            && (frame >= END_FRAME
                || !crate::gba::RUNNING.load(core::sync::atomic::Ordering::Acquire))
        {
            // Stop interrupts before the final drain and formatting.
            unsafe { supren_profile_set_enabled(0) };
            active = false;
        }

        let phase = usize::from(crate::gba::JIT_ACTIVE.load(core::sync::atomic::Ordering::Relaxed));
        for core in 0..2 {
            // SAFETY: `buffer` contains the requested maximum number of words.
            let n = unsafe {
                supren_profile_drain(
                    core,
                    &mut seen[core as usize],
                    buffer.as_mut_ptr(),
                    buffer.len() as u32,
                )
            } as usize;
            for &pc in buffer.iter().take(n) {
                #[cfg(all(feature = "gba-jit", target_arch = "riscv32"))]
                if crate::gba::JIT_RANGES.iter().any(|(start, end)| {
                    (start.load(core::sync::atomic::Ordering::Relaxed)..end.load(core::sync::atomic::Ordering::Relaxed)).contains(&pc)
                }) {
                    in_arena[phase][core as usize] += 1;
                }
                let block = (pc & !31) | 1;
                let mut slot = (block >> 5) as usize % SLOTS;
                for _ in 0..SLOTS {
                    let Some(entry) = counts[phase][core as usize].get_mut(slot) else {
                        break;
                    };
                    if entry.0 == block || entry.0 == 0 {
                        *entry = (block, entry.1.saturating_add(1));
                        break;
                    }
                    slot = (slot + 1) % SLOTS;
                }
            }
        }

        if !active && !crate::gba::RUNNING.load(core::sync::atomic::Ordering::Acquire) {
            // Logging is delayed until after the benchmark has stopped, so
            // formatting and UART output do not contaminate its last window.
            for (phase, core) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                let table = &counts[phase][core];
                let total: u32 = table.iter().map(|&(_, n)| n).sum();
                let mut top: Vec<(u32, u32)> = table
                    .iter()
                    .filter(|&&(_, n)| n != 0)
                    .map(|&(block, n)| (n, block & !31))
                    .collect();
                top.sort_unstable_by(|a, b| b.cmp(a));
                let mut line = String::new();
                for (index, (count, pc)) in top.iter().take(24).enumerate() {
                    if index != 0 {
                        line.push(' ');
                    }
                    let _ = write!(&mut line, "{pc:08x}:{count}");
                }
                if total == 0 {
                    continue;
                }
                info!(
                    "profile {} core {core}: GBA frames {FIRST_FRAME}..{END_FRAME}, {total} samples, {} in translated code; {line}",
                    if phase == 1 { "translated" } else { "interpreted" },
                    in_arena[phase][core]
                );
            }
            return;
        }
    }
}
