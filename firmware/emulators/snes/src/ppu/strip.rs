/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Strips of tiles: what a layer's map has in one of its rows, which the 8 lines of the row
//! share.
//!
//! They are kept from one picture to the next, as few change: a line only looks at the map where no line of
//! the same strip did since then.

use alloc::{vec, vec::Vec};
use core::ops::Range;

use crate::ppu::background::{COLUMN_OFFSETS, is_large, map_address, offsets, shared_by_tile, tile_address};
use crate::ppu::beam::WIDTH;
use crate::ppu::priority::MODES;
use crate::ppu::scene::{MARGIN, Pixels, Scene, Shared, inside_mut};
use crate::ppu::tiles::{self, Ready};
use crate::ppu::unchanged::{ALL_PAGES, Pages, page_of};

/// What the tiles of a strip depend on. VRAM is the rest, see [`Strips::word_changed`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Source {
    /// The row, which counts 8 pixels, also if the map's tiles have 16.
    row: u16,
    bgmode: u8,
    map: u8,
    first_tiles: u8,
    direct: bool,
    shared: [u16; 2],
}

/// How many tiles can be seen in a line at most.
const MOST_TILES: usize = WIDTH / 8 + 1;

/// How many times 8 pixels a layer is wide at most: 64 tiles with 16 pixels. Narrower ones
/// repeat in it.
const COLUMNS: usize = 128;

/// How many strips a layer has at once. A picture shows less than half as many.
const STRIPS: usize = 64;

/// The columns, and the first ones again, so that all that a line shows is in one piece.
const ROOM: usize = COLUMNS + MOST_TILES;

/// One layer's strip.
#[derive(Clone, Debug)]
struct Strip {
    source: Source,
    /// A bit for each column whose pixels and `shared` are there.
    found: u128,
    /// A bit for each of these that has any pixels.
    solid: u128,
    /// The first column and how many of the last line, which are all found.
    seen: (usize, usize),
    /// Whether any of these has pixels.
    any: bool,
    /// What the tiles use of VRAM, without the map.
    tiles: Pages,
    /// The parts of the map that were looked at, or [`NO_PART`]. A wide map has a row in two.
    parts: [u16; 2],
    /// The bits that the pixels of each column share.
    shared: [u16; ROOM],
}

/// The words of a map's row, or half of one that is wide.
const PART_WORDS: usize = 32;

/// No part of VRAM.
const NO_PART: u16 = u16::MAX;

/// A bit for each [`PART_WORDS`] of VRAM, in the order of the pages.
type Parts = [u32; Pages::BITS as usize];

/// The 8 pixels of each column, for each line of a strip.
type Rows = [[u64; ROOM]; 8];

/// Columns next to each other in modes 2 and 4 that have the same offsets.
#[derive(Clone, Copy, Debug, Default)]
struct Run {
    first: u8,
    /// Without one, they have that of the layer.
    hofs: Option<u16>,
    vofs: Option<u16>,
}

/// What a layer's columns have for offsets.
#[derive(Clone, Debug)]
struct Runs {
    /// BGMODE, and where in BG3 the offsets come from. There is no such map as the first one.
    source: (u8, u8, u16, u16),
    runs: [Run; MOST_TILES],
    count: usize,
    /// As in a [`Strip`]: what they are from.
    parts: [u16; 4],
    pages: Pages,
}

impl Runs {
    const NONE: Self = Self {
        source: (0, 0, 0, 0),
        runs: [Run { first: 0, hofs: None, vofs: None }; MOST_TILES],
        count: 0,
        parts: [NO_PART; 4],
        pages: 0,
    };

    /// Finds them, if they are not the last ones.
    fn find(&mut self, scene: &Scene<'_>, layer: usize) {
        let regs = scene.regs;
        let source = (regs.bgmode, regs.bgsc[COLUMN_OFFSETS], regs.hofs[COLUMN_OFFSETS], regs.vofs[COLUMN_OFFSETS]);
        if self.count != 0 && self.source == source {
            return;
        }
        *self = Self { source, count: 1, ..Self::NONE };
        let mut last = (None, None);
        // The first column is never moved.
        for column in 1..MOST_TILES {
            let (found, places) = offsets(scene, layer, column - 1);
            if found != last {
                last = found;
                self.runs[self.count] = Run { first: column as u8, hofs: found.0, vofs: found.1 };
                self.count += 1;
            }
            for place in places {
                self.pages |= page_of(place);
                let part = (place / PART_WORDS) as u16;
                if !self.parts.contains(&part)
                    && let Some(free) = self.parts.iter_mut().find(|known| **known == NO_PART)
                {
                    *free = part;
                }
            }
        }
    }
}

/// Whether some of these parts of VRAM changed.
fn is_changed(parts: &[u16], changed: &Parts) -> bool {
    parts.iter().any(|&part| changed.get(usize::from(part / 32)).is_some_and(|bits| bits >> (part % 32) & 1 != 0))
}

/// The strips of all layers. They remember what they were made from, but for VRAM.
#[derive(Clone, Debug)]
pub struct Strips {
    /// [`STRIPS`] of each layer. There are none before the first is needed.
    strips: Vec<Strip>,
    rows: Vec<Rows>,
    /// What each uses of VRAM, with the map. This is at least what is needed for it.
    pages: [Pages; 4 * STRIPS],
    /// The pages that changed since these were last looked at.
    changed: Pages,
    /// Which parts of them.
    changed_parts: Parts,
    /// What the last line of each layer used.
    last: [Pages; 4],
    /// Of the first two layers. Others have no offsets.
    runs: Vec<Runs>,
    ready: Ready,
}

impl Strips {
    /// With nothing found.
    pub fn new() -> Self {
        Strips {
            strips: Vec::new(),
            rows: Vec::new(),
            pages: [0; _],
            changed: 0,
            changed_parts: [0; _],
            last: [0; 4],
            runs: Vec::new(),
            ready: Ready::new(),
        }
    }

    /// Has to be called for each word of VRAM that changes. Only drawing forgets the strips that used it, as
    /// VRAM mostly changes many times before it.
    #[inline]
    pub fn word_changed(&mut self, address: usize) {
        self.changed |= page_of(address);
        let part = address / PART_WORDS;
        self.changed_parts[part / 32] |= 1 << (part % 32);
        self.ready.changed(address);
    }

    /// The tiles that are put together.
    pub fn ready(&mut self) -> &mut Ready {
        &mut self.ready
    }

    /// Has to be called when more of VRAM changed.
    pub fn all_changed(&mut self) {
        self.changed = ALL_PAGES;
        self.changed_parts = [!0; _];
        self.ready.forget();
    }

    /// What the last line of a layer used of VRAM. It can be more than that.
    pub fn pages(&self, layer: usize) -> Pages {
        self.last[layer]
    }

    /// Puts a layer into `screen`, where the pixel that is nearer is kept. All pixels of the
    /// tiles in `range` are put there, so some can be outside.
    ///
    /// This is for modes without high resolution.
    /// `line` is the layer's, without its scroll.
    pub fn add(
        &mut self,
        scene: &Scene<'_>,
        shared: &Shared,
        layer: usize,
        line: u16,
        range: Range<usize>,
        screen: &mut Pixels,
    ) {
        if self.strips.is_empty() {
            self.strips = vec![Strip::NONE; 4 * STRIPS];
            self.rows = vec![[[0; ROOM]; 8]; 4 * STRIPS];
            self.runs = vec![Runs::NONE; 2];
        }
        let changed = core::mem::take(&mut self.changed);
        if changed != 0 {
            for (strip, pages) in self.strips.iter_mut().zip(&mut self.pages) {
                if *pages & changed != 0 && strip.used(changed, &self.changed_parts) {
                    strip.forget();
                    *pages = 0;
                }
            }
            for runs in &mut self.runs {
                if is_changed(&runs.parts, &self.changed_parts) {
                    runs.count = 0;
                }
            }
            self.changed_parts = [0; _];
        }
        if MODES[scene.regs.mode()].offset_per_tile {
            match MODES[scene.regs.mode()].words[layer] {
                1 => self.add_moved::<1>(scene, shared, layer, line, range, screen),
                2 => self.add_moved::<2>(scene, shared, layer, line, range, screen),
                _ => self.add_moved::<4>(scene, shared, layer, line, range, screen),
            }
            return;
        }
        let y = line + scene.regs.vofs[layer];
        let at = layer * STRIPS + usize::from(y >> 3) % STRIPS;
        let (strip, rows, pages, ready) = (&mut self.strips[at], &mut self.rows[at], &mut self.pages[at], &mut self.ready);
        match MODES[scene.regs.mode()].words[layer] {
            1 => strip.add::<1>(scene, shared, layer, y, range, screen, rows, pages, ready),
            2 => strip.add::<2>(scene, shared, layer, y, range, screen, rows, pages, ready),
            _ => strip.add::<4>(scene, shared, layer, y, range, screen, rows, pages, ready),
        }
        self.last[layer] = *pages;
        if self.strips[at].any {
            // The next line is mostly the one below, and is drawn much later. These are in slow memory.
            let (y, left) = (y + 1, usize::from(scene.regs.hofs[layer]) / 8 % COLUMNS);
            let rows = &self.rows[layer * STRIPS + usize::from(y >> 3) % STRIPS];
            kameno_pie::expect(&rows[usize::from(y & 7)][left..left + MOST_TILES]);
        }
    }

    /// The same where columns have their own offsets.
    #[inline(never)]
    fn add_moved<const WORDS: usize>(
        &mut self,
        scene: &Scene<'_>,
        shared: &Shared,
        layer: usize,
        line: u16,
        range: Range<usize>,
        screen: &mut Pixels,
    ) {
        let regs = scene.regs;
        let runs = &mut self.runs[layer % 2];
        runs.find(scene, layer);
        let mut used = runs.pages;
        let (mut pixels, mut bits) = ([0; MOST_TILES], [0; MOST_TILES]);
        let fine = usize::from(regs.hofs[layer] % 8);
        let end = (range.end - 1 + fine) / 8 + 1;
        let mut any = false;
        let runs = &runs.runs[..runs.count];
        for (at, run) in runs.iter().enumerate() {
            let first = usize::from(run.first);
            let last = runs.get(at + 1).map_or(MOST_TILES, |next| next.first.into()).min(end);
            if first >= last {
                break;
            }
            let y = line + run.vofs.unwrap_or(regs.vofs[layer]);
            let left = (usize::from(run.hofs.unwrap_or(regs.hofs[layer])) / 8 + first) % COLUMNS;
            let at = layer * STRIPS + usize::from(y >> 3) % STRIPS;
            let (strip, rows, pages) = (&mut self.strips[at], &mut self.rows[at], &mut self.pages[at]);
            strip.prepare::<WORDS>(scene, shared, layer, y, left, last - first, rows, pages, &mut self.ready);
            used |= *pages;
            if strip.any {
                any = true;
                // Mostly only one or two.
                let from = rows[usize::from(y & 7)][left..].iter().zip(&strip.shared[left..]);
                let to = pixels[first..last].iter_mut().zip(&mut bits[first..last]);
                for ((pixels, bits), (from, shared)) in to.zip(from) {
                    (*pixels, *bits) = (*from, *shared);
                }
            }
        }
        self.last[layer] = used;
        if any {
            put(screen, &pixels, &bits, fine, range);
        }
    }
}

/// Puts the tiles of a line into `screen`, from its first column on.
#[inline(always)]
fn put(screen: &mut Pixels, pixels: &[u64; MOST_TILES], shared: &[u16; MOST_TILES], fine: usize, range: Range<usize>) {
    if range == (0..WIDTH) {
        kameno_pie::tiles_nearer(inside_mut(screen), pixels, shared, fine);
        return;
    }
    let columns = (range.start + fine) / 8..(range.end - 1 + fine) / 8 + 1;
    for (place, (pixels, &shared)) in columns.clone().zip(pixels[columns.clone()].iter().zip(&shared[columns])) {
        if *pixels != 0 {
            let at = MARGIN + place * 8 - fine;
            let places = (&mut screen[at..at + 8]).try_into().expect("8 pixels");
            tiles::put_nearer(places, &pixels.to_le_bytes(), shared);
        }
    }
}

impl Strip {
    /// With nothing found.
    const NONE: Self = Self {
        source: Source { row: 0, bgmode: 0, map: 0, first_tiles: 0, direct: false, shared: [0; 2] },
        found: 0,
        solid: 0,
        seen: (0, 0),
        any: false,
        tiles: 0,
        parts: [NO_PART; 2],
        shared: [0; ROOM],
    };

    fn forget(&mut self) {
        self.found = 0;
        self.solid = 0;
        self.seen = (0, 0);
        self.tiles = 0;
        self.parts = [NO_PART; 2];
    }

    /// Whether it was made from any of these. Maps are looked at more closely, as games often change a
    /// digit in one, and few change tiles that are shown.
    fn used(&self, pages: Pages, parts: &Parts) -> bool {
        self.tiles & pages != 0 || is_changed(&self.parts, parts)
    }

    #[allow(clippy::too_many_arguments)]
    fn add<const WORDS: usize>(
        &mut self,
        scene: &Scene<'_>,
        shared: &Shared,
        layer: usize,
        y: u16,
        range: Range<usize>,
        screen: &mut Pixels,
        rows: &mut Rows,
        pages: &mut Pages,
        ready: &mut Ready,
    ) {
        let hofs = usize::from(scene.regs.hofs[layer]);
        let fine = hofs % 8;
        let first = (range.start + fine) / 8;
        // There are never more than 33.
        let count = (range.end - 1 + fine) / 8 + 1 - first;
        self.prepare::<WORDS>(scene, shared, layer, y, (hofs / 8 + first) % COLUMNS, count, rows, pages, ready);
        if !self.any {
            return;
        }
        let left = hofs / 8 % COLUMNS;
        let pixels = rows[usize::from(y & 7)][left..].first_chunk().expect("a line");
        let shared = self.shared[left..].first_chunk().expect("a line");
        put(screen, pixels, shared, fine, range);
    }

    /// Makes sure that `count` columns from `left` on are there, and that `any` is for them.
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn prepare<const WORDS: usize>(
        &mut self,
        scene: &Scene<'_>,
        shared: &Shared,
        layer: usize,
        y: u16,
        left: usize,
        count: usize,
        rows: &mut Rows,
        pages: &mut Pages,
        ready: &mut Ready,
    ) {
        let regs = scene.regs;
        let source = Source {
            row: y >> 3,
            bgmode: regs.bgmode,
            map: regs.bgsc[layer],
            first_tiles: regs.tiles[layer],
            direct: regs.direct_colour(),
            shared: shared.backgrounds[layer],
        };
        if self.source != source {
            self.source = source;
            self.forget();
            *pages = 0;
        }
        if self.seen != (left, count) {
            // Bit 0 is for the first column.
            let seen = (1 << count) - 1;
            let mut missing = seen & !(self.found.rotate_right(left as u32) as u64);
            while missing != 0 {
                let column = (left + missing.trailing_zeros() as usize) % COLUMNS;
                missing &= missing - 1;
                self.find::<WORDS>(scene, shared, layer, column, y, rows, pages, ready);
            }
            self.any = seen & (self.solid.rotate_right(left as u32) as u64) != 0;
            self.seen = (left, count);
        }
    }

    /// Finds the tile of a column, with all its lines. `y` is any line of the strip.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn find<const WORDS: usize>(
        &mut self,
        scene: &Scene<'_>,
        shared: &Shared,
        layer: usize,
        column: usize,
        y: u16,
        rows: &mut Rows,
        pages: &mut Pages,
        ready: &mut Ready,
    ) {
        let map = map_address(scene, layer, (column * 8) as u16, y);
        let entry = scene.vram[map];
        let (flip_x, flip_y) = (entry & 0x4000 != 0, entry & 0x8000 != 0);
        let mut tile = entry & 0x3FF;
        if is_large(scene.regs, layer) {
            tile += 16 * u16::from((y & 8 != 0) != flip_y);
            tile += u16::from((column & 1 != 0) != flip_x);
        }
        let address = tile_address::<WORDS>(scene.regs, layer, tile);
        let is_solid = ready.find::<WORDS>(scene.vram, address);

        // A tile starts at a multiple of its size, so it is all in one page.
        self.tiles |= page_of(address);
        *pages |= page_of(map) | page_of(address);
        let part = (map / PART_WORDS) as u16;
        if !self.parts.contains(&part) {
            self.parts[usize::from(self.parts[0] != NO_PART)] = part;
        }
        let bit = 1 << column;
        self.found |= bit;
        if is_solid {
            self.solid |= bit;
        }
        // The first columns are also behind the last one.
        let places = [column, column + COLUMNS];
        let places = &places[..1 + usize::from(column < MOST_TILES)];
        let shared = shared_by_tile::<WORDS>(scene.regs, shared, layer, entry);
        for &place in places {
            self.shared[place] = shared;
        }
        let flip = if flip_y { 7 } else { 0 };
        for (line, row) in rows.iter_mut().enumerate() {
            let pixels = if is_solid { ready.row::<WORDS>(address + (line ^ flip), flip_x) } else { 0 };
            for &place in places {
                row[place] = pixels;
            }
        }
    }
}
