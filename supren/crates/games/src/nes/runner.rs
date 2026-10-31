/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Runs the playing NES on the emulator task (firmware: `emu_task`), one
//! frame per request from the display ([`request_frame`]), so emulation
//! stays off the display's paths and runs on either core. The display asks
//! for the next frame once it has the current frame's last line, so the
//! emulator runs while the display sends that frame to the panel, but it
//! can't drift ahead of the display and overrun the line queue.
//!
//! The session publishes its machine while playing and revokes it before
//! touching the machine itself (saving, switching ROM, leaving). Finished
//! lines reach the display through the session's `LineQueue`.

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU16, AtomicU32, Ordering::SeqCst};
use embassy_time::Instant;
use supren_nes::instance::Nes;
use supren_no_panic::{no_panic, panic_unproven};

use super::diag;
use super::host::NesHost;

static ACTIVE: AtomicPtr<Nes<'static, NesHost>> = AtomicPtr::new(core::ptr::null_mut());
static PROFILER: AtomicPtr<diag::Samples> = AtomicPtr::new(core::ptr::null_mut());
/// Set by the runner while it may use `ACTIVE`'s machine.
static BUSY: AtomicBool = AtomicBool::new(false);
/// Set by the display when it starts a frame; the runner runs one.
static FRAME_REQUESTED: AtomicBool = AtomicBool::new(false);
/// Set while the runner is inside a frame, including while it waits for
/// queue room between lines.
static IN_FRAME: AtomicBool = AtomicBool::new(false);
/// Controller 1, as the session last read it.
pub(super) static BUTTONS: AtomicU16 = AtomicU16::new(0);
/// Frames run since boot; each frame's lines carry its number.
static FRAME_SEQ: AtomicU32 = AtomicU32::new(0);

static WAKE: AtomicPtr<()> = AtomicPtr::new(core::ptr::null_mut());

/// The runner's own state; only `step` uses it, under `BUSY`.
struct RunnerState {
    dc_q16: i32,
    /// Core time of the frame in progress, in µs.
    frame_us: u32,
}
struct Cell(UnsafeCell<RunnerState>);
// SAFETY: one runner task calls `step`; nothing else touches the cell.
unsafe impl Sync for Cell {}
static STATE: Cell = Cell(UnsafeCell::new(RunnerState {
    dc_q16: 0,
    frame_us: 0,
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

/// Starts running `nes` on display frame requests, sampling into
/// `profiler`. Both must stay valid and untouched by anything else until
/// [`revoke`] returns.
#[panic_unproven(reason = "calls the firmware's waker, outside the panic policy")]
pub(super) fn publish(nes: *mut Nes<'static, NesHost>, profiler: *mut diag::Samples) {
    PROFILER.store(profiler, SeqCst);
    // SAFETY: the runner is not using `STATE`: no machine is published.
    unsafe {
        let state = &mut *STATE.0.get();
        state.dc_q16 = 0;
        state.frame_us = 0;
    }
    IN_FRAME.store(false, SeqCst);
    FRAME_REQUESTED.store(true, SeqCst);
    ACTIVE.store(nes, SeqCst);
    wake();
}

/// Display: the runner runs the next emulated frame. The runner polls for
/// this (waking it would call the firmware's waker, which the display's
/// `#[no_panic]` path can't).
#[no_panic]
pub(super) fn request_frame() {
    FRAME_REQUESTED.store(true, SeqCst);
}

/// Whether the runner is between frames with no request pending.
#[no_panic]
pub(super) fn idle() -> bool {
    !FRAME_REQUESTED.load(SeqCst) && !IN_FRAME.load(SeqCst)
}

/// How often the runner checks for a frame request while a game plays.
const POLL_US: u64 = 250;

/// Stops the runner using `nes` (if published); returns once it is not.
#[no_panic]
pub(super) fn revoke(nes: *mut Nes<'static, NesHost>) {
    let _ = ACTIVE.compare_exchange(nes, core::ptr::null_mut(), SeqCst, SeqCst);
    while BUSY.load(SeqCst) {
        core::hint::spin_loop();
    }
}

/// Runs `nes` line by line, starting a frame if none is in progress: buttons
/// in, lines to the display's queue, sound to the mixer at the frame's end.
/// With `yield_when_full`, returns early (`false`) when the queue has no room
/// for another line, instead of spinning until the display takes one; the
/// next call carries on. Returns whether the frame finished.
#[panic_unproven(reason = "calls into supren-nes, which is not under the panic policy")]
fn run_lines(
    nes: &mut Nes<'static, NesHost>,
    samples: &mut diag::Samples,
    state: &mut RunnerState,
    yield_when_full: bool,
) -> bool {
    if !IN_FRAME.swap(true, SeqCst) {
        nes.set_buttons(diag::joypad().unwrap_or(BUTTONS.load(SeqCst)));
        let frame = FRAME_SEQ.fetch_add(1, SeqCst).wrapping_add(1);
        nes.host_mut().begin_frame(frame);
        state.frame_us = 0;
    }
    let start = Instant::now().as_micros() as u32;
    // Sampling is enabled only around the core's lines.
    let sampled = diag::draw_begin(samples);
    let mut complete = false;
    while !yield_when_full || nes.host().queue_has_room() {
        if nes.step_scanline() {
            complete = true;
            break;
        }
    }
    diag::draw_end(sampled);
    state.frame_us = state
        .frame_us
        .wrapping_add((Instant::now().as_micros() as u32).wrapping_sub(start));
    if !complete {
        return false;
    }
    #[cfg(feature = "nes-diagnostics")]
    diag::core_time(state.frame_us);
    diag::frame_done(state.frame_us, samples);
    let mut host = nes.host_mut();
    let (ring, audio) = host.take_audio_samples();
    #[cfg(feature = "nes-diagnostics")]
    let audio_t0 = Instant::now();
    crate::gameboy::audio::push_nes(ring, audio, &mut state.dc_q16);
    #[cfg(feature = "nes-diagnostics")]
    diag::audio_time(audio_t0.elapsed().as_micros() as u32);
    drop(host);
    IN_FRAME.store(false, SeqCst);
    true
}

/// Test: runs one whole frame of `nes` without yielding.
#[cfg(test)]
pub(super) fn run_frame(
    nes: &mut Nes<'static, NesHost>,
    samples: &mut diag::Samples,
    dc_q16: &mut i32,
) {
    let mut state = RunnerState {
        dc_q16: *dc_q16,
        frame_us: 0,
    };
    run_lines(nes, samples, &mut state, false);
    *dc_q16 = state.dc_q16;
}

/// Firmware runner task: runs the frame the display requested, if any.
/// Returns when to check again, or `None` (nothing playing) to wait for the
/// waker.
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
    if IN_FRAME.load(SeqCst) || FRAME_REQUESTED.swap(false, SeqCst) {
        run_lines(nes, samples, state, true);
    }
    BUSY.store(false, SeqCst);
    Some(now_us + POLL_US)
}
