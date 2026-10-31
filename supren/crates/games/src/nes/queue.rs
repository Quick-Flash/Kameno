/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! NES line jobs, passed from the emulator task to the display.
//!
//! One producer (the runner, through `NesHost::draw_line_job`) and one
//! consumer (`NesLive::draw_raw`, which composes each job's pixels, so that
//! work runs on the display's core instead of the emulator's). A whole frame does not fit in RAM, so the queue
//! holds a few strips' worth and the two sides follow each other: the
//! emulator waits while the queue is full, the display while it is empty.
//! Waits are bounded like `gameboy::beam`'s: after one gives up, that side
//! stops waiting until its next frame, dropping (emulator) or skipping
//! (display) lines rather than stalling.

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use embassy_time::Instant;
use supren_nes::output::LineJob;
use supren_no_panic::no_panic;

/// Lines held: one display strip and a spare.
pub(crate) const QUEUE_LINES: usize = 64;
const _: () = assert!(QUEUE_LINES.is_power_of_two());
/// Visible pixels per line (source columns 8..248).
pub(crate) const VISIBLE: usize = 240;
/// Longest waits for the other side, in µs.
const WRITE_WAIT_US: u64 = 2_000;
const READ_WAIT_US: u64 = 10_000;

/// One line to draw: its frame, source line and the job that composes it.
#[derive(Clone, Copy)]
pub(crate) struct QueuedLine {
    pub frame: u32,
    pub y: u8,
    pub job: LineJob,
}

impl QueuedLine {
    // SAFETY: every field is plain bytes, so all zeros is valid.
    #[cfg(test)]
    const EMPTY: Self = unsafe { core::mem::zeroed() };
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
/// `writer` names the side for diagnostics.
#[no_panic]
fn wait(us: u64, gave_up: &AtomicBool, writer: bool, done: impl Fn() -> bool) -> bool {
    if done() {
        return true;
    }
    if gave_up.load(SeqCst) {
        return false;
    }
    let start = Instant::now().as_micros();
    while !done() {
        let waited = Instant::now().as_micros().wrapping_sub(start);
        if waited >= us {
            gave_up.store(true, SeqCst);
            #[cfg(feature = "nes-diagnostics")]
            super::diag::queue_wait(writer, waited as u32, true);
            return false;
        }
        core::hint::spin_loop();
    }
    #[cfg(feature = "nes-diagnostics")]
    super::diag::queue_wait(
        writer,
        Instant::now().as_micros().wrapping_sub(start) as u32,
        false,
    );
    #[cfg(not(feature = "nes-diagnostics"))]
    let _ = writer;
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

    /// Whether another line fits.
    #[no_panic]
    pub(crate) fn has_room(&self) -> bool {
        self.len() < QUEUE_LINES as u32
    }

    /// Whether no line is queued.
    #[no_panic]
    pub(crate) fn is_empty(&self) -> bool {
        self.len() == 0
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
    pub(crate) fn push(&self, frame: u32, y: u8, job: &LineJob) {
        if !wait(WRITE_WAIT_US, &self.writer_gave_up, true, || {
            self.len() < QUEUE_LINES as u32
        }) {
            return;
        }
        let pushed = self.pushed.load(SeqCst);
        let Some(slot) = self.slot(pushed) else {
            return;
        };
        // SAFETY: the slot is outside `popped .. pushed`, so the consumer
        // does not read it until `pushed` advances below.
        let line = unsafe { &mut *slot.get() };
        line.frame = frame;
        line.y = y;
        line.job = *job;
        self.pushed.store(pushed.wrapping_add(1), SeqCst);
    }

    /// Emulator: the slot for the next line, to build its job in place,
    /// waiting while the queue is full; `None` once the display has stopped
    /// keeping up this frame (the line is dropped). [`LineQueue::commit`]
    /// queues it.
    #[no_panic]
    pub(crate) fn reserve(&self) -> Option<core::ptr::NonNull<LineJob>> {
        if !wait(WRITE_WAIT_US, &self.writer_gave_up, true, || {
            self.len() < QUEUE_LINES as u32
        }) {
            return None;
        }
        let slot = self.slot(self.pushed.load(SeqCst))?;
        // SAFETY: the slot is outside `popped .. pushed`, so the consumer
        // does not read it until `commit` advances `pushed`.
        Some(core::ptr::NonNull::from(unsafe { &mut (*slot.get()).job }))
    }

    /// Test: the slot [`LineQueue::reserve`] returned, not yet committed.
    #[cfg(test)]
    pub(crate) fn reserved(&self) -> core::ptr::NonNull<LineJob> {
        let slot = self.slot(self.pushed.load(SeqCst)).unwrap();
        core::ptr::NonNull::from(unsafe { &mut (*slot.get()).job })
    }

    /// Emulator: queues the slot [`LineQueue::reserve`] returned as `y` of
    /// `frame`.
    #[no_panic]
    pub(crate) fn commit(&self, frame: u32, y: u8) {
        let pushed = self.pushed.load(SeqCst);
        let Some(slot) = self.slot(pushed) else {
            return;
        };
        // SAFETY: as in `reserve`; the job itself is already written.
        let line = unsafe { &mut *slot.get() };
        line.frame = frame;
        line.y = y;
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
        if !wait(READ_WAIT_US, &self.reader_gave_up, false, || {
            self.len() != 0
        }) {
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
