// SPDX-License-Identifier: MIT
// Copyright (c) 2019 Michel Heily
// Adapted from RustBoyAdvance-NG. See LICENSE-RustBoyAdvance.

//! Rendering for modes 0-3

use bitfield::bitfield;

use super::super::Rgb15;
use super::super::consts::*;
use super::super::{LineRegisters, Palette, PixelFormat, Renderer, SCREEN_BLOCK_SIZE};
use super::{ViewPort, utils};
use crate::arm7tdmi::memory::BusIO;
use kameno_pie::{CLEAR, Line, Tile4, Tiles};

impl Renderer {
    pub(in super::super) fn render_reg_bg(&mut self, bg: usize) {
        let line = &mut self.bg_line[bg];
        line.fill(Rgb15::TRANSPARENT);
        text_bg_pixels(&self.regs, &self.vram, &self.palette_ram, bg, |x, color| {
            if let Some(slot) = line.get_mut(x) {
                *slot = Rgb15(color);
            }
        });
    }

    pub(in super::super) fn render_aff_bg(&mut self, bg: usize) {
        assert!(bg == 2 || bg == 3);

        let texture_size = 128 << self.regs.bgcnt[bg].size;
        let viewport = ViewPort::new(texture_size, texture_size);

        let ref_point = self.get_ref_point(bg);
        let pa = self.regs.bg_aff[bg - 2].pa as i32;
        let pc = self.regs.bg_aff[bg - 2].pc as i32;

        let screen_block = self.regs.bgcnt[bg].screen_block();
        let char_block = self.regs.bgcnt[bg].char_block();

        let wraparound = self.regs.bgcnt[bg].affine_wraparound;

        for screen_x in 0..(DISPLAY_WIDTH as i32) {
            let mut t = utils::transform_bg_point(ref_point, screen_x, pa, pc);

            if !viewport.contains_point(t) {
                if wraparound {
                    t.0 = t.0.rem_euclid(texture_size);
                    t.1 = t.1.rem_euclid(texture_size);
                } else {
                    self.bg_line[bg][screen_x as usize] = Rgb15::TRANSPARENT;
                    continue;
                }
            }
            let map_addr = screen_block + index2d!(u32, t.0 / 8, t.1 / 8, texture_size / 8);
            let tile_index = self.vram.read_8(map_addr) as u32;
            let tile_addr = char_block + tile_index * 0x40;

            let pixel_index = self.read_pixel_index(
                tile_addr,
                (t.0 % 8) as u32,
                (t.1 % 8) as u32,
                PixelFormat::BPP8,
            ) as u32;
            let color = self.get_palette_color(pixel_index, 0, 0);
            self.bg_line[bg][screen_x as usize] = color;
        }
    }
}

/// Call `put(x, color)` for each opaque pixel of text background `bg` on
/// the current line, with `color` in RGB555. Tile rows that are entirely
/// transparent are skipped whole.
///
/// With mosaic on, the line shown is the first of its block of `vsize + 1`
/// lines, and each pixel repeats the first of its block of `hsize + 1`.
#[inline(always)]
pub(in super::super) fn text_bg_pixels(regs: &LineRegisters, vram: &[u8], palette: &Palette, bg: usize, mut put: impl FnMut(usize, u16)) {
    if !regs.bgcnt[bg].mosaic {
        return text_bg_line(regs, vram, palette, bg, regs.vcount, put);
    }
    let (block_w, block_h) = (regs.mosaic.bg_hsize() as usize + 1, regs.mosaic.bg_vsize() + 1);
    let line = regs.vcount / block_h * block_h;
    if block_w == 1 {
        return text_bg_line(regs, vram, palette, bg, line, put);
    }
    let mut pixels = [None; DISPLAY_WIDTH];
    text_bg_line(regs, vram, palette, bg, line, |x, color| {
        if let Some(slot) = pixels.get_mut(x) {
            *slot = Some(color);
        }
    });
    for x in 0..DISPLAY_WIDTH {
        if let Some(color) = pixels[x - x % block_w] {
            put(x, color);
        }
    }
}

/// [`text_bg_pixels`] for screen line `line`, without mosaic.
#[inline(always)]
fn text_bg_line(regs: &LineRegisters, vram: &[u8], palette: &Palette, bg: usize, line: u32, mut put: impl FnMut(usize, u16)) {
    let control = &regs.bgcnt[bg];
    let (width, height) = control.size_regular();
    let char_base = control.char_block() as usize;
    let map_base = control.screen_block() as usize;
    let (_, format) = control.tile_format();
    let y = (line + u32::from(regs.bg_vofs[bg])) & (height - 1);
    let block_row = (y >> 8) * (width >> 8);
    let mut x = u32::from(regs.bg_hofs[bg]) & (width - 1);

    let mut screen_x = 0;
    while screen_x < DISPLAY_WIDTH {
        // Screen blocks are laid out left to right, then top to bottom.
        let block = block_row + (x >> 8);
        let entry_addr = map_base + (block * SCREEN_BLOCK_SIZE + (y / 8 % 32 * 32 + x / 8 % 32) * 2) as usize;
        let entry = TileMapEntry(read_vram_16(vram, entry_addr));
        let row = if entry.y_flip() { 7 - y % 8 } else { y % 8 } as usize;
        let tile = entry.tile_index() as usize;
        let first = (x % 8) as usize;
        let count = (8 - first).min(DISPLAY_WIDTH - screen_x);
        match format {
            PixelFormat::BPP4 => {
                let mut packed = read_vram_32(vram, char_base + tile * 32 + row * 4);
                if packed != 0 {
                    if entry.x_flip() {
                        // Reverse bytes, then exchange the two pixels in each byte.
                        packed = packed.swap_bytes();
                        packed = ((packed & 0x0f0f_0f0f) << 4) | ((packed & 0xf0f0_f0f0) >> 4);
                    }
                    packed >>= first * 4;
                    let bank = usize::from(entry.palette_bank()) * 16;
                    for pos in screen_x..screen_x + count {
                        let index = (packed & 15) as usize;
                        if index != 0 {
                            put(pos, palette.color(bank + index));
                        }
                        packed >>= 4;
                    }
                }
            }
            PixelFormat::BPP8 => {
                let start = char_base + tile * 64 + row * 8;
                let (low, high) = (read_vram_32(vram, start), read_vram_32(vram, start + 4));
                if low | high != 0 {
                    let mut indices = (u64::from(high) << 32 | u64::from(low)).to_le_bytes();
                    if entry.x_flip() {
                        indices.reverse();
                    }
                    for (offset, &index) in indices[first..first + count].iter().enumerate() {
                        if index != 0 {
                            put(screen_x + offset, palette.color(usize::from(index)));
                        }
                    }
                }
            }
        }
        screen_x += count;
        x = ((x & !7) + 8) & (width - 1);
    }
}

/// A set of pixels of a line, one bit per pixel (`x < 240`), for drawing
/// backgrounds front to back. Eight words copy inline; more would call
/// `memcpy`, a byte loop in the ESP32-P4's ROM.
#[derive(Clone, Copy)]
pub(in super::super) struct Covered(pub(in super::super) [u32; 8]);

impl Covered {
    /// Whether every pixel of the line is in it.
    pub(in super::super) fn full(&self) -> bool {
        self.0[..7].iter().all(|&w| w == u32::MAX) && self.0[7] & 0xffff == 0xffff
    }

    pub(in super::super) fn new() -> Self {
        Covered([0; 8])
    }

    /// Bits for the 8 pixels from `x`; higher bits are unspecified.
    #[inline(always)]
    pub(in super::super) fn bits(&self, x: usize) -> u32 {
        let (word, shift) = (x >> 5, x & 31);
        let low = self.0[word & 7] >> shift;
        if shift > 24 { low | self.0[(word + 1) & 7] << (32 - shift) } else { low }
    }

    /// Mark `bits` (8 pixels from `x`).
    #[inline(always)]
    pub(in super::super) fn set(&mut self, x: usize, bits: u32) {
        let (word, shift) = (x >> 5, x & 31);
        self.0[word & 7] |= bits << shift;
        if shift > 24 {
            self.0[(word + 1) & 7] |= bits >> (32 - shift);
        }
    }

    /// Mark those of `other` too.
    pub(in super::super) fn add(&mut self, other: &Self) {
        self.0.iter_mut().zip(other.0).for_each(|(all, more)| *all |= more);
    }

    /// Call `f` with each marked pixel, left to right.
    #[inline(always)]
    pub(in super::super) fn each(&self, mut f: impl FnMut(usize)) {
        for (word, &bits) in self.0.iter().enumerate() {
            let mut bits = bits;
            while bits != 0 {
                f(word * 32 + bits.trailing_zeros() as usize);
                bits &= bits - 1;
            }
        }
    }
}

/// Video RAM as words, for [`text_bg_tiles`]. `None` if the allocator did
/// not align it (it does, but the types don't say so).
pub(in super::super) fn vram_words(vram: &[u8]) -> Option<&[u32; VIDEO_RAM_SIZE / 4]> {
    // SAFETY: any four bytes are a `u32`.
    let ([], words, _) = (unsafe { vram.align_to::<u32>() }) else { return None };
    words.first_chunk()
}

/// Text background `bg` on screen line `line` (no horizontal mosaic), into
/// `out`. Returns the pixel of `out` that is the screen's first, or `None` if
/// nothing shows.
pub(in super::super) fn text_bg_tiles(
    regs: &LineRegisters,
    vram: &[u32; VIDEO_RAM_SIZE / 4],
    palette: &Palette,
    bg: usize,
    line: u32,
    out: &mut Tiles,
) -> Option<usize> {
    // Neither maps nor tiles reach the end of video RAM: masking the index
    // changes nothing, and saves the bounds check.
    let word = |address: usize| u32::from_le(vram[address >> 2 & (VIDEO_RAM_SIZE / 4 - 1)]);
    let control = &regs.bgcnt[bg];
    let (width, height) = control.size_regular();
    let char_base = control.char_block() as usize;
    let (_, format) = control.tile_format();
    let y = (line + u32::from(regs.bg_vofs[bg])) & (height - 1);
    let block_row = (y >> 8) * (width >> 8);
    let map_row = (control.screen_block() + block_row * SCREEN_BLOCK_SIZE + y / 8 % 32 * 64) as usize;
    let hofs = u32::from(regs.bg_hofs[bg]) & (width - 1);
    let columns = (width / 8 - 1) as usize;
    let first = (hofs / 8) as usize;
    let [banks, whole] = &*palette.looked_up;
    let banks = banks.as_chunks::<16>().0;
    // SAFETY: as many halves as the words have; any two bytes are a `u16`.
    let halves = unsafe { &*core::ptr::from_ref(vram).cast::<[u16; VIDEO_RAM_SIZE / 2]>() };
    let map_row = map_row / 2;
    let entry = |at: usize| {
        // Screen blocks are laid out left to right, then top to bottom.
        let column = (first + at) & columns;
        let index = map_row + (column >> 5) * (SCREEN_BLOCK_SIZE as usize / 2) + (column & 31);
        TileMapEntry(u16::from_le(halves[index & (VIDEO_RAM_SIZE / 2 - 1)]))
    };
    // 7 - y is y with its three bits turned over.
    let row_of = |entry: &TileMapEntry| ((y ^ u32::from(entry.y_flip()).wrapping_neg()) & 7) as usize;
    let mut any = 0;
    match format {
        PixelFormat::BPP4 => {
            let tiles = core::array::from_fn(|at| {
                let entry = entry(at);
                let mut pixels = word(char_base + entry.tile_index() as usize * 32 + row_of(&entry) * 4);
                any |= pixels;
                if entry.x_flip() && pixels != 0 {
                    // Reverse bytes, then exchange the two pixels in each byte.
                    pixels = pixels.swap_bytes();
                    pixels = ((pixels & 0x0f0f_0f0f) << 4) | ((pixels & 0xf0f0_f0f0) >> 4);
                }
                Tile4 { pixels, colors: &banks[usize::from(entry.palette_bank()) & 15] }
            });
            if any == 0 {
                return None;
            }
            kameno_pie::tiles4(out, &tiles);
        }
        PixelFormat::BPP8 => {
            let tiles = core::array::from_fn(|at| {
                let entry = entry(at);
                let start = char_base + entry.tile_index() as usize * 64 + row_of(&entry) * 8;
                let (low, high) = (word(start), word(start + 4));
                any |= low | high;
                if entry.x_flip() { [high.swap_bytes(), low.swap_bytes()] } else { [low, high] }
            });
            if any == 0 {
                return None;
            }
            kameno_pie::tiles8(out, &tiles, whole);
        }
    }
    Some((hofs % 8) as usize)
}

/// One bit per nonzero nibble, in bits 0..8; higher bits are unspecified.
#[inline(always)]
pub(super) fn opaque_nibbles(packed: u32) -> u32 {
    let mut opaque = (packed | packed >> 1 | packed >> 2 | packed >> 3) & 0x1111_1111;
    opaque = (opaque | opaque >> 3) & 0x0303_0303;
    opaque = (opaque | opaque >> 6) & 0x000f_000f;
    opaque | opaque >> 12
}

/// One bit per nonzero byte.
#[inline(always)]
pub(super) fn opaque_bytes(word: u32) -> u32 {
    let bits = ((((word & 0x7f7f_7f7f) + 0x7f7f_7f7f) | word) & 0x8080_8080) >> 7;
    (bits | bits >> 7 | bits >> 14 | bits >> 21) & 15
}

/// The part of `pixels` where a coordinate, `at` (in 1/256) at pixel 0 and
/// `step` more at each, is in `0..size`.
pub(super) fn within(pixels: core::ops::Range<i32>, at: i32, step: i32, size: i32) -> core::ops::Range<i32> {
    let last = (size << 8) - 1;
    // A falling coordinate rises when counted from the other side.
    let (at, step) = if step < 0 { (last - at, -step) } else { (at, step) };
    if at > last || step == 0 && at < 0 {
        return 0..0;
    }
    if step == 0 {
        return pixels;
    }
    let first = ((-at).max(0) + step - 1) / step;
    // Not past the end, however far off the map that is.
    pixels.start.max(first.min(pixels.end))..pixels.end.min((last - at) / step + 1)
}

/// As [`text_bg_tiles`], for a rotated and scaled background (2 or 3), whose
/// mosaic is not drawn.
pub(in super::super) fn affine_bg_tiles(
    regs: &LineRegisters,
    vram: &[u32; VIDEO_RAM_SIZE / 4],
    palette: &Palette,
    bg: usize,
    out: &mut Tiles,
) -> usize {
    // As there: the mask only saves the bounds check.
    let word = |address: usize| u32::from_le(vram[address >> 2 & (VIDEO_RAM_SIZE / 4 - 1)]);
    // SAFETY: as many bytes as the words have; any byte is a `u8`.
    let bytes = unsafe { &*core::ptr::from_ref(vram).cast::<[u8; VIDEO_RAM_SIZE]>() };
    let byte = |address: usize| bytes[address & (VIDEO_RAM_SIZE - 1)];
    let (control, affine) = (&regs.bgcnt[bg], &regs.bg_aff[bg & 1]);
    let (map, tiles) = (control.screen_block() as usize, control.char_block() as usize);
    let size = 128i32 << control.size;
    let (step_x, step_y) = (i32::from(affine.pa), i32::from(affine.pc));
    let (at_x, at_y) = (affine.internal_x, affine.internal_y);
    let whole = &palette.looked_up[1];
    if (step_x, step_y) == (0x100, 0) {
        // Neither turned nor scaled, as most title pictures: whole tiles.
        let outside = |at: i32| at & !(size - 1) != 0 && !control.affine_wraparound;
        let (left, y) = (at_x >> 8, at_y >> 8);
        let ty = (y & (size - 1)) as usize;
        let rows = core::array::from_fn(|column| {
            let x = (left & !7) + column as i32 * 8;
            if outside(x) || outside(y) {
                return [0; 2];
            }
            let tile = usize::from(byte(map + ty / 8 * (size as usize / 8) + (x & (size - 1)) as usize / 8));
            let row = tiles + tile * 64 + ty % 8 * 8;
            [word(row), word(row + 4)]
        });
        kameno_pie::tiles8(out, &rows, whole);
        return (left & 7) as usize;
    }
    // The pixels on the map, unless it repeats: found once, not at each.
    let mut on_map = 0..DISPLAY_WIDTH as i32;
    if !control.affine_wraparound {
        on_map = within(within(on_map, at_x, step_x, size), at_y, step_y, size);
    }
    // Both fit: maps and tiles start in the first 64 KiB.
    let (Some(map), Some(tiles)) = (bytes.get(map..).and_then(|b| b.first_chunk::<0x4000>()), bytes.get(tiles..).and_then(|b| b.first_chunk::<0x4000>()))
    else {
        return 0;
    };
    // Pixels off the map stay 0, which is clear. Their colors are looked up
    // together at the end.
    let mut rows = [[0u32; 2]; 31];
    // SAFETY: as many bytes as the words have; any bytes are words.
    let indices = unsafe { &mut *core::ptr::from_mut(&mut rows).cast::<[u8; 31 * 8]>() };
    // The coordinates with the map's size at the top, where they wrap: the
    // upper bits are the tile, the three below them the pixel in it.
    let columns = 4 + u32::from(control.size);
    let (to_top, tile, pixel) = (21 - columns, 32 - columns, 29 - columns);
    let place = |at: i32, step: i32| ((at + on_map.start * step) as u32) << to_top;
    let (mut x, mut y) = (place(at_x, step_x), place(at_y, step_y));
    let (step_x, step_y) = ((step_x << to_top) as u32, (step_y << to_top) as u32);
    // The entry last read and its tile: enlarged, many pixels share one.
    let (mut last, mut pixels) = (u32::MAX, 0);
    for index in indices.get_mut(on_map.start as usize..on_map.end.max(on_map.start) as usize).unwrap_or_default() {
        let entry = (y >> tile) << columns | x >> tile;
        if entry != last {
            last = entry;
            pixels = usize::from(map[entry as usize & 0x3fff]) << 6;
        }
        *index = tiles[pixels & 0x3fc0 | ((y >> pixel & 7) << 3 | x >> pixel & 7) as usize];
        (x, y) = (x.wrapping_add(step_x), y.wrapping_add(step_y));
    }
    kameno_pie::tiles8(out, &rows, whole);
    0
}

/// As [`text_bg_tiles`], for the full-screen picture of modes 3 to 5, on
/// background 2. Its mosaic is not drawn.
pub(in super::super) fn bitmap_tiles(regs: &LineRegisters, vram: &[u32; VIDEO_RAM_SIZE / 4], palette: &Palette, out: &mut Tiles) -> usize {
    // As there: the mask only saves the bounds check.
    let word = |address: usize| u32::from_le(vram[address >> 2 & (VIDEO_RAM_SIZE / 4 - 1)]);
    let whole = &palette.looked_up[1];
    let mode = regs.dispcnt.mode;
    let (width, height) = if mode == 5 { (160, 128) } else { (DISPLAY_WIDTH as i32, DISPLAY_HEIGHT as i32) };
    let page = if mode != 3 && regs.dispcnt.display_frame_select != 0 { 0xa000 } else { 0 };
    let affine = &regs.bg_aff[0];
    let (step_x, step_y) = (i32::from(affine.pa), i32::from(affine.pc));
    let (start_x, start_y) = (affine.internal_x, affine.internal_y);
    if mode == 4 && (step_x, step_y, start_x >> 8) == (0x100, 0, 0) && (0..height).contains(&(start_y >> 8)) {
        // Neither turned nor scaled nor moved sideways, and all of it shown.
        let row = page + (start_y >> 8) as usize * DISPLAY_WIDTH;
        let rows = core::array::from_fn(|at| if at < 30 { [word(row + at * 8), word(row + at * 8 + 4)] } else { [0; 2] });
        kameno_pie::tiles8(out, &rows, whole);
        return 0;
    }
    let wraps = regs.bgcnt[2].affine_wraparound;
    let mut shown = 0..DISPLAY_WIDTH as i32;
    if !wraps {
        shown = within(within(shown, start_x, step_x, width), start_y, step_y, height);
    }
    for (at, out) in (0..).zip(kameno_pie::flat_mut(line_of(out))) {
        *out = CLEAR;
        if !shown.contains(&at) {
            continue;
        }
        let (mut tx, mut ty) = ((start_x + at * step_x) >> 8, (start_y + at * step_y) >> 8);
        if wraps {
            (tx, ty) = (tx.rem_euclid(width), ty.rem_euclid(height));
        }
        let pixel = (ty * width + tx) as usize;
        if mode == 4 {
            let address = page + pixel;
            *out = whole[(word(address) >> (address % 4 * 8) & 0xff) as usize] as u16;
        } else {
            let address = page + pixel * 2;
            *out = (word(address) >> (address % 4 * 8)) as u16 & 0x7fff;
        }
    }
    0
}

/// The first 240 pixels of `tiles`.
fn line_of(tiles: &mut Tiles) -> &mut Line {
    let [line @ .., _] = tiles;
    line
}

/// VRAM reads for the background fetches. Character data past the end of
/// video RAM reads as zero.
fn read_vram_16(vram: &[u8], offset: usize) -> u16 {
    vram.get(offset..offset + 2).map_or(0, |bytes| u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn read_vram_32(vram: &[u8], offset: usize) -> u32 {
    vram.get(offset..).and_then(|bytes| bytes.first_chunk()).map_or(0, |bytes| u32::from_le_bytes(*bytes))
}

bitfield! {
    struct TileMapEntry(u16);
    u16;
    u32, tile_index, _: 9, 0;
    x_flip, _ : 10;
    y_flip, _ : 11;
    palette_bank, _ : 15, 12;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::{Gpu, RegMosaic};
    use alloc::boxed::Box;

    /// An 8bpp background whose pixel at tile `t`, row `r`, column `c` is
    /// palette index `1 + (t % 3) * 64 + r * 8 + c`, with palette entry
    /// `i` holding color `i`.
    fn background() -> (LineRegisters, Box<[u8]>, Palette) {
        let mut regs = Gpu::initial_registers();
        regs.bgcnt[0].palette256 = true;
        regs.bgcnt[0].screen_base_block = 8;
        let mut vram = alloc::vec![0u8; 0x18000].into_boxed_slice();
        for tile in 0..32usize {
            for row in 0..8 {
                for column in 0..8 {
                    vram[tile * 64 + row * 8 + column] = (1 + (tile % 3) * 64 + row * 8 + column) as u8;
                }
            }
        }
        let map = regs.bgcnt[0].screen_block() as usize;
        for row in 0..32 {
            for column in 0..32 {
                let entry = map + (row * 32 + column) * 2;
                vram[entry..entry + 2].copy_from_slice(&(column as u16).to_le_bytes());
            }
        }
        let mut palette = Palette::new();
        for i in 0..256u32 {
            palette.write_16(i * 2, i as u16);
        }
        (regs, vram, palette)
    }

    fn line(regs: &LineRegisters, vram: &[u8], palette: &Palette) -> [u16; DISPLAY_WIDTH] {
        let mut out = [0; DISPLAY_WIDTH];
        text_bg_pixels(regs, vram, palette, 0, |x, color| out[x] = color);
        out
    }

    fn expected(x: usize, y: usize) -> u16 {
        let (tile, column, row) = (x / 8, x % 8, y % 8);
        (1 + (tile % 3) * 64 + row * 8 + column) as u16
    }

    #[test]
    fn without_mosaic_each_pixel_is_its_own() {
        let (mut regs, vram, palette) = background();
        regs.vcount = 5;
        let out = line(&regs, &vram, &palette);
        assert!((0..DISPLAY_WIDTH).all(|x| out[x] == expected(x, 5)));
    }

    #[test]
    fn flipped_4bpp_tile_at_a_scrolled_block_boundary() {
        let (mut regs, mut vram, palette) = background();
        regs.bgcnt[0].palette256 = false;
        regs.bgcnt[0].size = 3;
        regs.bg_hofs[0] = 509;
        regs.bg_vofs[0] = 256;
        let map = regs.bgcnt[0].screen_block() as usize;
        vram[map..].fill(0);

        // The final tile in the bottom-right block uses tile 1, flipped,
        // in palette bank 2. The bottom-left block uses tile 0.
        let entry = map + 3 * SCREEN_BLOCK_SIZE as usize + 31 * 2;
        vram[entry..entry + 2].copy_from_slice(&0x2401u16.to_le_bytes());
        vram[..4].copy_from_slice(&[0x21, 0x43, 0x65, 0x87]);
        vram[32..36].copy_from_slice(&[0x10, 0x32, 0x54, 0x76]);

        let out = line(&regs, &vram, &palette);
        assert_eq!(&out[..11], &[34, 33, 0, 1, 2, 3, 4, 5, 6, 7, 8]);
    }

    #[test]
    fn mosaic_repeats_the_first_pixel_and_line_of_each_block() {
        let (mut regs, vram, palette) = background();
        regs.bgcnt[0].mosaic = true;
        // Blocks of 4x4: line 5 shows line 4, pixel x shows x - x % 4.
        regs.mosaic = RegMosaic(3 | 3 << 4);
        regs.vcount = 5;
        let out = line(&regs, &vram, &palette);
        for (x, &pixel) in out.iter().enumerate() {
            assert_eq!(pixel, expected(x - x % 4, 4), "pixel {x}");
        }
        // A mosaic register set but the background's bit clear: no mosaic.
        regs.bgcnt[0].mosaic = false;
        let out = line(&regs, &vram, &palette);
        assert!((0..DISPLAY_WIDTH).all(|x| out[x] == expected(x, 5)));
    }
}
