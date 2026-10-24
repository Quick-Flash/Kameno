/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! One frame buffer, shared line by line by the PPU and the display.
//!
//! The display draws the frame the emulator is writing (or has just
//! finished): before reading a line it waits until that line is written.
//! The emulator, before overwriting a line of the next frame, waits until
//! the display has read it. Drawing (~13.5 ms over SPI) is slower than
//! emulating but shorter than a frame period, so neither usually waits
//! long. Waits are bounded: if the two run on one core and block each
//! other, the wait gives up and that line may show the other frame.

use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use embassy_time::Instant;
use supren_no_panic::no_panic;

use super::cart::HEIGHT;

/// The frame being written, and how many of its lines are.
static EMU_SEQ: AtomicU32 = AtomicU32::new(0);
static EMU_LINES: AtomicU32 = AtomicU32::new(0);
/// The frame being drawn (`IDLE` when none), and how many of its lines
/// have been read.
static DRAW_SEQ: AtomicU32 = AtomicU32::new(IDLE);
static DRAW_LINES: AtomicU32 = AtomicU32::new(0);
const IDLE: u32 = u32::MAX;
/// Longest waits for the other side, in µs.
const WRITE_WAIT_US: u64 = 2_000;
const READ_WAIT_US: u64 = 10_000;
/// After one wait gives up, that side stops waiting until its next frame,
/// so a stalled partner costs one timeout, not one per line.
static WRITER_GAVE_UP: AtomicBool = AtomicBool::new(false);
static READER_GAVE_UP: AtomicBool = AtomicBool::new(false);

/// Waits up to `us` for `done`, unless `gave_up` is set; sets it on timeout.
#[no_panic]
fn wait(us: u64, gave_up: &AtomicBool, done: impl Fn() -> bool) {
    if done() || gave_up.load(SeqCst) {
        return;
    }
    let start = Instant::now().as_micros();
    while !done() {
        if Instant::now().as_micros().wrapping_sub(start) >= us {
            super::diag::beam_gave_up();
            gave_up.store(true, SeqCst);
            return;
        }
        core::hint::spin_loop();
    }
}

/// Emulator: a frame starts; its lines follow with [`line_written`].
#[no_panic]
pub(super) fn frame_begin() {
    WRITER_GAVE_UP.store(false, SeqCst);
    EMU_LINES.store(0, SeqCst);
    EMU_SEQ.fetch_add(1, SeqCst);
}

/// Emulator: the frame ended (lines not drawn, with the LCD off, keep their
/// last contents).
#[no_panic]
pub(super) fn frame_end() {
    EMU_LINES.store(HEIGHT as u32, SeqCst);
}

/// Emulator, before writing `line`: waits while the display still needs the
/// previous frame's `line`.
#[inline(always)]
#[no_panic]
pub(super) fn before_write(line: u32) {
    let previous = EMU_SEQ.load(SeqCst).wrapping_sub(1);
    if DRAW_SEQ.load(SeqCst) == previous && DRAW_LINES.load(SeqCst) <= line {
        wait(WRITE_WAIT_US, &WRITER_GAVE_UP, || {
            DRAW_SEQ.load(SeqCst) != previous || DRAW_LINES.load(SeqCst) > line
        });
    }
}

#[inline(always)]
#[no_panic]
pub(super) fn line_written(line: u32) {
    EMU_LINES.store(line + 1, SeqCst);
}

/// Display: starts drawing the current frame; returns it.
#[no_panic]
pub(super) fn draw_begin() -> u32 {
    READER_GAVE_UP.store(false, SeqCst);
    DRAW_LINES.store(0, SeqCst);
    loop {
        let seq = EMU_SEQ.load(SeqCst);
        DRAW_SEQ.store(seq, SeqCst);
        // A frame that started in between did not see the mark; draw it.
        if EMU_SEQ.load(SeqCst) == seq {
            return seq;
        }
    }
}

/// Display, before reading `line` of frame `seq`: waits until it is
/// written. [`after_read`] follows.
#[no_panic]
pub(super) fn before_read(seq: u32, line: u32) {
    wait(READ_WAIT_US, &READER_GAVE_UP, || {
        EMU_SEQ.load(SeqCst) != seq || EMU_LINES.load(SeqCst) > line
    });
}

/// Display: lines up to `line` are read; the PPU may overwrite them.
#[no_panic]
pub(super) fn after_read(line: u32) {
    DRAW_LINES.store(line + 1, SeqCst);
}

/// Display: done with the frame.
#[no_panic]
pub(super) fn draw_end() {
    DRAW_SEQ.store(IDLE, SeqCst);
}

/// The frame being written, for redraws.
#[no_panic]
pub(super) fn current() -> u32 {
    EMU_SEQ.load(SeqCst)
}
