/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Emulator benchmark (`bench` feature): runs the largest ROM of each kind in
//! `/ROMS` for a minute with scripted input, then logs one `BENCH` line per
//! emulator. `KAMENO_BENCH_ONLY=gba` at build time runs just that one.

use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use embassy_time::Timer;
use log::{info, warn};

use crate::storage::files::{Entry, Kind};

/// Load and warm-up time before measuring.
const WARMUP_MS: u32 = 10_000;
const MEASURE_MS: u32 = 60_000;
const POLL_MS: u32 = 50;

struct Emulator {
    name: &'static str,
    kind: Kind,
    frames: &'static AtomicU32,
    worst_us: &'static AtomicU32,
    over_budget: &'static AtomicU32,
}

// Run GBA first. Other emulators retain display buffers after exit,
// leaving too little PSRAM for the large cartridge's JIT arena.
const EMULATORS: [Emulator; 4] = [
    Emulator { name: "gba", kind: Kind::Gba, frames: &crate::games::gba::FRAMES, worst_us: &crate::games::gba::FRAME_US_MAX, over_budget: &crate::games::gba::OVER_BUDGET },
    Emulator { name: "gbc", kind: Kind::GameBoy, frames: &crate::games::gameboy::FRAMES, worst_us: &crate::games::gameboy::FRAME_US_MAX, over_budget: &crate::games::gameboy::OVER_BUDGET },
    Emulator { name: "pico8", kind: Kind::Pico8, frames: &crate::games::pico8::FRAMES, worst_us: &crate::games::pico8::FRAME_US_MAX, over_budget: &crate::games::pico8::OVER_BUDGET },
    Emulator { name: "nes", kind: Kind::Nes, frames: &crate::games::nes::FRAMES, worst_us: &crate::games::nes::FRAME_US_MAX, over_budget: &crate::games::nes::OVER_BUDGET },
];

/// The largest `/ROMS` file of each emulator's kind, in `EMULATORS` order.
async fn find_roms() -> [Option<Entry>; 4] {
    let mut found = [None; 4];
    let mut request = crate::storage::files::ListRequest { path: [0; kameno_protocol::file_ops::FILE_PATH_MAX_LEN], path_len: 4, start_index: 0 };
    if let Some(path) = request.path.get_mut(..4) {
        path.copy_from_slice(b"ROMS");
    }
    loop {
        // The card may still be mounting.
        let Some(reply) = crate::storage::files::list(crate::storage::files::ListRequest { ..request }).await.filter(|reply| reply.ok) else {
            Timer::after_millis(500).await;
            continue;
        };
        for entry in reply.entries.iter().take(reply.count).filter(|entry| !entry.is_dir) {
            let kind = Kind::of(entry.name.get(..usize::from(entry.name_len)).unwrap_or(&[]));
            for (slot, emulator) in found.iter_mut().zip(&EMULATORS) {
                // The largest file of each kind: /ROMS also holds tiny test
                // ROMs (a 1 KiB HELLO.GBA) that measure nothing.
                if kind == Some(emulator.kind) && slot.is_none_or(|old: Entry| entry.size > old.size) {
                    *slot = Some(*entry);
                }
            }
        }
        if !reply.has_more {
            return found;
        }
        request.start_index = reply.next_start_index;
    }
}

/// Press Start for 100 ms and A for 100 ms every second, so games leave
/// their title screens.
fn press(elapsed_ms: u32) {
    let phase = elapsed_ms % 1000;
    let start = phase < 100;
    let a = (500..600).contains(&phase);
    crate::games::gameboy::JOYPAD.store(!(u8::from(a) | u8::from(start) << 3), Relaxed);
    crate::games::nes::BUTTONS.store(crate::games::nes::buttons_from(a, false, false, start, false, false, false, false), Relaxed);
    // A GBA input script (`KAMENO_GBA_BENCH_INPUT`) presses by emulated
    // frame; wall-clock presses on top made each run take its own path.
    if option_env!("KAMENO_GBA_BENCH_INPUT").is_none() {
        crate::games::gba::BUTTONS.store(u16::from(a) | u16::from(start) << 3, Relaxed);
    }
}

#[embassy_executor::task]
pub async fn run() {
    // SAFETY: the future holds only plain data.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    // Keep the directory page out of the static task future.
    let roms = alloc::boxed::Box::pin(find_roms()).await;
    for (emulator, rom) in EMULATORS.iter().zip(&roms) {
        if option_env!("KAMENO_BENCH_ONLY").is_some_and(|only| only != emulator.name) {
            continue;
        }
        let Some(rom) = rom else {
            warn!("bench: no ROM for {}", emulator.name);
            continue;
        };
        let initial = emulator.frames.load(Relaxed);
        if !crate::storage::files::start_rom(rom).await {
            warn!("bench: {} did not start", emulator.name);
            continue;
        }
        // Starting a ROM queues an SD request. Large cartridges can take
        // longer than the entire warm-up to load and decompress.
        let deadline = embassy_time::Instant::now() + embassy_time::Duration::from_secs(60);
        while emulator.frames.load(Relaxed) == initial && embassy_time::Instant::now() < deadline {
            Timer::after_millis(POLL_MS.into()).await;
        }
        if emulator.frames.load(Relaxed) == initial {
            warn!("bench: {} produced no frames", emulator.name);
            continue;
        }
        let mut elapsed_ms = 0;
        while elapsed_ms < WARMUP_MS {
            press(elapsed_ms);
            Timer::after_millis(POLL_MS.into()).await;
            elapsed_ms += POLL_MS;
        }
        let frames_start = emulator.frames.load(Relaxed);
        let over_start = emulator.over_budget.load(Relaxed);
        let underruns_start = platform::audio::underruns();
        let dry_start = platform::audio::dry_outs();
        let time_start = platform::now_us();
        // The game publishes its worst frame once a second; polling faster
        // sees every window.
        let mut worst_us = 0;
        while elapsed_ms < WARMUP_MS + MEASURE_MS {
            press(elapsed_ms);
            Timer::after_millis(POLL_MS.into()).await;
            elapsed_ms += POLL_MS;
            worst_us = worst_us.max(emulator.worst_us.load(Relaxed));
        }
        let frames = emulator.frames.load(Relaxed).wrapping_sub(frames_start);
        let over = emulator.over_budget.load(Relaxed).wrapping_sub(over_start);
        let underruns = platform::audio::underruns().wrapping_sub(underruns_start);
        let dry = platform::audio::dry_outs().wrapping_sub(dry_start);
        let micros = platform::now_us().wrapping_sub(time_start).max(1);
        let centi_fps = u64::from(frames) * 100_000_000 / micros;
        let within_deci_pct = u64::from(frames.saturating_sub(over)) * 1000 / u64::from(frames.max(1));
        info!(
            "BENCH {} fps {}.{:02} worst_frame_us {} within_budget_pct {}.{} audio_underruns {} audio_dry {}",
            emulator.name,
            centi_fps / 100,
            centi_fps % 100,
            worst_us,
            within_deci_pct / 10,
            within_deci_pct % 10,
            underruns,
            dry,
        );
    }
    press(200); // release all buttons
    info!("BENCH done");
}
