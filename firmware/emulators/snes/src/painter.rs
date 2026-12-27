/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Draws a console's pictures apart from it, so that another processor core can.
//!
//! The console's own picture chips never draw: they only have what a program can find out. Each frame
//! gives a [`Log`] of all that was done to them. A [`Painter`] has picture chips too, and does the same
//! to those at the same moments, so its pictures are the console's to the last bit. It needs every
//! log, in order, but it can leave out pictures when it is behind.

use alloc::boxed::Box;
use alloc::vec::Vec;
use core::num::NonZeroU64;
use core::ops::Range;

use crate::cartridge::Video;
use crate::ppu::{Beam, Picture, Ppu, Region, VBLANK_LINES, VramWords, VramWrite};

/// How many lines are drawn before [`Painter::follow`] does something else.
const LINES: u16 = 4;

/// An access to the picture chips, or a moment of the frame.
#[derive(Clone, Copy, Debug)]
struct Event {
    line: u16,
    clock: u16,
    kind: Kind,
    value: u8,
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    Write(u8),
    /// Many writes of a DMA: `value` is the first port, and the rest is in [`Log::blocks`].
    Block,
    /// A read that moves an address.
    Read(u8),
    StartFrame,
    CatchUp,
}

/// All that was done to the picture chips, from the end of one picture to the end of the next.
#[derive(Clone, Debug, Default)]
pub struct Log {
    events: Vec<Event>,
    /// For each [`Kind::Block`], its unit, how many bytes of that were before, how many bytes there are, in
    /// two bytes, and these.
    blocks: Vec<u8>,
    /// How many bytes the last event has, if [`Log::vram`] made it, or 0.
    vram_bytes: usize,
    /// Whether the picture has ended, and where the events and blocks of the next one begin.
    has_ended: bool,
    next: Option<(usize, usize)>,
}

impl Log {
    /// An empty log with room for a busy frame.
    #[must_use]
    pub fn new() -> Self {
        Self { events: Vec::with_capacity(4 * 1024), blocks: Vec::with_capacity(16 * 1024), vram_bytes: 0, has_ended: false, next: None }
    }

    pub(crate) fn clear(&mut self) {
        self.events.clear();
        self.blocks.clear();
        (self.vram_bytes, self.has_ended, self.next) = (0, false, None);
    }

    pub(crate) fn end_picture(&mut self) {
        self.has_ended = true;
    }

    /// Moves what is already of the next picture to an empty log. That is there after a long DMA, which the
    /// console does not stop in.
    pub(crate) fn split_next(&mut self, rest: &mut Self) {
        let Some((events, blocks)) = self.next.take() else { return };
        self.vram_bytes = 0;
        rest.events.extend(self.events.drain(events..));
        rest.blocks.extend(self.blocks.drain(blocks..));
        // All of this one's lines are over.
        self.catch_up(Beam::new(VBLANK_LINES[1], 0));
    }

    /// Adds another log, which is empty then.
    pub(crate) fn take(&mut self, rest: &mut Self) {
        self.vram_bytes = 0;
        self.events.append(&mut rest.events);
        self.blocks.append(&mut rest.blocks);
    }

    #[inline]
    pub(crate) fn write(&mut self, register: u8, value: u8, at: Beam) {
        self.push(Kind::Write(register), value, at);
    }

    /// Writes the bytes that HDMA sends one after the other, each 8 clocks later. `at` is that of the first one.
    #[inline]
    pub(crate) fn write_unit(&mut self, writes: impl Iterator<Item = (u8, u8)>, at: Beam) {
        self.events.extend(writes.zip((at.clock..).step_by(8)).map(|((register, value), clock)| Event {
            line: at.line,
            clock,
            kind: Kind::Write(register),
            value,
        }));
    }

    /// Room for a block of `count` bytes that a DMA writes from now on.
    pub(crate) fn block(&mut self, port: u8, unit: u8, before: usize, count: usize, at: Beam) -> &mut [u8] {
        self.push(Kind::Block, port, at);
        self.vram_bytes = 0;
        let [low, high] = (count as u16).to_le_bytes();
        self.blocks.extend([unit, (before % 4) as u8, low, high]);
        let start = self.blocks.len();
        self.blocks.resize(start + count, 0);
        &mut self.blocks[start..]
    }

    /// What the processor writes to VRAM's ports. Low and high bytes of a line that take turns make one block. What the
    /// picture chip lets through is the same for all of them, as nothing else was used in between.
    #[inline(always)]
    pub(crate) fn vram(&mut self, write: VramWrite, at: Beam) {
        let is_high = matches!(write, VramWrite::High(_));
        match write {
            VramWrite::Address(address) => {
                let [low, high] = address.to_le_bytes();
                self.write(0x16, low, at);
                return self.write(0x17, high, at);
            }
            _ if self.vram_bytes != 0
                && self.vram_bytes % 2 == usize::from(is_high)
                && self.events.last().is_some_and(|last| last.line == at.line && matches!(last.kind, Kind::Block)) => {}
            VramWrite::High(value) => return self.write(0x19, value, at),
            _ => {
                self.push(Kind::Block, 0x18, at);
                // Which ports take turns, from the first one on. The number of bytes comes below.
                self.blocks.extend([1, 0, 0, 0]);
                self.vram_bytes = 0;
            }
        }
        let start = self.blocks.len().saturating_sub(self.vram_bytes + 2);
        match write {
            VramWrite::Word(value) => {
                self.blocks.extend(value.to_le_bytes());
                self.vram_bytes += 2;
            }
            VramWrite::Low(value) | VramWrite::High(value) => {
                self.blocks.push(value);
                self.vram_bytes += 1;
            }
            VramWrite::Address(_) => {}
        }
        if let Some(count) = self.blocks.get_mut(start..start + 2) {
            count.copy_from_slice(&(self.vram_bytes as u16).to_le_bytes());
        }
    }

    /// Only these reads change what a later write does.
    #[inline]
    pub(crate) fn read(&mut self, register: u8, at: Beam) {
        if let 0x38..=0x3B = register {
            self.push(Kind::Read(register), 0, at);
        }
    }

    pub(crate) fn start_frame(&mut self) {
        if self.has_ended {
            self.next.get_or_insert((self.events.len(), self.blocks.len()));
        }
        self.push(Kind::StartFrame, 0, Beam::new(0, 0));
    }

    pub(crate) fn catch_up(&mut self, at: Beam) {
        self.push(Kind::CatchUp, 0, at);
    }

    #[inline]
    fn push(&mut self, kind: Kind, value: u8, at: Beam) {
        self.events.push(Event { line: at.line, clock: at.clock, kind, value });
    }
}

/// Picture chips that follow a console's and draw.
#[derive(Clone, Debug)]
pub struct Painter {
    ppu: Ppu,
}

impl Painter {
    /// For a console that was just turned on.
    #[must_use]
    pub fn new(video: Video) -> Self {
        let region = match video {
            Video::Ntsc => Region::Ntsc,
            Video::Pal => Region::Pal,
        };
        Self { ppu: Ppu::new(region) }
    }

    /// Uses other, faster memory for what it reads most, and returns what it had.
    pub fn move_vram(&mut self, to: Box<VramWords>) -> Box<VramWords> {
        self.ppu.move_vram(to)
    }

    /// From now on, [`Painter::picture`] has not all rows, which is faster. [`Painter::finished_rows`] has them,
    /// when it is asked each time that [`Painter::follow`] does something `between`.
    pub fn leave_rows_out(&mut self) {
        self.ppu.leave_rows_out();
    }

    /// Whether every second line that changed is only a copy of the one above it. That takes much less time, for a
    /// picture that would come too late. As soon as it is off, these lines are drawn again. Only with
    /// [`Painter::leave_rows_out`], and for pictures of 256 by 224.
    pub fn halve(&mut self, on: bool) {
        self.ppu.halve(on);
    }

    /// Whether [`Painter::picture`] has all rows. With [`Painter::leave_rows_out`], a picture that is not
    /// 256 by 224 has them if the one before it was not either.
    #[must_use]
    pub fn is_whole(&self) -> bool {
        self.ppu.is_whole()
    }

    /// Follows the console for a frame. Without `draw`, [`Painter::picture`] stays as it is. Every few
    /// lines, it does something `between`, which can use the rows of this frame that are finished.
    pub fn follow(&mut self, log: &Log, draw: bool, mut between: impl FnMut(&mut Self)) {
        self.ppu.set_picture(draw);
        let mut blocks = log.blocks.as_slice();
        let mut told = self.ppu.line();
        for event in &log.events {
            while !self.ppu.in_vblank() && told + LINES <= event.line {
                told += LINES;
                self.ppu.catch_up(Beam::new(told, 0));
                between(self);
            }
            let at = Beam::new(event.line, event.clock);
            match event.kind {
                Kind::Write(register) => self.ppu.write(register, event.value, at),
                Kind::Block => {
                    if let Some((&[unit, before, low, high], rest)) = blocks.split_first_chunk() {
                        let count = usize::from(u16::from_le_bytes([low, high]));
                        let (bytes, rest) = rest.split_at(count.min(rest.len()));
                        self.ppu.write_block(event.value, unit, before.into(), bytes, at);
                        blocks = rest;
                    }
                }
                Kind::Read(register) => {
                    self.ppu.read(register, at, 0);
                }
                Kind::StartFrame => {
                    self.ppu.start_frame();
                    told = self.ppu.line();
                }
                Kind::CatchUp => self.ppu.catch_up(at),
            }
        }
    }

    /// Whether these rows of the picture that is being drawn are finished.
    #[must_use]
    pub fn is_finished(&self, rows: &Range<usize>) -> bool {
        self.ppu.is_finished(rows)
    }

    /// A number for what finished rows show: while it stays the same, they do too, also from one picture to the
    /// next. `None` if that is not known.
    #[must_use]
    pub fn mark(&self, rows: Range<usize>) -> Option<NonZeroU64> {
        self.ppu.mark(rows)
    }

    /// Up to eight rows of the picture that is being drawn, from a multiple of their number on. They are as far
    /// apart as the length says. `None` if not all are finished yet, or have 256 pixels.
    #[must_use]
    pub fn finished_rows(&mut self, rows: Range<usize>) -> Option<&[kameno_pie::Pixels]> {
        self.ppu.finished_rows(rows)
    }

    /// The last picture.
    #[must_use]
    pub fn picture(&self) -> Picture<'_> {
        self.ppu.picture()
    }

    #[cfg(test)]
    pub(crate) fn vram(&self) -> &VramWords {
        self.ppu.vram()
    }

    /// For tests: draws dot by dot. The result is the same, and it takes much longer.
    pub fn set_exact(&mut self, on: bool) {
        self.ppu.set_exact(on);
    }
}
