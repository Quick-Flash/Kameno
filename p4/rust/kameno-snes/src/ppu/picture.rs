/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The finished picture.

#[allow(unused_imports)]
use alloc::{borrow::ToOwned, boxed::Box, format, string::{String, ToString}, vec, vec::Vec};

use core::ops::Range;


use crate::ppu::beam::WIDTH;

use kameno_pie::{Pixels, Wide, flat_slice, flat_slice_mut};

/// Pixels in a row of the buffer, which is also the width of a high resolution picture.
const STRIDE: usize = 2 * WIDTH;
/// Lines of a picture with overscan.
pub const MOST_LINES: usize = 239;
const ROWS: usize = 2 * MOST_LINES;

/// A picture to show. See [`Ppu::picture`](crate::ppu::Ppu::picture).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Picture<'a> {
    /// The colours, with red in bits 0 to 4, green in 5 to 9 and blue in 10 to 14. Bit 15
    /// is 0. Brightness is already in them. Row `y` starts at `y * stride`, and what
    /// follows its `width` pixels is not part of the picture.
    pub pixels: &'a [u16],
    /// 256, or 512 if any line has high resolution. Then the pixels of the others are
    /// doubled.
    pub width: usize,
    /// 224 or 239, or twice that with interlace. Then every other row is of the field
    /// before, and the rows of this one start from its number, 0 or 1.
    pub height: usize,
    /// How many pixels the rows are apart: 512.
    pub stride: usize,
    /// Whether the picture has both fields.
    pub interlaced: bool,
}

/// How a row of the buffer is kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Row {
    /// 256 pixels.
    #[default]
    Low,
    /// 256 pixels, each twice.
    Doubled,
    /// 512 pixels.
    High,
    /// It was drawn, but only [`Recent`] had it.
    LeftOut,
}

impl Row {

}

/// The rows that [`Recent`] keeps. [`Painter::follow`](crate::Painter::follow) says every four lines that some
/// are finished, and four can be left from the time before.
const RECENT: usize = 8;

/// The last rows of 256 pixels that were drawn, in the painter's own memory, which can be faster than the
/// picture's. What makes
/// something of finished rows gets them from here. The picture has them too, as later ones often stay the same.
#[derive(Clone, Debug)]
pub struct Recent {
    rows: [Wide; RECENT],
    /// Which rows of the picture these are.
    numbers: [u16; RECENT],
}

impl Recent {
    const NONE: u16 = u16::MAX;

    pub fn new() -> Self {
        Self { rows: [[Pixels([0; 8]); WIDTH / 8]; RECENT], numbers: [Self::NONE; RECENT] }
    }

    /// Another picture begins.
    pub fn forget(&mut self) {
        self.numbers = [Self::NONE; RECENT];
    }

    /// Where a row of the picture is drawn.
    pub fn row_mut(&mut self, row: u16) -> &mut Wide {
        let at = usize::from(row) % RECENT;
        self.numbers[at] = row;
        &mut self.rows[at]
    }

    /// Whether later rows are where these would be.
    pub fn is_past(&self, rows: Range<usize>) -> bool {
        rows.into_iter().any(|row| {
            let here = self.numbers[row % RECENT];
            here != Self::NONE && usize::from(here) > row
        })
    }

    /// Makes a row the same as the one above it. `false` if that is not here.
    pub fn copy_above(&mut self, row: u16) -> bool {
        let Some(above) = row.checked_sub(1) else { return false };
        let from = usize::from(above) % RECENT;
        if self.numbers[from] != above {
            return false;
        }
        *self.row_mut(row) = self.rows[from];
        true
    }

    /// Takes a row from the picture, if it is not here and has 256 pixels.
    pub fn copy(&mut self, row: u16, picture: &Buffer) {
        let number = usize::from(row);
        if self.numbers[number % RECENT] == row {
            return;
        }
        if let Some(from) = picture.plain_rows(number..number + 1).and_then(|row| row.first_chunk()) {
            *self.row_mut(row) = *from;
        }
    }

    /// Rows that are all here, one after the other. There can be [`RECENT`], from a multiple of them on.
    pub fn rows(&self, rows: Range<usize>) -> Option<&[Pixels]> {
        let at = rows.start % RECENT..rows.start % RECENT + rows.len();
        let are_here = self.numbers.get(at.clone())?.iter().zip(rows).all(|(&number, row)| usize::from(number) == row);
        self.rows.get(at).filter(|_| are_here).map(|rows| rows.as_flattened())
    }
}

/// The buffer that lines are drawn into.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Buffer {
    pixels: Box<[Pixels]>,
    rows: [Row; ROWS],
    /// For the picture that is being drawn.
    interlaced: bool,
    /// Width, height and interlace of the last finished picture.
    shape: (usize, usize, bool),
}

impl Buffer {
    /// A black picture.
    pub fn new() -> Self {
        Buffer {
            pixels: vec![Pixels([0; 8]); STRIDE * ROWS / 8].into_boxed_slice(),
            rows: [Row::Low; ROWS],
            interlaced: false,
            shape: (WIDTH, 224, false),
        }
    }

    /// Takes the state of another one, without using new memory.
    pub fn load(&mut self, other: &Buffer) {
        let Buffer { pixels, rows, interlaced, shape } = self;
        pixels.copy_from_slice(&other.pixels);
        *rows = other.rows;
        *interlaced = other.interlaced;
        *shape = other.shape;
    }

    /// The row that a line is drawn into.
    fn row(&self, line: u16, field: u16) -> usize {
        usize::from(if self.interlaced { line * 2 + field } else { line })
    }

    /// Whether the row of `line`, which counts from 0, is as [`put`](Self::put) leaves it
    /// after all of it was drawn. Rows of an interlaced picture never count.
    pub fn is_as_drawn(&self, line: u16, hires: bool) -> bool {
        let kind = if hires { Row::High } else { Row::Low };
        !self.interlaced && self.rows[usize::from(line)] == kind
    }

    /// The row of `line` stays out of the picture.
    pub fn leave_out(&mut self, line: u16) {
        self.rows[usize::from(line)] = Row::LeftOut;
    }

    /// Whether the last finished picture is of the usual kind, that [`Recent`] is enough for.
    pub fn is_plain(&self) -> bool {
        self.shape == (WIDTH, 224, false)
    }

    /// Whether the last finished picture has all its rows.
    pub fn is_whole(&self) -> bool {
        !self.rows.iter().take(self.shape.1).any(|&row| row == Row::LeftOut)
    }

    /// Rows of the picture that is being drawn, if each has 256 pixels and there is only one field.
    pub fn plain_rows(&self, rows: Range<usize>) -> Option<&[Pixels]> {
        let plain = !self.interlaced && self.rows.get(rows.clone())?.iter().all(|&row| row == Row::Low);
        self.pixels.get(rows.start * STRIDE / 8..rows.end * STRIDE / 8).filter(|_| plain)
    }

    /// Whether the picture that is being drawn is interlaced.
    pub fn interlaced(&self) -> bool {
        self.interlaced
    }

    /// Starts a picture. It keeps its rows until they are drawn again, so that an
    /// interlaced one still has the other field's.
    pub fn begin(&mut self, interlaced: bool) {
        self.interlaced = interlaced;
    }

    /// Says that a line is drawn soon.
    pub fn expect(&self, line: u16) {
        if let Some(row) = self.pixels.get(usize::from(line) * STRIDE / 8..).and_then(|rows| rows.get(..WIDTH / 8)) {
            kameno_pie::expect(row);
        }
    }

    /// Returns the slice in the buffer to draw into directly when a piece fits as-is, or `None`
    /// when a low-res piece has to be doubled onto an already high-res row.
    pub fn target_mut(
        &mut self,
        line: u16,
        field: u16,
        place: Range<usize>,
        hires: bool,
    ) -> Option<&mut [u16]> {
        let row = self.row(line, field);
        let kind = &mut self.rows[row];
        let pixels = &mut flat_slice_mut(&mut self.pixels)[row * STRIDE..][..STRIDE];
        if place.start == 0 {
            *kind = Row::Low;
        }
        if hires {
            if *kind == Row::Low {
                double(pixels, place.start);
                *kind = Row::High;
            }
            Some(&mut pixels[place.start * 2..place.end * 2])
        } else if *kind == Row::Low {
            Some(&mut pixels[place])
        } else {
            None
        }
    }

    /// Draws the pixels `place` of `line`, which counts from 0. `colours` starts with two
    /// for each pixel if `hires` is set, and otherwise with one. The pieces of a line come
    /// from left to right.
    pub fn put(
        &mut self,
        line: u16,
        field: u16,
        place: Range<usize>,
        colours: &[u16],
        hires: bool,
    ) {
        let row = self.row(line, field);
        let kind = &mut self.rows[row];
        let pixels = &mut flat_slice_mut(&mut self.pixels)[row * STRIDE..][..STRIDE];
        if place.start == 0 {
            *kind = Row::Low;
        }
        let pair = place.start * 2..place.end * 2;
        if hires {
            if *kind == Row::Low {
                double(pixels, place.start);
                *kind = Row::High;
            }
            let len = pair.len();
            pixels[pair].copy_from_slice(&colours[..len]);
        } else if *kind == Row::Low {
            let len = place.len();
            pixels[place].copy_from_slice(&colours[..len]);
        } else {
            for (pair, &colour) in pixels[pair].as_chunks_mut().0.iter_mut().zip(colours) {
                *pair = [colour; 2];
            }
        }
    }

    /// Finishes the picture after `drawn` lines, and gives all its rows the same width. It
    /// has 224 lines, or 239 if more were drawn. Lines that are missing are black. If the
    /// picture before it had another shape, there are no rows of the other field, and
    /// those of this `field` are shown twice.
    pub fn finish(&mut self, drawn: u16, field: u16) {
        let lines = if drawn > 224 { MOST_LINES } else { 224 };
        let fields = if self.interlaced { 2 } else { 1 };
        let height = lines * fields;

        let missing = usize::from(drawn) * fields..height;
        flat_slice_mut(&mut self.pixels)[missing.start * STRIDE..missing.end * STRIDE].fill(0);
        self.rows[missing].fill(Row::Low);
        if self.interlaced && (self.shape.1, self.shape.2) != (height, true) {
            for row in (usize::from(field)..height).step_by(2) {
                let other = row ^ 1;
                flat_slice_mut(&mut self.pixels).copy_within(row * STRIDE..(row + 1) * STRIDE, other * STRIDE);
                self.rows[other] = self.rows[row];
            }
        }

        let hires = self.rows[..height].contains(&Row::High);
        for (row, kind) in self.rows[..height].iter_mut().enumerate() {
            let pixels = &mut flat_slice_mut(&mut self.pixels)[row * STRIDE..][..STRIDE];
            match (hires, *kind) {
                (true, Row::Low) => {
                    double(pixels, WIDTH);
                    *kind = Row::Doubled;
                }
                (false, Row::Doubled) => {
                    for x in 0..WIDTH {
                        pixels[x] = pixels[x * 2];
                    }
                    *kind = Row::Low;
                }
                _ => {}
            }
        }
        self.shape = (if hires { STRIDE } else { WIDTH }, height, self.interlaced);
    }

    /// The last finished picture, as long as the next has not begun.
    pub fn picture(&self) -> Picture<'_> {
        let (width, height, interlaced) = self.shape;
        Picture {
            pixels: &flat_slice(&self.pixels)[..height * STRIDE],
            width,
            height,
            stride: STRIDE,
            interlaced,
        }
    }
}

/// Doubles the first `count` pixels of a row, from the last to the first so that none is
/// lost.
fn double(pixels: &mut [u16], count: usize) {
    for x in (0..count).rev() {
        pixels[x * 2] = pixels[x];
        pixels[x * 2 + 1] = pixels[x];
    }
}
