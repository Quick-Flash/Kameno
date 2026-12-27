/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Both chips as one: the registers, the lines, and catching up.

#[allow(unused_imports)]
use alloc::{borrow::ToOwned, boxed::Box, format, string::{String, ToString}, vec, vec::Vec};


use core::num::NonZeroU64;
use core::ops::Range;

use kameno_pie::{flat_slice, flat_slice_mut};

use crate::dma::UNITS;
use crate::ppu::beam::{Beam, Region, WIDTH, pixels_begun};
use crate::ppu::draw::{self, Kept, Previous};
use crate::ppu::exact;
use crate::ppu::memory::{Cgram, Oam, VRAM_WORDS, Vram, VramWords, VramWrite};
use crate::ppu::mode7;
use crate::ppu::objects::{Lines, ObjectLine, Search};
use crate::ppu::picture::{Buffer, Picture, Recent};
use crate::ppu::registers::{Latches, Registers};
use crate::ppu::scene::Scene;
use crate::ppu::unchanged::Unchanged;

/// The version that STAT77 has. SNESdev Wiki, "Version differences" knows no other.
const PPU1_VERSION: u8 = 1;
/// The version that STAT78 has. 1 to 3 exist (the same page).
const PPU2_VERSION: u8 = 3;

/// The clock at which the OAM address is loaded again in the first line of V-blank: H=10
/// (fullsnes, "SNES Timing H/V Events").
const OAM_RELOAD_CLOCK: u16 = 10 * 4;

/// The clock at which the field changes in line 0: H=1 (the same table).
const FIELD_CLOCK: u16 = 4;

/// The first line that can be in V-blank, and the line from which all are.
pub(crate) const VBLANK_LINES: [u16; 2] = [225, 240];

/// A clock after all that happens in a line.
const END_OF_LINE: u16 = u16::MAX;

/// The H and V counters as they were latched.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Counters {
    h: u16,
    v: u16,
    /// STAT78 bit 6.
    latched: bool,
    /// The next byte of OPHCT is the second.
    second_h: bool,
    second_v: bool,
    /// The level of the latch pin, which is bit 7 of WRIO and port 2's I/O line.
    pin: bool,
}

/// Where a line is in its mosaic blocks.
///
/// The first block starts at the top of the picture. A new size counts from the next
/// block on (fullsnes, "SNES PPU BG Control"). Super Famicom Development Wiki,
/// "Registers" says instead that a write to MOSAIC starts new blocks. The size is looked
/// at when a line starts here (a guess).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct MosaicRows {
    /// How many lines down in its block the line is.
    row: u16,
    /// The height of the block.
    height: u16,
}

/// All that a program can find out, or that decides about it later: the chips without the
/// picture. It is the same with and without a picture.
///
/// It only has what happened up to where the PPU has caught up, so
/// [`catch_up`](Ppu::catch_up) comes before comparing it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hardware {
    region: Region,
    /// The line that the PPU has caught up to. In V-blank, it can be any of its lines.
    line: u16,
    field: u16,
    /// What STAT78 still has at the very start of the frame. In the first one, it is the
    /// same field.
    field_before: u16,
    vblank: bool,
    mosaic: MosaicRows,
    regs: Registers,
    latches: Latches,
    vram: Vram,
    cgram: Cgram,
    oam: Oam,
    /// The line at which the OAM address is to be loaded again, if it was not yet.
    oam_reload: Option<u16>,
    search: Search,
    counters: Counters,
    /// The last value that each chip put on the bus: PPU1's and PPU2's open bus.
    open_bus: [u8; 2],
}

/// The picture, and how much of the line is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Canvas {
    /// How many pixels of the line are drawn.
    drawn: usize,
    previous: Previous,
    objects: ObjectLine,
    buffer: Buffer,
}

impl Hardware {

    /// Copies all fields. A derived `clone_from` would make a new VRAM first.
    fn load(&mut self, other: &Hardware) {
        let Hardware {
            region,
            line,
            field,
            field_before,
            vblank,
            mosaic,
            regs,
            latches,
            vram,
            cgram,
            oam,
            oam_reload,
            search,
            counters,
            open_bus,
        } = self;
        *region = other.region;
        *line = other.line;
        *field = other.field;
        *field_before = other.field_before;
        *vblank = other.vblank;
        *mosaic = other.mosaic.clone();
        *regs = other.regs;
        *latches = other.latches;
        vram.load(&other.vram);
        *cgram = other.cgram.clone();
        *oam = other.oam.clone();
        *oam_reload = other.oam_reload;
        *search = other.search;
        *counters = other.counters.clone();
        *open_bus = other.open_bus;
    }
}

impl Canvas {
    /// Copies all fields, for the same reason.
    fn load(&mut self, other: &Canvas) {
        let Canvas { drawn, previous, objects, buffer } = self;
        *drawn = other.drawn;
        *previous = other.previous;
        *objects = other.objects.clone();
        buffer.load(&other.buffer);
    }
}

/// PPU1 and PPU2, the Super Nintendo's picture chips.
///
/// The crate's documentation says how it is used. All of its state is plain data, and a
/// copy that is made at any moment goes on like the original. Comparing two compares the
/// hardware and the picture. What was found ahead and the switches are left out.
#[derive(Clone, Debug)]
pub struct Ppu {
    hardware: Hardware,
    canvas: Canvas,
    // Found ahead. All of it remembers what it was made from, or is told what changes.
    lines: Lines,
    kept: Kept,
    unchanged: Unchanged,
    recent: Recent,
    // Switches.
    /// Whether the picture gets all rows, and not only those that can stay as they are in the next one.
    whole_pictures: bool,
    /// See [`Painter::halve`](crate::Painter::halve).
    halves: bool,
    exact: bool,
    /// Whether this frame has a picture.
    draws: bool,
    /// Whether the next one has.
    draws_next: bool,
    /// Whether the program ever read the flags of too many objects. Until then, nobody looks for objects in a
    /// picture that is not drawn. The first time, the flags can be wrong for a frame.
    reads_flags: bool,
}

impl PartialEq for Ppu {
    fn eq(&self, other: &Self) -> bool {
        self.hardware == other.hardware && self.canvas == other.canvas
    }
}

impl Eq for Ppu {}

impl Ppu {

    /// A console that was just turned on, at line 0 and clock 0 of field 0.
    ///
    /// fullsnes, "SNES I/O Map" has some registers' values, and forced blank is on. The
    /// rest, and the three memories, have zeros (a guess).
    pub fn new(region: Region) -> Self {
        let mut ppu = Ppu {
            hardware: Hardware {
                region,
                line: 0,
                field: 0,
                field_before: 0,
                vblank: false,
                mosaic: MosaicRows::default(),
                regs: Registers::power_on(),
                latches: Latches::default(),
                vram: Vram::new(),
                cgram: Cgram::new(),
                oam: Oam::new(),
                oam_reload: None,
                search: Search::new(),
                counters: Counters {
                    h: 0x1FF,
                    v: 0x1FF,
                    latched: false,
                    second_h: false,
                    second_v: false,
                    pin: true,
                },
                open_bus: [0; 2],
            },
            canvas: Canvas {
                drawn: 0,
                previous: Previous::default(),
                objects: ObjectLine::new(),
                buffer: Buffer::new(),
            },
            lines: Lines::new(),
            kept: Kept::new(),
            unchanged: Unchanged::new(),
            recent: Recent::new(),
            whole_pictures: true,
            halves: false,
            exact: false,
            draws: true,
            draws_next: true,
            reads_flags: false,
        };
        ppu.begin_line();
        ppu
    }

    /// The reset button: line 0 and field 0 (fullsnes, "SNES Timing H/V Events"), with
    /// forced blank on and SETINI 0 (fullsnes, "SNES I/O Map"). Everything else stays. Call
    /// [`catch_up`](Self::catch_up) first. The picture is not finished, but for the line that
    /// is being drawn, so that an interlaced one later never has half of a line.
    pub fn reset(&mut self) {
        self.draw(END_OF_LINE);
        let hardware = &mut self.hardware;
        hardware.regs.inidisp |= 0x80;
        hardware.regs.setini = 0;
        hardware.line = 0;
        hardware.field = 0;
        hardware.field_before = 0;
        hardware.vblank = false;
        hardware.oam_reload = None;
        self.draws = self.draws_next;
        self.begin_line();
    }

    /// Read-only view of the 32K 16-bit words of PPU VRAM.
    #[must_use]
    pub fn vram_words(&self) -> &[u16; VRAM_WORDS] {
        &self.hardware.vram.words
    }

    /// Read-only view of the 256 15-bit RGB555 colors in CGRAM.
    #[must_use]
    pub fn cgram_colours(&self) -> &[u16; 256] {
        &self.hardware.cgram.colours
    }

    /// Whether frames have a picture, from the next one on. Without one, nothing is drawn,
    /// and [`picture`](Self::picture) stays as it is. Everything that a program can see is
    /// the same: see [`hardware`](Self::hardware).
    pub fn set_picture(&mut self, on: bool) {
        self.draws_next = on;
    }

    /// See [`Painter::halve`](crate::Painter::halve).
    pub fn halve(&mut self, on: bool) {
        self.halves = on;
    }

    /// Leaves out the picture of this frame too, before anything of it is drawn.
    pub fn skip_picture(&mut self) {
        self.draws = false;
    }

    /// For tests: draws dot by dot, looks for objects one by one, and catches up at each
    /// access. The result is the same, and it takes much longer.
    pub fn set_exact(&mut self, on: bool) {
        self.forget();
        self.exact = on;
    }

    /// Takes the state of another PPU, without using new memory: the hardware, the
    /// picture, and whether this frame has one. The switches stay. So does what this one
    /// found ahead, as it is only used where it fits the new state.
    pub fn load(&mut self, other: &Ppu) {
        self.hardware.load(&other.hardware);
        self.canvas.load(&other.canvas);
        self.forget();
        self.draws = other.draws;
    }

    /// Forgets what was found ahead and does not remember all that it was made from.
    fn forget(&mut self) {
        self.kept.all_changed();
        self.lines.oam_changed();
        self.unchanged.forget_from(1);
    }

    // Frames.

    /// Starts a frame, with the other field, at line 0 and clock 0. The PPU catches up with
    /// the rest of the last one. The console starts in a frame, so the first call after
    /// [`new`](Self::new) or [`reset`](Self::reset) is for the second frame.
    pub fn start_frame(&mut self) {
        self.advance(VBLANK_LINES[1]);
        self.reload_oam_address(Beam::new(VBLANK_LINES[1], END_OF_LINE));
        let hardware = &mut self.hardware;
        hardware.line = 0;
        hardware.vblank = false;
        hardware.field_before = hardware.field;
        hardware.field ^= 1;
        // fullsnes, "SNES PPU Timers and Status".
        if !hardware.regs.forced_blank() {
            hardware.search.range_over = false;
            hardware.search.time_over = false;
        }
        self.draws = self.draws_next;
        self.begin_line();
    }

    /// The line at which V-blank begins: 225, or 240 with overscan. No catching up is
    /// needed for this. It is as SETINI is now, and only its value at the start of a line
    /// counts: **V-blank begins with the first line that is not before this one,** and
    /// ends with the frame. It does not end if SETINI changes.
    pub fn vblank_line(&self) -> u16 {
        VBLANK_LINES[usize::from(self.is_overscan())]
    }

    /// The number of lines in this frame: 262, or 312 with PAL, and one more in field 0 of
    /// an interlaced picture (SNESdev Wiki, "Timing"). This is as SETINI is now (a guess).
    pub fn frame_lines(&self) -> u16 {
        let extra = self.interlace() && self.hardware.field == 0;
        self.hardware.region.lines() + u16::from(extra)
    }

    /// The number of clocks in a line: 1364, but 1360 in line 240 of field 1 with NTSC and
    /// no interlace, and 1368 in line 311 of field 1 with PAL and interlace (SNESdev Wiki,
    /// "Timing"). This is as SETINI is now (a guess).
    pub fn line_clocks(&self, line: u16) -> u16 {
        match (self.hardware.region, self.interlace(), self.hardware.field, line) {
            (Region::Ntsc, false, 1, 240) => 1360,
            (Region::Pal, true, 1, 311) => 1368,
            _ => 1364,
        }
    }

    /// Whether the picture has 239 lines, as SETINI is now.
    pub fn is_overscan(&self) -> bool {
        self.hardware.regs.overscan()
    }

    /// Whether the picture is interlaced, as SETINI is now.
    pub fn interlace(&self) -> bool {
        self.hardware.regs.interlace()
    }

    /// The line that the PPU has caught up to.
    pub fn line(&self) -> u16 {
        self.hardware.line
    }

    /// Whether it has caught up to V-blank.
    pub fn in_vblank(&self) -> bool {
        self.hardware.vblank
    }

    /// The field, 0 or 1. It changes with each frame.
    pub fn field(&self) -> u16 {
        self.hardware.field
    }

    /// Whether the screen is off (INIDISP bit 7).
    pub fn forced_blank(&self) -> bool {
        self.hardware.regs.forced_blank()
    }

    /// The last finished picture. It is finished when the PPU catches up to the first line
    /// of V-blank or later. It has to be used before line 1 of the next frame, as its rows
    /// are then drawn again.
    pub fn picture(&self) -> Picture<'_> {
        self.canvas.buffer.picture()
    }

    /// Uses other memory as VRAM, and returns what it had.
    pub fn move_vram(&mut self, to: Box<VramWords>) -> Box<VramWords> {
        self.hardware.vram.move_to(to)
    }


    /// See [`Painter::leave_rows_out`](crate::Painter::leave_rows_out).
    pub fn leave_rows_out(&mut self) {
        self.whole_pictures = false;
    }

    /// See [`Painter::is_whole`](crate::Painter::is_whole).
    pub fn is_whole(&self) -> bool {
        self.canvas.buffer.is_whole()
    }

    /// See [`Painter::finished_rows`](crate::Painter::finished_rows).
    pub fn finished_rows(&mut self, rows: Range<usize>) -> Option<&[kameno_pie::Pixels]> {
        if !self.is_finished(&rows) {
            return None;
        }
        if self.recent.is_past(rows.clone()) {
            return self.canvas.buffer.plain_rows(rows);
        }
        for row in rows.clone() {
            self.recent.copy(row as u16, &self.canvas.buffer);
        }
        self.recent.rows(rows)
    }

    /// See [`Painter::is_finished`](crate::Painter::is_finished).
    pub fn is_finished(&self, rows: &Range<usize>) -> bool {
        // Row 0 is line 1.
        self.hardware.vblank || rows.end < usize::from(self.hardware.line)
    }

    /// See [`Painter::mark`](crate::Painter::mark).
    pub fn mark(&self, rows: Range<usize>) -> Option<NonZeroU64> {
        self.unchanged.mark(rows)
    }

    /// The state without the picture. See [`Hardware`].
    pub fn hardware(&self) -> &Hardware {
        &self.hardware
    }

    // Catching up.

    /// Does everything that comes before `at`, in this frame. That can be many lines.
    ///
    /// Reads and writes catch up by themselves, so this is only for using the
    /// [`picture`](Self::picture), and for comparing states.
    pub fn catch_up(&mut self, at: Beam) {
        self.advance(at.line);
        self.reload_oam_address(at);
        self.look_for_objects(at.clock);
        self.draw(at.clock);
    }

    /// Finishes the lines before `line`.
    fn advance(&mut self, line: u16) {
        // A moment before that happens only if the core has the frame wrong.
        debug_assert!(
            line >= self.hardware.line || self.hardware.vblank,
            "line {line} is before line {}",
            self.hardware.line
        );
        while self.hardware.line < line && !self.hardware.vblank {
            self.look_for_objects(END_OF_LINE);
            self.draw(END_OF_LINE);
            self.hardware.line += 1;
            let line = self.hardware.line;
            if line >= self.vblank_line() {
                self.hardware.vblank = true;
                self.hardware.oam_reload = Some(line);
                if self.draws {
                    self.canvas.buffer.finish(line - 1, self.hardware.field);
                    // Rows that were not drawn can be black now.
                    self.unchanged.forget_from(line);
                }
            }
            self.begin_line();
        }
        // Nothing else happens in V-blank.
        self.hardware.line = self.hardware.line.max(line);
    }

    /// Whether this line is in the picture.
    fn shown(&self) -> bool {
        self.hardware.line > 0 && !self.hardware.vblank
    }

    fn begin_line(&mut self) {
        let shown = self.shown();
        self.canvas.drawn = 0;
        self.canvas.previous = Previous::default();
        let vblank_line = self.vblank_line();
        let hardware = &mut self.hardware;
        let line = hardware.line;

        let mosaic = &mut hardware.mosaic;
        mosaic.row += 1;
        if !shown || line == 1 || mosaic.row >= mosaic.height {
            mosaic.row = 0;
            mosaic.height = u16::from(hardware.regs.mosaic >> 4) + 1;
        }

        if self.draws {
            if line == 1 {
                self.canvas.buffer.begin(hardware.regs.interlace());
                self.recent.forget();
                if hardware.regs.interlace() {
                    self.unchanged.forget_from(1);
                }
            }
            if shown {
                let Hardware { search, oam, regs, vram, field, .. } = hardware;
                self.canvas.objects.draw(search, (line, *field), oam, regs, &vram.words, self.kept.ready());
            } else {
                self.canvas.objects.clear();
            }
        } else if shown && !hardware.search.time_over {
            // Only the flag matters.
            let Hardware { search, oam, regs, .. } = hardware;
            if self.exact || search.can_be_too_many_tiles(regs) {
                search.fetch_tiles(oam, regs, |_, _, _| {});
            }
        }

        // The last line of the picture does not look for objects, as they would be for a
        // line that is not shown (a guess).
        let looks = !hardware.vblank && line + 1 < vblank_line && (self.draws || self.exact || self.reads_flags);
        hardware.search.begin(looks.then(|| hardware.oam.first_object(line)));
    }

    /// Loads the OAM address again if its time has come, unless the screen is off.
    fn reload_oam_address(&mut self, at: Beam) {
        let hardware = &mut self.hardware;
        let due = |line: u16| at.line > line || at.clock >= OAM_RELOAD_CLOCK;
        if hardware.oam_reload.is_some_and(due) {
            hardware.oam_reload = None;
            if !hardware.regs.forced_blank() {
                hardware.oam.reload();
            }
        }
    }

    fn look_for_objects(&mut self, clock: u16) {
        let Hardware { search, line, oam, regs, .. } = &mut self.hardware;
        let lines = (!self.exact).then_some(&mut self.lines);
        search.run(clock, *line, oam, regs, lines);
    }

    /// Draws the pixels of the line that begin before `clock`.
    fn draw(&mut self, clock: u16) {
        let end = pixels_begun(clock);
        if !self.draws || !self.shown() || end <= self.canvas.drawn {
            return;
        }
        let Hardware { regs, vram, cgram, line, field, mosaic, .. } = &self.hardware;
        let Canvas { drawn, previous, objects, buffer } = &mut self.canvas;
        let scene = Scene {
            regs,
            vram: &vram.words,
            colours: &cgram.colours,
            objects,
            line: *line,
            field: *field,
            mosaic_row: mosaic.row,
        };
        let row = *line - 1;
        let whole = *drawn == 0 && end == WIDTH;
        let hires = draw::is_hires(regs);
        let same = whole && !self.exact && self.unchanged.is_same(&scene);
        if self.exact {
            for x in *drawn..end {
                let (colours, hires) = exact::draw(&scene, x, previous);
                let count = 1 + usize::from(hires);
                buffer.put(row, *field, x..x + 1, &colours[..count], hires);
            }
        } else if same && buffer.is_as_drawn(row, hires) {
            // Nothing to do.
        } else if self.halves
            && row % 2 == 1
            && whole
            && !same
            && !hires
            && !self.whole_pictures
            && buffer.is_plain()
            && !buffer.interlaced()
            && self.recent.copy_above(row)
        {
            buffer.leave_out(row);
            self.unchanged.copied(&scene);
        } else if whole && !hires && !buffer.interlaced() {
            let target = self.recent.row_mut(row);
            let pages = draw::draw_into(&scene, 0..WIDTH, previous, &mut self.kept, flat_slice_mut(target));
            // Most lines of a game that moves are different each time, and memory is slow. One that was the
            // same this time can be it again.
            if same || self.whole_pictures || !buffer.is_plain() {
                buffer.put(row, *field, 0..WIDTH, flat_slice(target), false);
            } else {
                buffer.leave_out(row);
            }
            if !same {
                self.unchanged.drawn(&scene, pages);
            }
        } else {
            buffer.expect(row + 1);
            let pages = if let Some(target) = buffer.target_mut(row, *field, *drawn..end, hires) {
                draw::draw_into(&scene, *drawn..end, previous, &mut self.kept, target)
            } else {
                let mut scratch = [0u16; WIDTH];
                let pages = draw::draw_into(
                    &scene,
                    *drawn..end,
                    previous,
                    &mut self.kept,
                    &mut scratch[..end - *drawn],
                );
                buffer.put(row, *field, *drawn..end, &scratch, hires);
                pages
            };
            if whole && !buffer.interlaced() {
                self.unchanged.drawn(&scene, pages);
            } else {
                self.unchanged.forget(&scene);
            }
        }
        *drawn = end;
        if end == WIDTH {
            // Nothing is left that needs it.
            *previous = Previous::default();
        }
    }

    // What a change has to wait for. Each of these does nothing when everything before
    // `at` is the same with the change, and can then be done after it.

    /// Catches up before a change of the picture only: colours, layers and VRAM.
    ///
    /// The rest of the frame is black with the screen off, and it is not in the picture
    /// in V-blank.
    fn before_pixels_change(&mut self, at: Beam) {
        if self.draws && !self.hardware.vblank && !self.forced_blank() {
            self.advance(at.line);
            self.draw(at.clock);
        }
    }

    /// Catches up before a change of what decides which objects are found. With the screen
    /// off, none are.
    fn before_objects_change(&mut self, at: Beam) {
        if !self.hardware.vblank && !self.forced_blank() {
            self.advance(at.line);
            self.look_for_objects(at.clock);
        }
    }

    /// Catches up before an access that uses the OAM address. Each line starts its search
    /// with it, and V-blank loads it again, also with the screen off.
    fn before_oam_access(&mut self, at: Beam) {
        self.advance(at.line);
        self.reload_oam_address(at);
    }

    // Registers.

    /// Writes a register: $2100 + `reg`, up to $2133. Others do nothing. `at` is when the
    /// value takes effect. It is in this frame, and not before an earlier access. A pixel
    /// that begins at that clock or later has the new value.
    ///
    /// All registers act on the pixel that comes out at that moment (a guess for
    /// backgrounds: the PPU fetches their tiles two to three tiles earlier). Objects are
    /// the exception: they are looked for and fetched before their line.
    #[inline]
    pub fn write(&mut self, reg: u8, value: u8, at: Beam) {
        if !self.draws && !self.exact && matches!(reg, 0x1B..=0x1E) {
            return self.hardware.regs.write_matrix(reg, value, &mut self.hardware.latches);
        }
        if self.exact || !self.hardware.regs.write_same(reg, value, &mut self.hardware.latches) {
            self.write_other(reg, value, at);
        }
    }

    #[inline(never)]
    fn write_other(&mut self, reg: u8, value: u8, at: Beam) {
        if self.exact {
            self.catch_up(at);
        }
        match reg {
            0x00 => self.write_inidisp(value, at),
            0x02 | 0x03 => {
                self.before_oam_access(at);
                self.hardware.oam.write_address(reg == 0x03, value);
            }
            // Writing during the picture uses the same address as always (a guess. It is
            // another one on a real console, and which one is not documented).
            0x04 => {
                self.before_oam_access(at);
                self.before_objects_change(at);
                self.hardware.oam.write(value);
                self.lines.oam_changed();
            }
            0x15 => self.hardware.vram.mode = value,
            0x16 | 0x17 => {
                let locked = self.vram_locked(at);
                self.hardware.vram.write_address(reg == 0x17, value, locked);
            }
            0x18 | 0x19 => {
                let locked = self.vram_locked(at);
                if !locked && self.hardware.vram.would_change(reg == 0x19, value) {
                    self.before_pixels_change(at);
                    self.kept.word_changed(self.hardware.vram.remapped());
                    self.unchanged.vram_changed(self.hardware.vram.remapped());
                }
                self.hardware.vram.write(reg == 0x19, value, locked);
            }
            0x21 => self.hardware.cgram.write_address(value),
            // This uses the same address during the picture too (the same guess).
            0x22 => {
                if self.hardware.cgram.would_change(value) {
                    self.before_pixels_change(at);
                    self.kept.colour_changed(self.hardware.cgram.address());
                    self.unchanged.colours_changed();
                }
                self.hardware.cgram.write(value);
            }
            0x01 | 0x05..=0x14 | 0x1A..=0x20 | 0x23..=0x33 => self.write_picture(reg, value, at),
            _ => {}
        }
    }

    /// Writes what a DMA sends in one line: a byte at the end of each 8 clocks from `at` on. `unit` is
    /// which ports after the first one take turns, and `before` how many bytes of it were already sent.
    pub fn write_block(&mut self, port: u8, unit: u8, before: usize, bytes: &[u8], at: Beam) {
        let (size, offsets) = UNITS[usize::from(unit & 7)];
        let ports = offsets.map(|offset| port.wrapping_add(offset));
        if ports.iter().all(|port| matches!(port, 0x18 | 0x19)) && !self.exact && !self.vram_locked(at) {
            // The picture is finished, or black, and so the writes do not have to be in turn with it.
            self.before_pixels_change(at);
            let Self { hardware, unchanged, kept, .. } = self;
            let mut change = |address| {
                kept.word_changed(address);
                unchanged.vram_changed(address);
            };
            if ports == [0x18, 0x19, 0x18, 0x19] && hardware.vram.is_simple() {
                // The rest of a word first.
                let (rest, bytes) = bytes.split_at((before % 2).min(bytes.len()));
                if let &[value] = rest {
                    if hardware.vram.would_change(true, value) {
                        change(hardware.vram.remapped());
                    }
                    hardware.vram.write(true, value, false);
                }
                hardware.vram.write_words(bytes, &mut change);
            } else {
                for (n, &value) in (before..).zip(bytes) {
                    let high = ports[n % size] == 0x19;
                    if hardware.vram.would_change(high, value) {
                        change(hardware.vram.remapped());
                    }
                    hardware.vram.write(high, value, false);
                }
            }
            return;
        }
        if matches!(ports, [0x04, 0x04, 0x04, 0x04] | [0x22, 0x22, 0x22, 0x22]) && !self.exact {
            self.before_oam_access(at);
            // Then no time matters: neither that of a pixel nor that at which OAM's address is loaded again.
            if self.hardware.oam_reload.is_none() && (self.hardware.vblank || self.forced_blank()) {
                if port == 0x22 {
                    let cgram = &mut self.hardware.cgram;
                    let changed = bytes.iter().fold(false, |changed, &value| {
                        let changes = cgram.would_change(value);
                        cgram.write(value);
                        changed | changes
                    });
                    if changed {
                        self.kept.colours_changed();
                        self.unchanged.colours_changed();
                    }
                } else if self.hardware.oam.write_all(bytes) {
                    self.lines.oam_changed();
                }
                return;
            }
        }
        for ((n, &value), clock) in (before..).zip(bytes).zip((at.clock + 8..).step_by(8)) {
            self.write(ports[n % size], value, Beam::new(at.line, clock));
        }
    }

    /// Writes to VRAM's ports while the picture is off or finished, if that is simple now. False if nothing was done.
    #[inline(always)]
    pub fn write_vram(&mut self, write: VramWrite, at: Beam) -> bool {
        if self.exact || self.vram_locked(at) || !self.hardware.vram.is_simple() {
            return false;
        }
        if let Some(address) = self.hardware.vram.write_simple(write) {
            self.kept.word_changed(address);
            self.unchanged.vram_changed(address);
        }
        true
    }

    fn write_picture(&mut self, reg: u8, value: u8, at: Beam) {
        let Some(change) = self.hardware.regs.prepare_write(reg, value, &mut self.hardware.latches)
        else {
            return;
        };
        match reg {
            0x01 => self.before_objects_change(at),
            // Lines look at these when they start, also with the screen off.
            0x06 | 0x33 => {
                self.advance(at.line);
                self.look_for_objects(at.clock);
                self.draw(at.clock);
            }
            // Programs use the matrix to multiply in other modes.
            0x1A..=0x20 if self.hardware.regs.mode() != 7 => {}
            _ => self.before_pixels_change(at),
        }
        self.hardware.regs.apply(change);
    }

    /// The OAM address is loaded again when the screen is turned on, and by any write in
    /// the first line of V-blank with the screen off.
    ///
    /// The documents differ. Super Famicom Development Wiki, "Sprites" and "Timing" have
    /// the first rule, its "Registers" has the second, and fullsnes has the first, but for
    /// that line only. Doing both is a guess.
    fn write_inidisp(&mut self, value: u8, at: Beam) {
        let changed = value ^ self.hardware.regs.inidisp;
        let was_off = self.forced_blank();
        let turned_on = was_off && value & 0x80 == 0;
        if changed & 0x80 != 0 {
            self.catch_up(at);
        } else if changed & 0x0F != 0 {
            self.before_pixels_change(at);
        }
        if turned_on || (was_off && at.line == self.vblank_line()) {
            self.before_oam_access(at);
            if turned_on || self.hardware.vblank {
                self.hardware.oam.reload();
            }
        }
        self.hardware.regs.inidisp = value;
    }

    /// Reads a register: $2100 + `reg`, up to $213F. `at` is when it is read, as for
    /// [`write`](Self::write). `cpu_open_bus` is what the CPU reads where nothing answers:
    /// the last value on its bus.
    ///
    /// Open bus: SNESdev Wiki, "Open bus", and fullsnes, "SNES Unpredictable Things".
    pub fn read(&mut self, reg: u8, at: Beam, cpu_open_bus: u8) -> u8 {
        if self.exact {
            self.catch_up(at);
        }
        match reg {
            0x34..=0x36 => {
                let value = self.product(at).to_le_bytes()[usize::from(reg - 0x34)];
                self.on_bus(0, value)
            }
            0x37 => {
                if self.hardware.counters.pin {
                    self.latch_counters(at);
                }
                cpu_open_bus
            }
            0x38 => {
                self.before_oam_access(at);
                let value = self.hardware.oam.read();
                self.on_bus(0, value)
            }
            0x39 | 0x3A => {
                let locked = self.vram_locked(at);
                let value = self.hardware.vram.read(reg == 0x3A, locked);
                self.on_bus(0, value)
            }
            0x3B => {
                let value = self.hardware.cgram.read(self.hardware.open_bus[1]);
                self.on_bus(1, value)
            }
            0x3C | 0x3D => self.read_counter(reg == 0x3D),
            0x3E => self.read_stat77(at),
            0x3F => self.read_stat78(at),
            // Write-only registers of PPU1 that have its open bus.
            0x00..=0x2F if matches!(reg & 0x0F, 4..=6 | 8..=10) => self.hardware.open_bus[0],
            _ => cpu_open_bus,
        }
    }

    /// Puts a value on the bus of PPU1 (0) or PPU2 (1), where it stays.
    fn on_bus(&mut self, chip: usize, value: u8) -> u8 {
        self.hardware.open_bus[chip] = value;
        value
    }

    /// Whether the multiplier's result only changes with its registers.
    pub fn is_product_still(&self) -> bool {
        self.hardware.regs.mode() != 7 || self.forced_blank()
    }

    /// MPY: M7A times the last byte that was written to M7B, or what mode 7 has there
    /// while it draws.
    fn product(&mut self, at: Beam) -> u32 {
        if self.hardware.regs.mode() == 7 && !self.forced_blank() {
            self.advance(at.line);
            if !self.hardware.vblank {
                let short_line = self.short_line(at.line);
                let Hardware { regs, mosaic, .. } = &self.hardware;
                return mode7::multiplier(regs, at, short_line, mosaic.row);
            }
        }
        let [a, b, ..] = self.hardware.regs.matrix;
        (i32::from(a) * i32::from(b >> 8)).cast_unsigned() & 0xFF_FFFF
    }

    fn read_counter(&mut self, vertical: bool) -> u8 {
        let open_bus = self.hardware.open_bus[1];
        let counters = &mut self.hardware.counters;
        let (counter, second) = if vertical {
            (counters.v, &mut counters.second_v)
        } else {
            (counters.h, &mut counters.second_h)
        };
        let [low, high] = counter.to_le_bytes();
        let value = if *second { high | (open_bus & 0xFE) } else { low };
        *second = !*second;
        self.on_bus(1, value)
    }

    /// The flags do not change back within a frame, so there is nothing to catch up with
    /// once both are set.
    fn read_stat77(&mut self, at: Beam) -> u8 {
        self.reads_flags = true;
        let Search { range_over, time_over, .. } = self.hardware.search;
        if !(range_over && time_over) {
            self.advance(at.line);
            self.look_for_objects(at.clock);
        }
        let Search { range_over, time_over, .. } = self.hardware.search;
        let flags = (u8::from(time_over) << 7) | (u8::from(range_over) << 6);
        self.on_bus(0, flags | (self.hardware.open_bus[0] & 0x10) | PPU1_VERSION)
    }

    /// This also clears the latch flag, and starts both counters with their first byte.
    /// The flag is not cleared while the latch pin is low (Super Famicom Development Wiki,
    /// "Registers").
    fn read_stat78(&mut self, at: Beam) -> u8 {
        let hardware = &mut self.hardware;
        let changed = at.line > 0 || at.clock >= FIELD_CLOCK;
        let field = if changed { hardware.field } else { hardware.field_before };
        let value = ((field as u8) << 7)
            | (u8::from(hardware.counters.latched) << 6)
            | (hardware.open_bus[1] & 0x20)
            | (u8::from(hardware.region == Region::Pal) << 4)
            | PPU2_VERSION;
        hardware.counters.second_h = false;
        hardware.counters.second_v = false;
        hardware.counters.latched &= !hardware.counters.pin;
        self.on_bus(1, value)
    }

    /// Sets the level of the latch pin, which starts high. It is low while bit 7 of WRIO
    /// ($4201) is 0, or a device in port 2 pulls its I/O line low. When it goes low, the
    /// counters are latched as they are at `at`. While it is low, $2137 does not latch.
    ///
    /// For a write to $4201, the counters are one dot further than for a read of $2137 in
    /// the same cycle (Super Famicom Development Wiki, "Timing"). The core adds this.
    pub fn set_latch_pin(&mut self, high: bool, at: Beam) {
        if self.hardware.counters.pin && !high {
            self.latch_counters(at);
        }
        self.hardware.counters.pin = high;
    }

    /// Latches the counters, even if they were latched before and not read. This is how
    /// fullsnes and Super Famicom Development Wiki describe it. SNESdev Wiki, "PPU
    /// registers" says that they are kept until STAT78 is read, and that this has not been
    /// confirmed.
    fn latch_counters(&mut self, at: Beam) {
        let h = at.dot(self.short_line(at.line));
        let counters = &mut self.hardware.counters;
        counters.h = h;
        counters.v = at.line;
        counters.latched = true;
    }

    fn short_line(&self, line: u16) -> bool {
        self.line_clocks(line) < 1364
    }

    /// Whether the PPU is using VRAM. SETINI's overscan bit counts as it is now, even if
    /// V-blank has begun (Super Famicom Development Wiki, "Registers", $2133).
    fn vram_locked(&self, at: Beam) -> bool {
        !self.forced_blank() && at.line < self.vblank_line()
    }

    // For debuggers and tests.

    /// VRAM's 32K words.
    pub fn vram(&self) -> &[u16; VRAM_WORDS] {
        &self.hardware.vram.words
    }

    /// CGRAM's 256 colours.
    pub fn cgram(&self) -> &[u16; 256] {
        &self.hardware.cgram.colours
    }

    /// OAM's 544 bytes.
    pub fn oam(&self) -> &[u8; 544] {
        &self.hardware.oam.bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers that look random, and are the same each time (xorshift).
    struct Random(u64);

    impl Random {
        fn below(&mut self, limit: u16) -> u16 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            ((self.0 >> 32) % u64::from(limit)) as u16
        }

        fn byte(&mut self) -> u8 {
            self.below(256) as u8
        }
    }

    /// Whether a DMA in one call leaves the memories as one with a call for each byte.
    #[test]
    fn blocks_do_the_same_as_bytes() {
        let mut random = Random(0x1234_5678_9ABC_DEF1);
        for _ in 0..2_000 {
            let mut blocks = Ppu::new(Region::Ntsc);
            let picture = random.below(2) == 0;
            let start = Beam::new(if picture { 20 } else { 224 }, 0);
            blocks.write(0x00, if random.below(2) == 0 { 0x80 } else { 0x0F }, Beam::new(0, 0));
            blocks.catch_up(start);
            for (reg, values) in [(0x02, 1), (0x03, 1), (0x21, 1), (0x04, 3), (0x22, 3)] {
                for _ in 0..random.below(values + 1) {
                    blocks.write(reg, random.byte(), start);
                }
            }
            let mut bytes = blocks.clone();
            let mut at = start;
            for _ in 0..4 {
                let port = if random.below(3) == 0 { 0x22 } else { 0x04 };
                let bits = if random.below(2) == 0 { 0xFF } else { 0 };
                let values: Vec<u8> = (0..random.below(160)).map(|_| random.byte() & bits).collect();
                blocks.write_block(port, 0, 0, &values, at);
                for (&value, clock) in values.iter().zip((at.clock + 8..).step_by(8)) {
                    bytes.write(port, value, Beam::new(at.line, clock));
                }
                at = Beam::new(at.line + 1, random.below(60));
            }
            for ppu in [&mut blocks, &mut bytes] {
                ppu.catch_up(at);
            }
            assert_eq!(format!("{:?}", blocks.hardware.oam), format!("{:?}", bytes.hardware.oam));
            assert_eq!(format!("{:?}", blocks.hardware.cgram), format!("{:?}", bytes.hardware.cgram));
        }
    }

    /// The same accesses for a PPU that keeps lines and one that draws each dot.
    struct Both([Ppu; 2]);

    impl Both {
        fn write(&mut self, reg: u8, value: u8, at: Beam) {
            for ppu in &mut self.0 {
                ppu.write(reg, value, at);
            }
        }

        fn write_all(&mut self, reg: u8, values: &[u8], at: Beam) {
            for &value in values {
                self.write(reg, value, at);
            }
        }

        fn vram(&mut self, random: &mut Random, count: u16, at: Beam) {
            let display = self.0[0].hardware.regs.inidisp;
            self.write(0x00, 0x80, at);
            for _ in 0..count {
                self.write(0x16, random.byte(), at);
                self.write(0x17, random.byte(), at);
                self.write(0x18, random.byte() & random.byte(), at);
                self.write(0x19, random.byte() & random.byte(), at);
            }
            self.write(0x00, display, at);
        }

        fn object(&mut self, random: &mut Random, number: u8, at: Beam) {
            self.write_all(0x02, &[number * 2], at);
            self.write_all(0x03, &[0], at);
            self.write_all(0x04, &[random.byte(), random.byte()], at);
            self.write_all(0x04, &[random.byte(), random.byte()], at);
        }

        /// One change, of anything.
        fn change(&mut self, random: &mut Random, at: Beam) {
            match random.below(24) {
                0..=2 => self.vram(random, 1, at),
                3..=5 => {
                    let colour = [random.byte(), random.byte()];
                    self.write(0x21, random.byte() & 0x1F, at);
                    self.write_all(0x22, &colour, at);
                }
                6..=8 => {
                    let number = random.byte() & 0x1F;
                    self.object(random, number, at);
                }
                9 => self.write(0x00, [0x80, 0x08, 0x0F, 0x0F][random.below(4) as usize], at),
                10 => self.write(0x33, random.byte() & 0x4F, at),
                11 => self.write(0x05, random.byte(), at),
                _ => {
                    let reg = 0x06 + random.below(0x2D) as u8;
                    // Not the memories.
                    if !matches!(reg, 0x15..=0x19 | 0x21 | 0x22) {
                        let value = random.byte();
                        self.write_all(reg, &[value, value & 3], at);
                    }
                }
            }
        }
    }

    /// The rows of the picture, without what follows them.
    fn rows(ppu: &Ppu) -> Vec<&[u16]> {
        let Picture { pixels, width, stride, .. } = ppu.picture();
        pixels.chunks(stride).map(|row| &row[..width]).collect()
    }

    #[test]
    fn lines_that_stay_as_they_are_would_be_drawn_the_same() {
        let mut random = Random(0x1357_9BDF_2468_ACE1);
        let mut whole = [0; 8];
        let mut drawn = [0; 8];
        let (mut interlaced, mut hires, mut overscan) = (0, 0, 0);
        for run in 0..32 {
            let mode = run % 8;
            let region = [Region::Ntsc, Region::Pal][run / 8 % 2];
            let mut both = Both([Ppu::new(region), Ppu::new(region)]);
            both.0[1].set_exact(true);
            // Otherwise the flags are left out in pictures that are not drawn.
            both.0.iter_mut().for_each(|ppu| ppu.reads_flags = true);
            // Another one, which has lines of other pictures.
            let mut spare = Ppu::new(region);
            spare.reads_flags = true;

            let start = Beam::new(0, 0);
            both.write(0x15, 0x80, start);
            both.vram(&mut random, 20_000, start);
            for number in 0..=255 {
                let colour = [random.byte(), random.byte()];
                both.write(0x21, number, start);
                both.write_all(0x22, &colour, start);
            }
            for number in 0..64 {
                both.object(&mut random, number, start);
            }
            for reg in (0x01..0x33).filter(|reg| !matches!(reg, 0x02..=0x06 | 0x15..=0x19)) {
                let value = random.byte();
                both.write_all(reg, &[value, value & 3], start);
            }
            both.write(0x05, mode as u8 | (random.byte() & 0xF8), start);
            both.write(0x06, random.byte() & [0, 0xFF][random.below(2) as usize], start);
            both.write(0x2C, random.byte() | random.byte(), start);
            both.write(0x33, [0, 0, 1, 4, 8, 0x40][random.below(6) as usize], start);
            both.write(0x00, 0x0F, start);

            let registers = both.0[0].hardware.regs;
            for frame in 0..24 {
                if frame > 0 {
                    both.0.iter_mut().for_each(Ppu::start_frame);
                }
                // Some frames begin with the first registers again.
                if random.below(4) == 0 {
                    for ppu in &mut both.0 {
                        ppu.catch_up(Beam::new(0, 1));
                        ppu.hardware.regs = registers;
                    }
                }
                // Half of them are between two lines.
                let mut moments = [(); 4].map(|_| {
                    let clocks = [1 + random.below(1300), 1200];
                    (random.below(250), clocks[random.below(2) as usize])
                });
                moments.sort_unstable();
                let changes = random.below(5) as usize;
                for &(line, clock) in &moments[..changes] {
                    let at = Beam::new(line, clock);
                    match random.below(24) {
                        0 => {
                            let on = random.below(3) != 0;
                            both.0.iter_mut().for_each(|ppu| ppu.set_picture(on));
                        }
                        1 => {
                            spare.load(&both.0[0]);
                            core::mem::swap(&mut spare, &mut both.0[0]);
                            let draws = both.0[1].draws_next;
                            both.0[0].set_picture(draws);
                        }
                        3 => {
                            // The exact way for a piece, in between.
                            let ppu = &mut both.0[0];
                            ppu.set_exact(true);
                            ppu.catch_up(at);
                            ppu.set_exact(false);
                        }
                        4 if frame % 8 == 0 && line < 200 => {
                            for ppu in &mut both.0 {
                                ppu.catch_up(at);
                                ppu.reset();
                                ppu.write(0x00, 0x0F, Beam::new(1, 0));
                            }
                            break;
                        }
                        _ => both.change(&mut random, at),
                    }
                }

                let before = both.0[0].unchanged.drawn_lines();
                let end = Beam::new(region.lines() - 1, 1300);
                both.0.iter_mut().for_each(|ppu| ppu.catch_up(end));
                let [kept, exact] = &both.0;
                assert!(kept.hardware == exact.hardware, "run {run}, frame {frame}");
                assert!(rows(kept) == rows(exact), "run {run}, frame {frame}");
                assert!(kept == exact, "run {run}, frame {frame}");
                if changes == 0 && kept.draws && !kept.canvas.buffer.interlaced() {
                    whole[mode] += 224;
                    drawn[mode] += kept.unchanged.drawn_lines() - before;
                }
                interlaced += usize::from(kept.picture().interlaced);
                hires += usize::from(kept.picture().width == 2 * WIDTH);
                overscan += usize::from(kept.picture().height.is_multiple_of(239));
            }
        }
        // Many lines were not drawn.
        println!("{drawn:?} of {whole:?}, {interlaced} {hires} {overscan}");
        assert!(drawn.iter().sum::<u64>() * 4 < whole.iter().sum::<u64>() * 3, "{drawn:?} of {whole:?}");
        assert!(interlaced > 50 && hires > 50 && overscan > 50);
    }
}
