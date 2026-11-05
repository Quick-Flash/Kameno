/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Runs the playing machine on its own task (firmware: `emu_task`, shared with the NES), paced
//! at 59.73 Hz, so emulation overlaps the display's SPI transfers and runs on
//! the other core.
//!
//! The session publishes its machine while playing and revokes it before
//! touching the machine itself (saving, switching ROM, leaving). The PPU
//! and the display share one frame line by line (`beam`).

use core::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering::SeqCst};
use supren_gb::core::Gb;
use supren_no_panic::{no_panic, panic_unproven};

use super::cart::CartHost;
use super::diag;
use crate::runner::{Machine, Runner};

/// One frame at 59.73 Hz.
pub const FRAME_US: u64 = 16_742;
/// Frames run in one step when behind; any further backlog is dropped.
const CATCH_UP: u32 = 2;

/// Set by `publish`; the next `run` starts the clock from now.
static RESTART_CLOCK: AtomicBool = AtomicBool::new(false);
/// The Game Boy's runner.
pub(crate) static RUNNER: Runner<GbMachine> = Runner::new();
pub(super) static JOYPAD: AtomicU8 = AtomicU8::new(0xff);
/// Scripted buttons (active low) for frame `frame`, for the host tests and
/// the device tools' `#input`: Start, then A, every two seconds, and Right
/// held in alternate 10-second spells.
#[cfg(any(test, feature = "gb-diagnostics"))]
#[no_panic]
pub(crate) fn scripted_joypad(frame: u32) -> u8 {
    let t = frame % 120;
    let mut pressed = 0u8;
    if t < 5 {
        pressed |= 1 << 3;
    }
    if (60..65).contains(&t) {
        pressed |= 1;
    }
    if frame / 600 % 2 == 1 && t > 70 {
        pressed |= 1 << 7;
    }
    !pressed
}
/// Frames finished since the session started.
pub(super) static FRAME_SEQ: AtomicU32 = AtomicU32::new(0);
/// Cartridge RAM changed since the session last saved it.
pub(super) static RAM_DIRTY: AtomicBool = AtomicBool::new(false);
/// Frames run since cartridge RAM last changed.
pub(super) static RAM_QUIET_FRAMES: AtomicU32 = AtomicU32::new(0);

/// The Game Boy, run on a fixed deadline.
pub(crate) enum GbMachine {}

impl Machine for GbMachine {
    type Vm = Gb<CartHost>;
    /// When the next frame is due, in µs.
    type State = u64;
    const INIT: u64 = 0;

    #[no_panic]
    fn publish(_deadline: &mut u64) {
        RESTART_CLOCK.store(true, SeqCst);
    }

    /// Runs the frames due at `now_us`; returns the next deadline.
    #[inline(never)]
    #[panic_unproven(reason = "calls into supren-gb, which is not yet under the panic policy")]
    fn run(gb: &mut Gb<CartHost>, deadline: &mut u64, now_us: u64) -> u64 {
        if RESTART_CLOCK.swap(false, SeqCst) {
            *deadline = now_us;
        }
        let mut ran = 0;
        while now_us >= *deadline && ran < CATCH_UP {
            gb.direct.joypad =
                diag::joypad(FRAME_SEQ.load(SeqCst)).unwrap_or_else(|| JOYPAD.load(SeqCst));
            super::beam::frame_begin();
            let profiling = diag::frame_begin();
            let start = embassy_time::Instant::now().as_micros();
            gb.run_frame();
            let us = (embassy_time::Instant::now().as_micros() - start) as u32;
            diag::frame_end(profiling);
            super::beam::frame_end();
            let mut samples = [0i16; supren_gb::apu::AUDIO_NSAMPLES as usize];
            supren_gb::apu::minigb_apu_audio_callback(&mut gb.apu, &mut samples);
            super::audio::push(gb.host.audio(), &samples);
            FRAME_SEQ.fetch_add(1, SeqCst);
            diag::frame_done(us);
            if core::mem::take(&mut gb.host.ram_written) {
                RAM_DIRTY.store(true, SeqCst);
                RAM_QUIET_FRAMES.store(0, SeqCst);
            } else {
                RAM_QUIET_FRAMES.fetch_add(1, SeqCst);
            }
            *deadline += FRAME_US;
            ran += 1;
        }
        if now_us >= *deadline {
            diag::dropped(((now_us - *deadline) / FRAME_US) as u32 + 1);
            *deadline = now_us + FRAME_US;
        }
        *deadline
    }
}

/// Firmware runner task: runs what is due at `now_us`. Returns when to call
/// again, or `None` (nothing playing) to wait for the waker.
#[inline]
#[panic_unproven(reason = "calls into the emulator core, which is not under the panic policy")]
pub fn step(now_us: u64) -> Option<u64> {
    RUNNER.step(now_us)
}
