/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Which rows a screen buffer already shows.
//!
//! Many games draw fewer than 60 different pictures in a second, or change only a part of them. So **a picture
//! that is the same as the last one does not have to be shown,** and of the others, only the rows that a buffer
//! does not have from earlier are put into it.

use core::num::NonZeroU64;
use core::ops::Range;

use kameno_pie::Pixels;

use crate::Painter;

/// The rows of a picture.
const ROWS: usize = 224;
/// How many are put into a buffer at a time.
const STEP: usize = 4;

/// What each buffer shows, by [`Painter::mark`].
type Marks = [Option<NonZeroU64>; ROWS / STEP];

/// Screen buffers for pictures of 256 or 512 by 224 pixels, that are used in any order. How wide the picture is does
/// not matter for what a buffer has.
#[derive(Clone, Debug)]
pub struct Screens<const COUNT: usize> {
    marks: [Marks; COUNT],
    /// The one that is shown, or soon.
    latest: Option<usize>,
}

/// A picture that is put into a buffer while it is drawn.
#[derive(Debug)]
pub struct Showing {
    screen: usize,
    /// The next row.
    row: usize,
    /// Whether any row so far is not as in the last picture. Nothing is put anywhere before that.
    differs: bool,
}

impl Showing {
    /// The buffer that it is put into.
    #[must_use]
    pub const fn screen(&self) -> usize {
        self.screen
    }
}

/// How a picture ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// It is the last one again, and the buffer was not used.
    Same,
    /// It is in the buffer.
    New,
    /// It is not, as it is not one of 256 pixels. [`Screens::whole`] may do it.
    Not,
}

impl<const COUNT: usize> Screens<COUNT> {
    /// With nothing known of any.
    #[must_use]
    pub const fn new() -> Self {
        Self { marks: [[None; ROWS / STEP]; COUNT], latest: None }
    }

    /// Begins a picture in a buffer, that is not the last one's.
    #[must_use]
    pub const fn begin(&self, screen: usize) -> Showing {
        Showing { screen, row: 0, differs: false }
    }

    /// Goes on with the rows that are finished. `put` gets four after the other, from the first ones on, or `None` if
    /// the buffer has them. The length says how far apart they are.
    pub fn work(&mut self, showing: &mut Showing, painter: &mut Painter, mut put: impl FnMut(Option<&[Pixels]>)) {
        while showing.row < ROWS {
            let rows = showing.row..showing.row + STEP;
            if !painter.is_finished(&rows) {
                return;
            }
            let mark = painter.mark(rows.clone());
            let has = |screen: Option<usize>| {
                mark.is_some() && screen.and_then(|screen| self.marks.get(screen)?.get(rows.start / STEP)) == Some(&mark)
            };
            if !showing.differs {
                if has(self.latest) {
                    showing.row += STEP;
                } else {
                    // The buffer can have something else than the last picture, so it begins with the first rows.
                    (showing.differs, showing.row) = (true, 0);
                }
                continue;
            }
            if has(Some(showing.screen)) {
                put(None);
            } else {
                let Some(pixels) = painter.finished_rows(rows.clone()) else { return };
                put(Some(pixels));
                if let Some(known) = self.marks.get_mut(showing.screen).and_then(|marks| marks.get_mut(rows.start / STEP)) {
                    *known = mark;
                }
            }
            showing.row += STEP;
        }
    }

    /// Ends it, when all of the picture is drawn.
    pub fn end(&mut self, showing: Showing, painter: &Painter) -> Shown {
        let picture = painter.picture();
        if showing.row < ROWS || (picture.width, picture.height) != (256, ROWS) {
            return Shown::Not;
        }
        if !showing.differs {
            return Shown::Same;
        }
        self.latest = Some(showing.screen);
        Shown::New
    }

    /// Puts a picture into a buffer when all of it is drawn. `put` gets four rows after the other, or `None` if the
    /// buffer has them.
    pub fn whole(&mut self, screen: usize, painter: &Painter, mut put: impl FnMut(Option<Range<usize>>)) -> Shown {
        let picture = painter.picture();
        if picture.height != ROWS || picture.interlaced || !painter.is_whole() {
            return Shown::Not;
        }
        let marks: Marks = core::array::from_fn(|at| painter.mark(at * STEP..(at + 1) * STEP));
        let known = marks.iter().all(Option::is_some);
        if known && self.latest.and_then(|latest| self.marks.get(latest)) == Some(&marks) {
            return Shown::Same;
        }
        let Some(has) = self.marks.get_mut(screen) else { return Shown::Not };
        for (at, (has, mark)) in has.iter_mut().zip(marks).enumerate() {
            let is_there = mark.is_some() && *has == mark;
            put((!is_there).then_some(at * STEP..(at + 1) * STEP));
            *has = mark;
        }
        self.latest = Some(screen);
        Shown::New
    }

    /// Something else is in a buffer now.
    pub fn forget(&mut self, screen: usize) {
        if let Some(marks) = self.marks.get_mut(screen) {
            *marks = [None; ROWS / STEP];
        }
    }

    /// The buffer with something else is shown.
    pub fn show_other(&mut self, screen: usize) {
        self.forget(screen);
        self.latest = Some(screen);
    }
}

impl<const COUNT: usize> Default for Screens<COUNT> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec;

    use super::*;
    use crate::cartridge::Video;
    use crate::painter::Log;
    use crate::ppu::Beam;

    const WIDTH: usize = 256;

    struct Random(u64);

    impl Random {
        fn below(&mut self, end: u32) -> u32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 32) as u32 % end
        }
    }

    /// Something in this line that shows, or not.
    fn change(log: &mut Log, random: &mut Random, line: u16) {
        let at = Beam::new(line, random.below(1300) as u16);
        let value = random.below(256) as u8;
        match random.below(7) {
            0 => log.write(0x00, value & 0x0F, at),
            1 => [value, 0].into_iter().for_each(|value| log.write(0x0D, value, at)),
            2 => [value, 0].into_iter().for_each(|value| log.write(0x0E, value, at)),
            3 => [0, value, value & 0x7F].into_iter().zip([0x21, 0x22, 0x22]).for_each(|(value, to)| log.write(to, value, at)),
            // Only gets through while the lines are not drawn.
            4 => [value, 0x04, value, 0x00].into_iter().zip([0x16, 0x17, 0x18, 0x19]).for_each(|(value, to)| log.write(to, value, at)),
            5 => log.write(0x2C, value & 0x11, at),
            // Now and then all of the picture is twice as wide.
            _ => log.write(0x05, if value < 0x60 { 0x05 } else { 0x01 }, at),
        }
    }

    fn double(to: &mut [u16], from: &[u16]) {
        to.chunks_mut(2).zip(from).for_each(|(to, &from)| to.fill(from));
    }

    fn put_wide(to: &mut [u16], from: &[u16]) {
        if from.len() == WIDTH { double(to, from) } else { to.copy_from_slice(from) }
    }

    /// The buffers of an app that leaves pictures out have what a painter draws that does all of each.
    #[test]
    fn screens_show_what_is_drawn() {
        let mut random = Random(0x1234_5678_9ABC_DEF1);
        let (mut full, mut quick) = (Painter::new(Video::Ntsc), Painter::new(Video::Ntsc));
        quick.leave_rows_out();
        let mut screens = Screens::<3>::new();
        let mut buffers = vec![vec![0u16; 2 * WIDTH * ROWS]; 3];
        let (mut latest, mut same, mut ran_on, mut wide, mut wide_same) = (0, 0, 0, 0, 0);
        let mut copied = 0;
        let (mut log, mut next) = (Log::new(), Log::new());
        for frame in 0..1500 {
            log.clear();
            log.take(&mut next);
            // After a DMA that ran on, the picture has already begun.
            let first = if ran_on > 0 { ran_on } else { 225 };
            if first == 225 {
                if frame == 0 {
                    [0x0F, 0x01, 0x04, 0x10, 0x01].into_iter().zip([0x00, 0x05, 0x07, 0x0B, 0x2C]).for_each(|(value, to)| log.write(to, value, Beam::new(230, 0)));
                    log.write(0x15, 0x80, Beam::new(230, 0));
                    [0x00, 0x10].into_iter().zip([0x16, 0x17]).for_each(|(value, to)| log.write(to, value, Beam::new(230, 0)));
                    for _ in 0..512 {
                        [0x18, 0x19].into_iter().for_each(|to| log.write(to, random.below(256) as u8, Beam::new(231, 0)));
                    }
                }
                if random.below(3) == 0 {
                    change(&mut log, &mut random, 240);
                }
                log.start_frame();
            }
            let changes = if random.below(2) == 0 { 0 } else { random.below(4) };
            let mut line = if first == 225 { 1 } else { first };
            for _ in 0..changes {
                line += random.below(60) as u16;
                if line < 224 {
                    change(&mut log, &mut random, line);
                }
            }
            log.end_picture();
            ran_on = if random.below(8) == 0 { 1 + random.below(150) as u16 } else { 0 };
            if ran_on > 0 {
                change(&mut log, &mut random, 240);
                log.start_frame();
                change(&mut log, &mut random, ran_on / 2);
                log.catch_up(Beam::new(ran_on, 0));
            } else {
                log.catch_up(Beam::new(225, 0));
            }
            log.split_next(&mut next);

            full.follow(&log, true, |_| ());
            if random.below(6) == 0 {
                quick.follow(&log, false, |_| ());
                continue;
            }
            let halves = random.below(5) == 0;
            quick.halve(halves);
            let screen = (latest + 1 + random.below(2) as usize) % 3;
            let mut showing = screens.begin(screen);
            let mut row = 0;
            let mut show = |painter: &mut Painter| {
                screens.work(&mut showing, painter, |rows| {
                    if let Some(rows) = rows {
                        let to = buffers[screen][row * 2 * WIDTH..].chunks_mut(2 * WIDTH);
                        to.zip(rows.chunks(rows.len() / STEP)).for_each(|(to, from)| double(to, kameno_pie::flat_slice(&from[..WIDTH / 8])));
                    }
                    row += STEP;
                });
            };
            quick.follow(&log, true, &mut show);
            show(&mut quick);
            match screens.end(showing, &quick) {
                Shown::Same => same += 1,
                Shown::New => latest = screen,
                Shown::Not => {
                    let (picture, mut row) = (quick.picture(), 0);
                    let shown = screens.whole(screen, &quick, |rows| {
                        for row in rows.into_iter().flatten() {
                            let from = &picture.pixels[row * picture.stride..][..picture.width];
                            put_wide(&mut buffers[screen][row * 2 * WIDTH..][..2 * WIDTH], from);
                        }
                        row += STEP;
                    });
                    match shown {
                        Shown::Same => wide_same += 1,
                        Shown::New => (latest, wide) = (screen, wide + 1),
                        // Rows are missing in the first one of another width.
                        Shown::Not => {
                            assert!(!quick.is_whole());
                            continue;
                        }
                    }
                    assert!(shown == Shown::Same || row == ROWS);
                }
            }
            let picture = full.picture();
            for (row, (is, shown)) in picture.pixels.chunks(picture.stride).zip(buffers[latest].chunks(2 * WIDTH)).enumerate() {
                let mut whole = [0; 2 * WIDTH];
                put_wide(&mut whole, &is[..picture.width]);
                if halves && row % 2 == 1 && whole != *shown {
                    assert!(buffers[latest][(row - 1) * 2 * WIDTH..].starts_with(shown), "picture {frame}, copied row {row}");
                    copied += 1;
                    continue;
                }
                assert!(whole == *shown, "picture {frame}, row {row}");
            }
        }
        assert!((100..1300).contains(&same), "{same} pictures were the same as the one before");
        assert!(copied > 40, "{copied} rows were only copies");
        assert!(wide > 20 && wide_same > 5, "{wide} wide pictures, and {wide_same} the same as before");
    }
}
