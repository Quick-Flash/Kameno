/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Finished NES lines, passed from the emulator task to the display.
//!
//! One producer (the runner, through `NesHost::draw_line`) and one consumer
//! (`NesLive::draw_raw`). A whole frame does not fit in RAM, so the queue
//! holds a few strips' worth and the two sides follow each other: the
//! emulator waits while the queue is full, the display while it is empty.
//! Waits are bounded like `gameboy::beam`'s: after one gives up, that side
//! stops waiting until its next frame, dropping (emulator) or skipping
//! (display) lines rather than stalling.

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use embassy_time::Instant;
use supren_no_panic::no_panic;

/// Lines held: one display strip and a spare.
pub(crate) const QUEUE_LINES: usize = 64;
const _: () = assert!(QUEUE_LINES.is_power_of_two());
/// Visible pixels per line (source columns 8..248).
pub(crate) const VISIBLE: usize = 240;
/// Longest waits for the other side, in µs.
const WRITE_WAIT_US: u64 = 2_000;
const READ_WAIT_US: u64 = 10_000;

/// One finished line: its frame, source line, PPU mask (for the palette) and
/// palette indices.
#[derive(Clone, Copy)]
pub(crate) struct QueuedLine {
    pub frame: u32,
    pub y: u8,
    pub mask: u8,
    pub pixels: [u8; VISIBLE],
}

impl QueuedLine {
    #[cfg(test)]
    const EMPTY: Self = Self {
        frame: 0,
        y: 0,
        mask: 0,
        pixels: [0; VISIBLE],
    };
}

/// Any byte pattern is valid (session storage is zeroed before use).
pub(crate) struct LineQueue {
    slots: [UnsafeCell<QueuedLine>; QUEUE_LINES],
    /// Lines pushed and popped since the queue was made; their difference is
    /// the queue's length.
    pushed: AtomicU32,
    popped: AtomicU32,
    writer_gave_up: AtomicBool,
    reader_gave_up: AtomicBool,
}

// SAFETY: one producer writes a slot only while it is outside `popped ..
// pushed`, and publishes it by advancing `pushed`; one consumer reads slots
// inside that range and releases them by advancing `popped`.
unsafe impl Sync for LineQueue {}

/// Waits up to `us` for `done`, unless `gave_up` is set; sets it on timeout.
#[no_panic]
fn wait(us: u64, gave_up: &AtomicBool, done: impl Fn() -> bool) -> bool {
    if done() {
        return true;
    }
    if gave_up.load(SeqCst) {
        return false;
    }
    let start = Instant::now().as_micros();
    while !done() {
        if Instant::now().as_micros().wrapping_sub(start) >= us {
            gave_up.store(true, SeqCst);
            return false;
        }
        core::hint::spin_loop();
    }
    true
}

impl LineQueue {
    #[cfg(test)]
    pub(crate) const EMPTY: Self = Self {
        slots: [const { UnsafeCell::new(QueuedLine::EMPTY) }; QUEUE_LINES],
        pushed: AtomicU32::new(0),
        popped: AtomicU32::new(0),
        writer_gave_up: AtomicBool::new(false),
        reader_gave_up: AtomicBool::new(false),
    };

    /// Empties the queue (contents stay; they are rewritten before use).
    #[no_panic]
    pub(crate) fn clear(&mut self) {
        *self.pushed.get_mut() = 0;
        *self.popped.get_mut() = 0;
        *self.writer_gave_up.get_mut() = false;
        *self.reader_gave_up.get_mut() = false;
    }

    #[no_panic]
    fn slot(&self, count: u32) -> Option<&UnsafeCell<QueuedLine>> {
        self.slots.get(count as usize & (QUEUE_LINES - 1))
    }

    #[no_panic]
    fn len(&self) -> u32 {
        self.pushed
            .load(SeqCst)
            .wrapping_sub(self.popped.load(SeqCst))
    }

    /// Emulator: a frame starts; waits for the display again.
    #[no_panic]
    pub(crate) fn frame_begin(&self) {
        self.writer_gave_up.store(false, SeqCst);
    }

    /// Emulator: queues `y` of `frame`, waiting while the queue is full, or
    /// drops it once the display has stopped keeping up this frame.
    #[no_panic]
    pub(crate) fn push(&self, frame: u32, y: u8, mask: u8, indices: &[u8; 256]) {
        if !wait(WRITE_WAIT_US, &self.writer_gave_up, || {
            self.len() < QUEUE_LINES as u32
        }) {
            return;
        }
        let pushed = self.pushed.load(SeqCst);
        let (Some(slot), Some(visible)) = (self.slot(pushed), indices.get(8..8 + VISIBLE)) else {
            return;
        };
        // SAFETY: the slot is outside `popped .. pushed`, so the consumer
        // does not read it until `pushed` advances below.
        let line = unsafe { &mut *slot.get() };
        line.frame = frame;
        line.y = y;
        line.mask = mask;
        line.pixels.copy_from_slice(visible);
        self.pushed.store(pushed.wrapping_add(1), SeqCst);
    }

    /// Display: a frame of drawing starts; waits for the emulator again.
    #[no_panic]
    pub(crate) fn draw_begin(&self) {
        self.reader_gave_up.store(false, SeqCst);
    }

    /// Display: the oldest queued line, waiting for one if none is, or
    /// `None` once the emulator has stopped keeping up this frame.
    #[no_panic]
    pub(crate) fn peek(&self) -> Option<&QueuedLine> {
        if !wait(READ_WAIT_US, &self.reader_gave_up, || self.len() != 0) {
            return None;
        }
        let slot = self.slot(self.popped.load(SeqCst))?;
        // SAFETY: the slot is inside `popped .. pushed`, which the producer
        // does not write until `pop` releases it.
        Some(unsafe { &*slot.get() })
    }

    /// Display: releases the line [`LineQueue::peek`] returned.
    #[no_panic]
    pub(crate) fn pop(&self) {
        if self.len() != 0 {
            self.popped.fetch_add(1, SeqCst);
        }
    }
}
