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
    fn set(&mut self, x: usize, bits: u32) {
        let (word, shift) = (x >> 5, x & 31);
        self.0[word & 7] |= bits << shift;
        if shift > 24 {
            self.0[(word + 1) & 7] |= bits >> (32 - shift);
        }
    }

    /// Whether every pixel of the line is painted.
    pub(in super::super) fn full(&self) -> bool {
        self.0[..7].iter().all(|&w| w == u32::MAX) && self.0[7] & 0xffff == 0xffff
    }
}

/// Where [`text_bg_behind`] draws.
pub(in super::super) trait Paint {
    /// Up to 8 pixels from `x`: those set in `todo` (never 0) get
    /// `color(0..8)`. Bits of pixels off the line are clear.
    fn tile(&mut self, x: usize, todo: u32, color: impl Fn(usize) -> u16);
}

/// Video RAM as words, for [`text_bg_behind`]. `None` if the allocator did
/// not align it (it does, but the types don't say so).
pub(in super::super) fn vram_words(vram: &[u8]) -> Option<&[u32; VIDEO_RAM_SIZE / 4]> {
    // SAFETY: any four bytes are a `u32`.
    let ([], words, _) = (unsafe { vram.align_to::<u32>() }) else { return None };
    words.first_chunk()
}

/// Text background `bg` on screen line `line` (no horizontal mosaic), less
/// the pixels in `closed`: its opaque pixels go to `out`. Returns which they
/// were. Tiles closed entirely are not fetched.
///
/// The ESP32-P4 shapes this: it has no instruction to find a set bit, and
/// reading a word from bytes takes it eleven.
#[inline(always)]
pub(in super::super) fn text_bg_behind(
    regs: &LineRegisters,
    vram: &[u32; VIDEO_RAM_SIZE / 4],
    palette: &Palette,
    bg: usize,
    line: u32,
    closed: &Covered,
    out: &mut impl Paint,
) -> Covered {
    // Neither maps nor tiles reach the end of video RAM: masking the index
    // changes nothing, and saves the bounds check.
    let word = |address: usize| u32::from_le(vram[address >> 2 & (VIDEO_RAM_SIZE / 4 - 1)]);
    let mut seen = Covered::new();
    let control = &regs.bgcnt[bg];
    let (width, height) = control.size_regular();
    let char_base = control.char_block() as usize;
    let (_, format) = control.tile_format();
    let y = (line + u32::from(regs.bg_vofs[bg])) & (height - 1);
    let block_row = (y >> 8) * (width >> 8);
    let map_row = (control.screen_block() + block_row * SCREEN_BLOCK_SIZE + y / 8 % 32 * 64) as usize;
    let hofs = u32::from(regs.bg_hofs[bg]) & (width - 1);

    // The tile's first pixel may be left of the screen: `x` runs 8 ahead.
    let first = (hofs % 8) as usize;
    let mut column = (hofs / 8) as usize;
    let columns = (width / 8 - 1) as usize;
    // A map entry known to have nothing on this line: backgrounds in front
    // are mostly the same empty tile.
    let mut blank = u32::MAX;
    let mut x = 8 - first;
    while x < DISPLAY_WIDTH + 8 {
        // Screen blocks are laid out left to right, then top to bottom.
        let address = map_row + (column >> 5) * SCREEN_BLOCK_SIZE as usize + (column & 31) * 2;
        let entry = word(address) >> ((address & 2) * 8) & 0xffff;
        column = (column + 1) & columns;
        let end = x;
        x += 8;
        if entry == blank {
            continue;
        }
        // Screen position, and the tile's pixels cut off on either side.
        let (at, cut) = if end < 8 { (0, 8 - end) } else { (end - 8, 0) };
        let count = (end - at).min(DISPLAY_WIDTH - at);
        let open = !closed.bits(at) & ((1 << count) - 1);
        if open == 0 {
            continue;
        }
        let entry_bits = entry;
        let entry = TileMapEntry(entry as u16);
        let row = if entry.y_flip() { 7 - y % 8 } else { y % 8 } as usize;
        let tile = entry.tile_index() as usize;
        match format {
            PixelFormat::BPP4 => {
                let mut packed = word(char_base + tile * 32 + row * 4);
                if packed == 0 {
                    blank = entry_bits;
                    continue;
                }
                if entry.x_flip() {
                    // Reverse bytes, then exchange the two pixels in each byte.
                    packed = packed.swap_bytes();
                    packed = ((packed & 0x0f0f_0f0f) << 4) | ((packed & 0xf0f0_f0f0) >> 4);
                }
                packed >>= cut * 4;
                // One bit per nonzero nibble, gathered to bits 0..8.
                let mut opaque = (packed | packed >> 1 | packed >> 2 | packed >> 3) & 0x1111_1111;
                opaque = (opaque | opaque >> 3) & 0x0303_0303;
                opaque = (opaque | opaque >> 6) & 0x000f_000f;
                opaque |= opaque >> 12;
                let todo = opaque & open;
                if todo != 0 {
                    let bank = palette.bank(usize::from(entry.palette_bank()));
                    out.tile(at, todo, |i| bank[(packed >> (i * 4) & 15) as usize] & 0x7fff);
                    seen.set(at, todo);
                }
            }
            PixelFormat::BPP8 => {
                let start = char_base + tile * 64 + row * 8;
                let (mut low, mut high) = (word(start), word(start + 4));
                if low | high == 0 {
                    blank = entry_bits;
                    continue;
                }
                if entry.x_flip() {
                    (low, high) = (high.swap_bytes(), low.swap_bytes());
                }
                paint_indices(low, high, cut, at, open, palette, &mut seen, out);
            }
        }
    }
    seen
}

/// Eight 8bpp pixels, less the first `cut`, at `at`: the opaque ones that are
/// `open` go to `out` and `seen`.
#[inline(always)]
#[expect(clippy::too_many_arguments)]
fn paint_indices(low: u32, high: u32, cut: usize, at: usize, open: u32, palette: &Palette, seen: &mut Covered, out: &mut impl Paint) {
    // One bit per nonzero byte.
    let opaque = |word: u32| {
        let bits = (((word & 0x7f7f_7f7f) + 0x7f7f_7f7f | word) & 0x8080_8080) >> 7;
        (bits | bits >> 7 | bits >> 14 | bits >> 21) & 15
    };
    let todo = (opaque(low) | opaque(high) << 4) >> cut & open;
    if todo != 0 {
        out.tile(at, todo, |i| {
            let i = i + cut;
            let half = if i < 4 { low } else { high };
            palette.color((half >> (i % 4 * 8) & 0xff) as usize)
        });
        seen.set(at, todo);
    }
}

/// As [`text_bg_behind`], for a rotated and scaled background (2 or 3),
/// whose mosaic is not drawn. Not inline: the text backgrounds' loops around
/// it get slower.
#[inline(never)]
pub(in super::super) fn affine_bg_behind(
    regs: &LineRegisters,
    vram: &[u32; VIDEO_RAM_SIZE / 4],
    palette: &Palette,
    bg: usize,
    closed: &Covered,
    out: &mut impl Paint,
) -> Covered {
    // As there: the mask only saves the bounds check.
    let word = |address: usize| u32::from_le(vram[address >> 2 & (VIDEO_RAM_SIZE / 4 - 1)]);
    let byte = |address: usize| (word(address) >> (address % 4 * 8)) as u8;
    let mut seen = Covered::new();
    let (control, affine) = (&regs.bgcnt[bg], &regs.bg_aff[bg & 1]);
    let (map, tiles) = (control.screen_block() as usize, control.char_block() as usize);
    let size = 128i32 << control.size;
    let (step_x, step_y) = (i32::from(affine.pa), i32::from(affine.pc));
    let (mut at_x, mut at_y) = (affine.internal_x, affine.internal_y);
    let outside = |at: i32| at & !(size - 1) != 0 && !control.affine_wraparound;
    if (step_x, step_y) == (0x100, 0) {
        // Neither turned nor scaled, as most title pictures: whole tiles.
        let (left, ty) = (at_x >> 8, at_y >> 8);
        if outside(ty) {
            return seen;
        }
        let ty = (ty & (size - 1)) as usize;
        let first = (left & 7) as usize;
        for column in 0..=DISPLAY_WIDTH / 8 {
            let tx = (left & !7) + column as i32 * 8;
            let (at, cut) = if column == 0 { (0, first) } else { (column * 8 - first, 0) };
            if outside(tx) || at >= DISPLAY_WIDTH {
                continue;
            }
            let count = (8 - cut).min(DISPLAY_WIDTH - at);
            let open = !closed.bits(at) & ((1 << count) - 1);
            if open == 0 {
                continue;
            }
            let tile = usize::from(byte(map + ty / 8 * (size as usize / 8) + (tx & (size - 1)) as usize / 8));
            let row = tiles + tile * 64 + ty % 8 * 8;
            let (low, high) = (word(row), word(row + 4));
            if low | high != 0 {
                paint_indices(low, high, cut, at, open, palette, &mut seen, out);
            }
        }
        return seen;
    }
    for x in (0..DISPLAY_WIDTH).step_by(8) {
        let open = !closed.bits(x) & 0xff;
        let mut indices = [0; 8];
        let mut todo = 0;
        if open != 0 {
            let (mut at_x, mut at_y) = (at_x, at_y);
            for (i, index) in indices.iter_mut().enumerate() {
                let (tx, ty) = (at_x >> 8, at_y >> 8);
                at_x += step_x;
                at_y += step_y;
                if outside(tx | ty) {
                    continue;
                }
                let (tx, ty) = ((tx & (size - 1)) as usize, (ty & (size - 1)) as usize);
                let tile = usize::from(byte(map + ty / 8 * (size as usize / 8) + tx / 8));
                *index = byte(tiles + tile * 64 + ty % 8 * 8 + tx % 8);
                todo |= u32::from(*index != 0) << i;
            }
            todo &= open;
        }
        at_x += step_x * 8;
        at_y += step_y * 8;
        if todo != 0 {
            out.tile(x, todo, |i| palette.color(usize::from(indices[i & 7])));
            seen.set(x, todo);
        }
    }
    seen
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
        for x in 0..DISPLAY_WIDTH {
            assert_eq!(out[x], expected(x - x % 4, 4), "pixel {x}");
        }
        // A mosaic register set but the background's bit clear: no mosaic.
        regs.bgcnt[0].mosaic = false;
        let out = line(&regs, &vram, &palette);
        assert!((0..DISPLAY_WIDTH).all(|x| out[x] == expected(x, 5)));
    }
}
