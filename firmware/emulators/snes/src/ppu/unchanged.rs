/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Lines that have not changed since they were last drawn, and stay as they are.
//!
//! Each line remembers the registers and a mark of the objects that it was drawn with, and which parts of
//! VRAM it used. Each of these parts, and CGRAM, remember when they last changed.

use core::num::NonZeroU64;
use core::ops::Range;

use crate::ppu::memory::VRAM_WORDS;
use crate::ppu::picture::MOST_LINES;
use crate::ppu::registers::Registers;
use crate::ppu::scene::Scene;

/// Pages of VRAM, with a bit for each.
pub type Pages = u32;

/// The words of a page.
const PAGE_WORDS: usize = VRAM_WORDS / Pages::BITS as usize;

/// All pages.
pub const ALL_PAGES: Pages = !0;

/// Those that mode 7 uses: the first half of VRAM.
pub const MODE_7_PAGES: Pages = ALL_PAGES >> (Pages::BITS / 2);

/// The page that has a word of VRAM.
#[inline(always)]
pub fn page_of(address: usize) -> Pages {
    1 << (address / PAGE_WORDS)
}

/// When a line was drawn, and what it was drawn from.
#[derive(Clone, Copy, Debug)]
struct Line {
    /// The moment, or [`NEVER`].
    drawn: u64,
    regs: Registers,
    mosaic_row: u16,
    /// What it used of VRAM. This can be too much.
    pages: Pages,
    /// See [`ObjectLine::mark`](crate::ppu::objects::ObjectLine::mark). 0 without any objects.
    objects: [u32; 2],
    /// It only has what the line above it has, so it has to be drawn the next time.
    is_copy: bool,
}

/// The moment at which nothing was drawn.
const NEVER: u64 = 0;

/// The lines that are in the buffer. Those of an interlaced picture never are.
#[derive(Clone, Debug)]
pub struct Unchanged {
    /// The moment, which is another one for each line that is drawn. Changes after that
    /// count as of the next moment. Even when it goes on for each line of each picture, it
    /// takes millions of years until it wraps.
    now: u64,
    /// When each page of VRAM last changed.
    vram: [u64; Pages::BITS as usize],
    /// When any page of VRAM last changed.
    vram_any: u64,
    /// When CGRAM last changed.
    colours: u64,
    lines: [Line; MOST_LINES],
}

impl Unchanged {
    /// Without any lines.
    pub fn new() -> Self {
        let line = Line {
            drawn: NEVER,
            regs: Registers::power_on(),
            mosaic_row: 0,
            pages: 0,
            objects: [0; 2],
            is_copy: false,
        };
        Unchanged {
            now: NEVER,
            vram: [NEVER; _],
            vram_any: NEVER,
            colours: NEVER,
            lines: [line; MOST_LINES],
        }
    }

    /// How many whole lines were drawn, and did not stay as they were.
    #[cfg(test)]
    pub fn drawn_lines(&self) -> u64 {
        self.now
    }

    /// Has to be called when a word of VRAM changes.
    #[inline]
    pub fn vram_changed(&mut self, address: usize) {
        let next = self.now + 1;
        self.vram[address / PAGE_WORDS] = next;
        self.vram_any = next;
    }

    /// Has to be called when CGRAM changes.
    pub fn colours_changed(&mut self) {
        self.colours = self.now + 1;
    }

    /// Forgets the lines from `first` on, counted from 1. They are not in the buffer any more,
    /// or there were changes that this was not told of.
    pub fn forget_from(&mut self, first: u16) {
        for line in &mut self.lines[usize::from(first).min(MOST_LINES + 1) - 1..] {
            line.drawn = NEVER;
        }
    }

    /// Forgets the line of the scene, when not all of it is drawn at once.
    pub fn forget(&mut self, scene: &Scene<'_>) {
        self.lines[usize::from(scene.line) - 1].drawn = NEVER;
    }

    /// Remembers that all of the line was just drawn, and which pages of VRAM it used.
    pub fn drawn(&mut self, scene: &Scene<'_>, pages: Pages) {
        let number = usize::from(scene.line) - 1;
        self.now += 1;
        self.lines[number] = Line {
            // Each field has other lines of some layers.
            drawn: if scene.regs.interlace() { NEVER } else { self.now },
            regs: *scene.regs,
            mosaic_row: scene.mosaic_row,
            pages,
            objects: scene.objects.mark,
            is_copy: false,
        };
    }

    /// Remembers that the line just became a copy of the one above it.
    pub fn copied(&mut self, scene: &Scene<'_>) {
        self.drawn(scene, 0);
        self.lines[usize::from(scene.line) - 1].is_copy = true;
    }

    /// A number for what rows of the picture have, counted from 0: another one as soon as any of them is drawn
    /// anew. `None` if that is not known.
    pub fn mark(&self, rows: Range<usize>) -> Option<NonZeroU64> {
        let lines = self.lines.get(rows)?;
        lines.iter().try_fold(NEVER, |last, line| (line.drawn != NEVER).then_some(last.max(line.drawn))).and_then(NonZeroU64::new)
    }

    /// Whether drawing all of the line would give what it was last time. This can be wrong
    /// when it says no, and as good as never when it says yes.
    pub fn is_same(&self, scene: &Scene<'_>) -> bool {
        let number = usize::from(scene.line) - 1;
        let line = &self.lines[number];
        if line.drawn == NEVER
            || line.is_copy
            || self.colours > line.drawn
            || line.mosaic_row != scene.mosaic_row
            || line.objects != scene.objects.mark
            || line.regs != *scene.regs
        {
            return false;
        }
        if self.vram_any > line.drawn {
            let mut pages = line.pages;
            while pages != 0 {
                let page = pages.trailing_zeros() as usize;
                if self.vram[page] > line.drawn {
                    return false;
                }
                pages &= pages - 1;
            }
        }
        true
    }
}
