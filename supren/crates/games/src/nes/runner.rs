/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Runs the playing NES on the emulator task (firmware: `emu_task`), paced
//! at the cartridge's frame rate, so emulation stays off the display's
//! paths and runs on either core.
//!
//! The session publishes its machine while playing and revokes it before
//! touching the machine itself (saving, switching ROM, leaving). Finished
//! lines reach the display through the session's `LineQueue`.

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU16, AtomicU32, Ordering::SeqCst};
use embassy_time::Instant;
use supren_nes::cartridge::Region;
use supren_nes::instance::Nes;
use supren_no_panic::{no_panic, panic_unproven};

use super::diag;
use super::host::NesHost;

/// Frames run in one step when behind; any further backlog is dropped.
const CATCH_UP: u32 = 2;

static ACTIVE: AtomicPtr<Nes<'static, NesHost>> = AtomicPtr::new(core::ptr::null_mut());
static PROFILER: AtomicPtr<diag::Samples> = AtomicPtr::new(core::ptr::null_mut());
/// Set by the runner while it may use `ACTIVE`'s machine.
static BUSY: AtomicBool = AtomicBool::new(false);
static RESTART_CLOCK: AtomicBool = AtomicBool::new(false);
/// One frame of the playing cartridge's region, in µs.
static FRAME_US: AtomicU32 = AtomicU32::new(NTSC_FRAME_US);
const NTSC_FRAME_US: u32 = 16_639;
const PAL_FRAME_US: u32 = 19_997;
/// Controller 1, as the session last read it.
pub(super) static BUTTONS: AtomicU16 = AtomicU16::new(0);
/// Frames run since boot; each frame's lines carry its number.
static FRAME_SEQ: AtomicU32 = AtomicU32::new(0);

static WAKE: AtomicPtr<()> = AtomicPtr::new(core::ptr::null_mut());

/// The runner's own state; only `step` uses it, under `BUSY`.
struct RunnerState {
    next_frame_us: u64,
    dc_q16: i32,
}
struct Cell(UnsafeCell<RunnerState>);
// SAFETY: one runner task calls `step`; nothing else touches the cell.
unsafe impl Sync for Cell {}
static STATE: Cell = Cell(UnsafeCell::new(RunnerState {
    next_frame_us: 0,
    dc_q16: 0,
}));

/// Firmware: `wake` makes the runner task call [`step`] soon.
#[no_panic]
pub fn set_waker(wake: fn()) {
    WAKE.store(wake as *mut (), SeqCst);
}

#[panic_unproven(reason = "calls the firmware's waker, outside the panic policy")]
fn wake() {
    let wake = WAKE.load(SeqCst);
    if !wake.is_null() {
        // SAFETY: only `set_waker` stores non-null values, from a `fn()`.
        let wake: fn() = unsafe { core::mem::transmute::<*mut (), fn()>(wake) };
        wake();
    }
}

/// Starts running `nes` from now, sampling into `profiler`. Both must stay
/// valid and untouched by anything else until [`revoke`] returns.
#[panic_unproven(reason = "calls the firmware's waker, outside the panic policy")]
pub(super) fn publish(
    nes: *mut Nes<'static, NesHost>,
    profiler: *mut diag::Samples,
    region: Region,
) {
    FRAME_US.store(
        match region {
            Region::Ntsc => NTSC_FRAME_US,
            Region::Pal => PAL_FRAME_US,
        },
        SeqCst,
    );
    PROFILER.store(profiler, SeqCst);
    RESTART_CLOCK.store(true, SeqCst);
    ACTIVE.store(nes, SeqCst);
    wake();
}

/// Stops the runner using `nes` (if published); returns once it is not.
#[no_panic]
pub(super) fn revoke(nes: *mut Nes<'static, NesHost>) {
    let _ = ACTIVE.compare_exchange(nes, core::ptr::null_mut(), SeqCst, SeqCst);
    while BUSY.load(SeqCst) {
        core::hint::spin_loop();
    }
}

/// Runs one frame of `nes`: buttons in, lines to the display's queue, sound
/// to the mixer.
#[panic_unproven(reason = "calls into supren-nes, which is not under the panic policy")]
pub(super) fn run_frame(
    nes: &mut Nes<'static, NesHost>,
    samples: &mut diag::Samples,
    dc_q16: &mut i32,
) {
    nes.set_buttons(diag::joypad().unwrap_or(BUTTONS.load(SeqCst)));
    let frame = FRAME_SEQ.fetch_add(1, SeqCst).wrapping_add(1);
    nes.host_mut().begin_frame(frame);
    let start = Instant::now().as_micros() as u32;
    // Sampling is enabled only around the core's frame.
    let sampled = diag::draw_begin(samples);
    nes.run_frame();
    diag::draw_end(sampled);
    let elapsed = (Instant::now().as_micros() as u32).wrapping_sub(start);
    #[cfg(feature = "nes-diagnostics")]
    diag::core_time(elapsed);
    diag::frame_done(elapsed, samples);
    let mut host = nes.host_mut();
    let (ring, audio) = host.take_audio_samples();
    #[cfg(feature = "nes-diagnostics")]
    let audio_t0 = Instant::now();
    crate::gameboy::audio::push_nes(ring, audio, dc_q16);
    #[cfg(feature = "nes-diagnostics")]
    diag::audio_time(audio_t0.elapsed().as_micros() as u32);
}

/// Firmware runner task: runs the frames due at `now_us`. Returns when to
/// call again, or `None` to wait for the waker.
#[inline(never)]
#[panic_unproven(reason = "calls into supren-nes, which is not under the panic policy")]
pub fn step(now_us: u64) -> Option<u64> {
    BUSY.store(true, SeqCst);
    let nes = ACTIVE.load(SeqCst);
    let profiler = PROFILER.load(SeqCst);
    if nes.is_null() || profiler.is_null() {
        BUSY.store(false, SeqCst);
        return None;
    }
    // SAFETY: published, and `revoke` waits while `BUSY`; `STATE` is only
    // used here.
    let (nes, samples, state) = unsafe { (&mut *nes, &mut *profiler, &mut *STATE.0.get()) };
    let frame_us = u64::from(FRAME_US.load(SeqCst));
    if RESTART_CLOCK.swap(false, SeqCst) {
        state.next_frame_us = now_us;
        state.dc_q16 = 0;
    }
    let mut ran = 0;
    while now_us >= state.next_frame_us && ran < CATCH_UP {
        run_frame(nes, samples, &mut state.dc_q16);
        state.next_frame_us += frame_us;
        ran += 1;
    }
    if now_us >= state.next_frame_us {
        state.next_frame_us = now_us + frame_us;
    }
    let next = state.next_frame_us;
    BUSY.store(false, SeqCst);
    Some(next)
}
