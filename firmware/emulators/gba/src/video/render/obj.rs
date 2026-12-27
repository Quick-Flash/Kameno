// SPDX-License-Identifier: MIT
// Copyright (c) 2019 Michel Heily
// Adapted from RustBoyAdvance-NG. See LICENSE-RustBoyAdvance.

use super::super::regs::*;
use super::super::*;
use super::text::{Covered, opaque_bytes, opaque_nibbles, vram_words, within};
use bitfield::bitfield;

use crate::bits::bit_enum;

const OVRAM: u32 = 0x0601_0000;
const ATTRS_SIZE: u32 = 2 * 3 + 2;

struct ObjAttrs(Attribute0, Attribute1, Attribute2);

const AFFINE_FILL: u32 = 2 * 3;

impl ObjAttrs {
    fn size(&self) -> (i32, i32) {
        match (self.1.size(), self.0.shape()) {
            (0, 0) /* Square */  => (8, 8),
            (1, 0) /* Square */  => (16, 16),
            (2, 0) /* Square */  => (32, 32),
            (3, 0) /* Square */  => (64, 64),
            (0, 1) /* Wide */  => (16, 8),
            (1, 1) /* Wide */  => (32, 8),
            (2, 1) /* Wide */  => (32, 16),
            (3, 1) /* Wide */  => (64, 32),
            (0, 2) /* Tall */  => (8, 16),
            (1, 2) /* Tall */  => (8, 32),
            (2, 2) /* Tall */  => (16, 32),
            (3, 2) /* Tall */  => (32, 64),
            _ => (8, 8), // according to commit f01016a30b2e8482d06798895ebc674370e81816 in melonDS
        }
    }
    fn coords(&self) -> (i32, i32) {
        let mut y = self.0.y_coord() as i16 as i32;
        let mut x = self.1.x_coord() as i16 as i32;
        if y >= (DISPLAY_HEIGHT as i32) {
            y -= 1 << 8;
        }
        if x >= (DISPLAY_WIDTH as i32) {
            x -= 1 << 9;
        }
        (x, y)
    }
    fn tile_format(&self) -> (usize, PixelFormat) {
        if self.0.is_8bpp() {
            (0x40, PixelFormat::BPP8)
        } else {
            (0x20, PixelFormat::BPP4)
        }
    }
    fn affine_index(&self) -> u32 {
        let attr1 = (self.1).0;
        ((attr1 >> 9) & 0x1f) as u32
    }
    fn is_obj_window(&self) -> bool {
        self.0.objmode() == ObjMode::Window
    }
}

/// The line of an object, neither turned nor scaled, that is drawn.
struct ObjRow {
    /// Screen position of its left edge, and its width.
    x: i32,
    width: i32,
    /// Its row of tiles in video RAM, and the line in them.
    tiles: u32,
    line: u32,
    bpp4: bool,
    /// Its first color.
    palette: usize,
    h_flip: bool,
    priority: u8,
    window: bool,
    sfx: bool,
}

/// The line of a turned or scaled object, without mosaic.
struct AffineRow {
    /// The coordinates in the object (in 1/256) of the first pixel drawn, all
    /// of which are in it, and what they grow by at each.
    at: (i32, i32),
    step: (i32, i32),
    /// Its first tile in the object tiles, and the shift for a row of them.
    tiles: u32,
    rows: u32,
    /// A pixel of it without a color.
    pixel: ObjPixel,
}

impl AffineRow {
    /// Draw `pixels` of the line where `behind` is not marked, and mark them in
    /// `drawn`. `colors` are its palette: 16 or 256. By itself, so that all
    /// the loop needs stays in registers.
    #[inline(never)]
    fn draw<const COLORS: usize>(
        &self,
        tiles: &[u8; 0x1_0000],
        colors: &[u16; COLORS],
        pixels: core::ops::Range<usize>,
        out: &mut [ObjPixel],
        behind: &Covered,
        drawn: &mut Covered,
    ) {
        let ((mut at_x, mut at_y), (step_x, step_y)) = (self.at, self.step);
        let (first, rows, pixel) = (self.tiles, self.rows, self.pixel);
        let (mut word, mut bit) = ((pixels.start / 32) & 7, 1u32 << (pixels.start % 32));
        let (mut hidden, mut marks) = (behind.0[word], 0);
        for out in out.get_mut(pixels).unwrap_or_default() {
            let (x, y) = ((at_x >> 8) as u32, (at_y >> 8) as u32);
            (at_x, at_y) = (at_x + step_x, at_y + step_y);
            if hidden & bit == 0 {
                let tile = first + (y >> 3 << rows);
                let index = if COLORS == 16 {
                    let at = tile + (x >> 3 << 5) + ((y & 7) << 2) + (x >> 1 & 3);
                    tiles[at as usize & 0xffff] >> ((x & 1) << 2) & 15
                } else {
                    tiles[(tile + (x >> 3 << 6) + ((y & 7) << 3) + (x & 7)) as usize & 0xffff]
                };
                if index != 0 {
                    marks |= bit;
                    *out = pixel.colored(colors[usize::from(index) & (COLORS - 1)] & 0x7fff);
                }
            }
            bit = bit.rotate_left(1);
            if bit == 1 {
                drawn.0[word] |= marks;
                word = (word + 1) & 7;
                (hidden, marks) = (behind.0[word], 0);
            }
        }
        drawn.0[word] |= marks;
    }
}

impl Renderer {
    fn get_affine_matrix(&mut self, affine_index: u32) -> AffineMatrix {
        let mut offset = AFFINE_FILL + affine_index * 16 * 2;
        let pa = self.oam.read_16(offset) as i16 as i32;
        offset += 2 + AFFINE_FILL;
        let pb = self.oam.read_16(offset) as i16 as i32;
        offset += 2 + AFFINE_FILL;
        let pc = self.oam.read_16(offset) as i16 as i32;
        offset += 2 + AFFINE_FILL;
        let pd = self.oam.read_16(offset) as i16 as i32;

        AffineMatrix { pa, pb, pc, pd }
    }

    fn read_obj_attrs(&mut self, obj: usize) -> ObjAttrs {
        let addr = ATTRS_SIZE * (obj as u32);
        let attr0 = Attribute0(self.oam.read_16(addr));
        let attr1 = Attribute1(self.oam.read_16(addr + 2));
        let attr2 = Attribute2(self.oam.read_16(addr + 4));
        ObjAttrs(attr0, attr1, attr2)
    }

    /// The mosaic block size (width, height) for an object: 1x1 unless its
    /// mosaic bit is set.
    fn obj_mosaic(&self, attrs: &ObjAttrs) -> (i32, i32) {
        if attrs.0.mosaic() {
            (self.regs.mosaic.obj_hsize() as i32 + 1, self.regs.mosaic.obj_vsize() as i32 + 1)
        } else {
            (1, 1)
        }
    }

    fn render_affine_obj(&mut self, attrs: ObjAttrs, _obj_num: usize) {
        let screen_y = self.regs.vcount as i32;
        let (mosaic_w, mosaic_h) = self.obj_mosaic(&attrs);

        let (ref_x, ref_y) = attrs.coords();

        let (obj_w, obj_h) = attrs.size();

        let (bbox_w, bbox_h) = match attrs.0.objtype() {
            ObjType::AffineDoubleSize => (2 * obj_w, 2 * obj_h),
            _ => (obj_w, obj_h),
        };

        // skip this obj if not within its vertical bounds.
        if !(screen_y >= ref_y && screen_y < ref_y + bbox_h) {
            return;
        }

        if attrs.0.objmode() == ObjMode::Forbidden {
            return;
        }

        let tile_base = OVRAM - VRAM_ADDR + 0x20 * (attrs.2.tile() as u32);
        if tile_base < self.obj_tiles_start() {
            return;
        }

        let (tile_size, pixel_format) = attrs.tile_format();
        let palette_bank = match pixel_format {
            PixelFormat::BPP4 => attrs.2.palette(),
            _ => 0u32,
        };

        let tile_array_width = match self.regs.dispcnt.obj_mapping() {
            ObjMapping::OneDimension => obj_w / 8,
            ObjMapping::TwoDimension => {
                if attrs.0.is_8bpp() {
                    16
                } else {
                    32
                }
            }
        };

        let AffineMatrix { pa, pb, pc, pd } = self.get_affine_matrix(attrs.affine_index());

        let half_width = bbox_w / 2;
        let half_height = bbox_h / 2;
        // A mosaic object samples the first line of its block (not above
        // its own top), and below, the first pixel of each block.
        let sample_y = (screen_y - screen_y % mosaic_h).max(ref_y);
        let iy = sample_y - (ref_y + half_height);
        let texture = |screen_x: i32| {
            let ix = screen_x - (ref_x + half_width);
            (pa * ix + pb * iy + ((obj_w / 2) << 8), pc * ix + pd * iy + ((obj_h / 2) << 8))
        };
        let mut pixels = ref_x.max(0)..(ref_x + bbox_w).min(DISPLAY_WIDTH as i32);
        // Without mosaic, those inside the object are found once.
        let straight = mosaic_w == 1;
        if straight {
            let (at_x, at_y) = texture(0);
            pixels = within(within(pixels, at_x, pa, obj_w), at_y, pc, obj_h);
        }
        let (mut at_x, mut at_y) = texture(pixels.start);
        let (priority, window, sfx) = (attrs.2.priority() as u8, attrs.is_obj_window(), attrs.0.objmode() == ObjMode::Sfx);
        let bpp4 = matches!(pixel_format, PixelFormat::BPP4);
        let Some(vram) = self.vram.first_chunk::<VIDEO_RAM_SIZE>() else { return };
        let (colors, bank) = (self.palette_ram.objects(), palette_bank as usize * 16);
        let pixel = ObjPixel::new(0, priority, sfx);
        // An object has one pixel in a column: what is in front of it is known
        // before, and all are marked at the end.
        let mut behind = Covered::new();
        if !window {
            self.obj_priorities.iter().take(usize::from(priority) + 1).for_each(|set| behind.add(set));
        }
        let mut drawn = Covered::new();
        let tiles = vram.get((OVRAM - VRAM_ADDR) as usize..).and_then(|tiles| tiles.first_chunk());
        if straight && !window
            && let Some(tiles) = tiles
        {
            let row = AffineRow {
                at: (at_x, at_y),
                step: (pa, pc),
                tiles: tile_base - (OVRAM - VRAM_ADDR),
                // Both are powers of two.
                rows: (tile_array_width as u32 * tile_size as u32).trailing_zeros(),
                pixel,
            };
            let part = pixels.start as usize..pixels.end.max(pixels.start) as usize;
            if !bpp4 {
                row.draw(tiles, colors, part, &mut self.obj_buffer[..], &behind, &mut drawn);
            } else if let Some(colors) = colors.get(bank..).and_then(|colors| colors.first_chunk::<16>()) {
                row.draw(tiles, colors, part, &mut self.obj_buffer[..], &behind, &mut drawn);
            }
            pixels = 0..0;
        }
        for screen_x in pixels {
            let (x, y) = if straight { (at_x >> 8, at_y >> 8) } else {
                let (x, y) = texture((screen_x - screen_x % mosaic_w).max(ref_x));
                (x >> 8, y >> 8)
            };
            at_x += pa;
            at_y += pc;
            if !straight && !((0..obj_w).contains(&x) && (0..obj_h).contains(&y)) {
                continue;
            }
            let at = screen_x as usize;
            let (word, bit) = ((at / 32) & 7, 1 << (at % 32));
            if behind.0[word] & bit != 0 {
                continue;
            }
            let (x, y) = (x as u32, y as u32);
            let tile = tile_base + (x / 8 + y / 8 * tile_array_width as u32) * tile_size as u32;
            // Object tiles end before video RAM's 128 KiB do: the mask only
            // saves the bounds check.
            let byte = |address: u32| usize::from(vram[address as usize & (VIDEO_RAM_SIZE - 1)]);
            let index = if bpp4 {
                byte(tile + y % 8 * 4 + x % 8 / 2) >> (x % 2 * 4) & 15
            } else {
                byte(tile + y % 8 * 8 + x % 8)
            };
            if index != 0 {
                drawn.0[word] |= bit;
                if !window {
                    self.obj_buffer[at] = pixel.colored(colors[(bank + index) & 255] & 0x7fff);
                }
            }
        }
        if window {
            self.obj_window.add(&drawn);
        } else {
            self.obj_shown.add(&drawn);
            self.obj_priorities[usize::from(priority & 3)].add(&drawn);
        }
        self.alpha_objects |= !window && sfx && drawn.0 != [0; 8];
    }

    fn render_normal_obj(&mut self, attrs: ObjAttrs, _obj_num: usize) {
        let screen_y = self.regs.vcount as i32;
        let (mosaic_w, mosaic_h) = self.obj_mosaic(&attrs);

        let (ref_x, ref_y) = attrs.coords();
        let (obj_w, obj_h) = attrs.size();

        // skip this obj if not within its vertical bounds.
        if !(screen_y >= ref_y && screen_y < ref_y + obj_h) {
            return;
        }

        if attrs.0.objmode() == ObjMode::Forbidden {
            return;
        }

        let tile_base = OVRAM - VRAM_ADDR + 0x20 * (attrs.2.tile() as u32);
        if tile_base < self.obj_tiles_start() {
            return;
        }

        let (tile_size, pixel_format) = attrs.tile_format();
        let palette_bank = match pixel_format {
            PixelFormat::BPP4 => attrs.2.palette(),
            _ => 0u32,
        };

        let tile_array_width = match self.regs.dispcnt.obj_mapping() {
            ObjMapping::OneDimension => obj_w / 8,
            ObjMapping::TwoDimension => {
                if attrs.0.is_8bpp() {
                    16
                } else {
                    32
                }
            }
        };

        let sample_y = (screen_y - screen_y % mosaic_h).max(ref_y) - ref_y;
        let sprite_y = if attrs.1.v_flip() { obj_h - sample_y - 1 } else { sample_y };
        let row = ObjRow {
            x: ref_x,
            width: obj_w,
            tiles: tile_base + (sprite_y / 8 * tile_array_width) as u32 * tile_size as u32,
            line: (sprite_y & 7) as u32,
            bpp4: matches!(pixel_format, PixelFormat::BPP4),
            palette: 256 + palette_bank as usize * 16,
            h_flip: attrs.1.h_flip(),
            priority: attrs.2.priority() as u8,
            window: attrs.is_obj_window(),
            sfx: attrs.0.objmode() == ObjMode::Sfx,
        };
        if mosaic_w != 1 || !self.draw_obj_tiles(&row) {
            self.draw_obj_pixels(&row, mosaic_w);
        }
    }

    /// Whether an object with `priority` is behind the one shown at `x`.
    #[inline(always)]
    fn obj_hidden(&self, x: usize, priority: u8) -> bool {
        self.obj_shown.bits(x) & 1 != 0 && self.obj_buffer[x].priority() <= priority
    }

    /// An opaque pixel of an object, in the object window if `window`.
    #[inline(always)]
    fn put_obj_pixel(&mut self, x: usize, pixel: ObjPixel, window: bool) {
        if window {
            self.obj_window.set(x, 1);
        } else {
            self.obj_buffer[x] = pixel;
            self.obj_shown.set(x, 1);
            self.obj_priorities[usize::from(pixel.priority())].set(x, 1);
            self.alpha_objects |= pixel.alpha();
        }
    }

    /// Draw `row` a tile at a time, without mosaic. False: video RAM is not
    /// aligned (see [`vram_words`]).
    fn draw_obj_tiles(&mut self, row: &ObjRow) -> bool {
        let Some(vram) = vram_words(&self.vram) else { return false };
        // Object tiles end before video RAM's 128 KiB do: the mask only
        // saves the bounds check.
        let word = |address: u32| u32::from_le(vram[(address >> 2) as usize & (VIDEO_RAM_SIZE / 4 - 1)]);
        let tiles = row.width / 8;
        for column in 0..tiles {
            let x = row.x + column * 8;
            if x <= -8 {
                continue;
            }
            if x >= DISPLAY_WIDTH as i32 {
                break;
            }
            let tile = if row.h_flip { tiles - 1 - column } else { column } as u32;
            let (mut low, mut high);
            if row.bpp4 {
                (low, high) = (word(row.tiles + tile * 32 + row.line * 4), 0);
                if row.h_flip {
                    low = low.swap_bytes();
                    low = (low & 0x0f0f_0f0f) << 4 | (low & 0xf0f0_f0f0) >> 4;
                }
            } else {
                let at = row.tiles + tile * 64 + row.line * 8;
                (low, high) = (word(at), word(at + 4));
                if row.h_flip {
                    (low, high) = (high.swap_bytes(), low.swap_bytes());
                }
            }
            if low | high == 0 {
                continue;
            }
            let opaque = if row.bpp4 { opaque_nibbles(low) } else { opaque_bytes(low) | opaque_bytes(high) << 4 };
            // The screen position, and the tile's pixels left of the screen.
            let (at, cut) = (x.max(0) as usize, (-x).max(0) as usize);
            let todo = opaque >> cut & if at > DISPLAY_WIDTH - 8 { (1 << (DISPLAY_WIDTH - at)) - 1 } else { 0xff };
            if row.window {
                self.obj_window.set(at, todo);
                continue;
            }
            // The pixels not behind earlier objects.
            let mut front = todo;
            if self.obj_shown.bits(at) & todo != 0 {
                for set in self.obj_priorities.iter().take(usize::from(row.priority) + 1) {
                    front &= !set.bits(at);
                }
            }
            self.obj_shown.set(at, todo);
            self.obj_priorities[usize::from(row.priority & 3)].set(at, todo);
            self.alpha_objects |= row.sfx && todo != 0;
            let colors = self.palette_ram.objects();
            let pixel = ObjPixel::new(0, row.priority, row.sfx);
            if row.bpp4 && front == 0xff
                && let Some(out) = self.obj_buffer.get_mut(at..).and_then(|rest| rest.first_chunk_mut::<8>())
            {
                for (i, out) in out.iter_mut().enumerate() {
                    *out = pixel.colored(colors[(row.palette + (low >> (i * 4) & 15) as usize) & 255] & 0x7fff);
                }
                continue;
            }
            while front != 0 {
                let i = front.trailing_zeros() as usize;
                front &= front - 1;
                let out = &mut self.obj_buffer[at + i];
                let i = i + cut;
                let index = if row.bpp4 {
                    low >> (i * 4) & 15
                } else {
                    (if i < 4 { low } else { high }) >> (i % 4 * 8) & 0xff
                } as usize;
                *out = pixel.colored(colors[(row.palette + index) & 255] & 0x7fff);
            }
        }
        true
    }

    /// Draw `row` pixel by pixel, with horizontal mosaic of `mosaic_w`.
    fn draw_obj_pixels(&mut self, row: &ObjRow, mosaic_w: i32) {
        for screen_x in row.x.max(0)..(row.x + row.width).min(DISPLAY_WIDTH as i32) {
            if !row.window && self.obj_hidden(screen_x as usize, row.priority) {
                continue;
            }
            let sample_x = (screen_x - screen_x % mosaic_w).max(row.x) - row.x;
            let x = if row.h_flip { row.width - sample_x - 1 } else { sample_x } as u32;
            let index = if row.bpp4 {
                self.read_pixel_index_bpp4(row.tiles + x / 8 * 32, x % 8, row.line)
            } else {
                self.read_pixel_index_bpp8(row.tiles + x / 8 * 64, x % 8, row.line)
            };
            if index != 0 {
                let color = self.palette_ram.color(row.palette + index);
                let pixel = ObjPixel::new(color, row.priority, row.sfx);
                self.put_obj_pixel(screen_x as usize, pixel, row.window);
            }
        }
    }

    /// The lines object `obj` covers, from its raw attributes, or `None`
    /// when it is hidden.
    fn obj_lines(&self, obj: usize) -> Option<core::ops::Range<i32>> {
        // Object heights by shape (square, wide, tall, prohibited) and size.
        const HEIGHT: [[i32; 4]; 4] = [[8, 16, 32, 64], [8, 8, 16, 32], [16, 32, 32, 64], [8, 8, 8, 8]];
        let &[a0, a1, b0, b1] = self.oam.get(obj * 8..)?.first_chunk::<4>()?;
        let (attr0, attr1) = (u16::from_le_bytes([a0, a1]), u16::from_le_bytes([b0, b1]));
        let (affine, double) = (attr0 & 0x100 != 0, attr0 & 0x200 != 0);
        if !affine && double {
            return None; // hidden
        }
        let height = HEIGHT[usize::from(attr0 >> 14)][usize::from(attr1 >> 14)] << u32::from(affine && double);
        let mut y = i32::from(attr0 & 0xff);
        if y >= DISPLAY_HEIGHT as i32 {
            y -= 256;
        }
        Some(y..y + height)
    }

    /// For each line, which objects cover it (bit n = object n). A deferred
    /// renderer computes this once per frame, since its OAM is fixed.
    pub(in super::super) fn update_obj_lines(&mut self) {
        let mut masks = self.obj_line_masks.take().unwrap_or_else(|| Box::new([0; DISPLAY_HEIGHT]));
        masks.fill(0);
        for obj in 0..128 {
            if let Some(lines) = self.obj_lines(obj) {
                let first = lines.start.max(0) as usize;
                let end = lines.end.clamp(0, DISPLAY_HEIGHT as i32) as usize;
                for mask in masks.get_mut(first..end).unwrap_or_default() {
                    *mask |= 1 << obj;
                }
            }
        }
        self.obj_line_masks = Some(masks);
    }

    fn clear_objs(&mut self) {
        self.alpha_objects = false;
        (self.obj_shown, self.obj_window) = (Covered::new(), Covered::new());
        self.obj_priorities = [Covered::new(); 4];
    }

    pub(in super::super) fn render_objs(&mut self) {
        self.clear_objs();
        let line = self.regs.vcount as i32;
        let mut candidates = match &self.obj_line_masks {
            Some(masks) => masks.get(line as usize).copied().unwrap_or(0),
            None => u128::MAX,
        };
        let have_line_mask = self.obj_line_masks.is_some();
        // Objects in OAM order: earlier ones win at equal priority.
        while candidates != 0 {
            let obj_num = candidates.trailing_zeros() as usize;
            candidates &= candidates - 1;
            if !have_line_mask && !self.obj_lines(obj_num).is_some_and(|lines| lines.contains(&line)) {
                continue;
            }
            let obj = self.read_obj_attrs(obj_num);
            match obj.0.objtype() {
                ObjType::Hidden => continue,
                ObjType::Normal => self.render_normal_obj(obj, obj_num),
                ObjType::Affine | ObjType::AffineDoubleSize => self.render_affine_obj(obj, obj_num),
            }
        }
    }
}

bit_enum! {
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ObjMode: 2 {
    Normal = 0b00,
    Sfx = 0b01,
    Window = 0b10,
    Forbidden = 0b11,
}
}

impl From<u16> for ObjMode {
    fn from(v: u16) -> ObjMode {
        ObjMode::from_bits(v.into())
    }
}

bit_enum! {
#[derive(Debug, Copy, Clone, PartialEq)]
enum ObjType: 2 {
    Normal = 0b00,
    Affine = 0b01,
    Hidden = 0b10,
    AffineDoubleSize = 0b11,
}
}

impl From<u16> for ObjType {
    fn from(v: u16) -> ObjType {
        ObjType::from_bits(v.into())
    }
}

bitfield! {
    pub struct Attribute0(u16);
    u16;
    y_coord, _ : 7, 0;
    into ObjType, objtype, _: 9, 8;
    into ObjMode, objmode, _: 11, 10;
    pub mosaic, _: 12;
    is_8bpp, _: 13;
    shape, _: 15, 14;
}

bitfield! {
    pub struct Attribute1(u16);
    u16;
    x_coord, _ : 8, 0;
    h_flip, _: 12;
    v_flip, _: 13;
    size, _: 15, 14;
}

bitfield! {
    pub struct Attribute2(u16);
    u16;
    tile, _: 9, 0;
    priority, _: 11, 10;
    into u32, palette, _: 15, 12;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn within_matches_each_pixel() {
        for size in [8, 64, 1024] {
            for step in [-0x8000, -700, -256, -3, -1, 0, 1, 5, 256, 300, 0x7fff] {
                for at in (-0x5_0000..0x5_0000).step_by(977).chain([-1, 0, (size << 8) - 1, size << 8]) {
                    let pixels = within(3..240, at, step, size);
                    for x in 3..240 {
                        let inside = (0..size << 8).contains(&(at + step * x));
                        assert_eq!(pixels.contains(&x), inside, "{size} {step} {at} {x}");
                    }
                }
            }
        }
    }

    /// Lines drawn by the tile are as drawn pixel by pixel.
    #[test]
    fn object_tiles_match_the_pixels() {
        let mut seed = 0x3c6e_f372_fe94_f82bu64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed as u32
        };
        let mut renderer = Renderer::new(Gpu::new().regs);
        for row in renderer.vram.as_chunks_mut::<4>().0 {
            let empty = next() % 3 == 0;
            row.fill_with(|| if empty || next() % 3 == 0 { 0 } else { next() as u8 });
        }
        for index in 0..512 {
            renderer.palette_ram.write_16(index * 2, next() as u16);
        }
        let mut drawn = 0;
        for _ in 0..3000 {
            let rows: [ObjRow; 12] = core::array::from_fn(|_| {
                let bpp4 = next() % 2 == 0;
                ObjRow {
                    x: (next() % 320) as i32 - 70,
                    width: 8 << (next() % 4),
                    tiles: 0x1_0000 + next() % 1024 * 32,
                    line: next() % 8,
                    bpp4,
                    palette: 256 + if bpp4 { next() as usize % 16 * 16 } else { 0 },
                    h_flip: next() % 2 == 0,
                    priority: (next() % 4) as u8,
                    window: next() % 5 == 0,
                    sfx: next() % 5 == 0,
                }
            });
            let mut draw = |tiles: bool| {
                renderer.clear_objs();
                for row in &rows {
                    if tiles {
                        assert!(renderer.draw_obj_tiles(row));
                    } else {
                        renderer.draw_obj_pixels(row, 1);
                    }
                }
                let mut line = alloc::vec::Vec::new();
                renderer.obj_shown.each(|x| {
                    let pixel = renderer.obj_buffer[x];
                    line.push((x, pixel.color(), pixel.priority(), pixel.alpha()));
                });
                (line, renderer.obj_window.0, renderer.alpha_objects)
            };
            let (pixels, tiles) = (draw(false), draw(true));
            assert_eq!((&pixels.0, pixels.1), (&tiles.0, tiles.1));
            // Tiles also count a see-through object that is hidden.
            assert!(tiles.2 || !pixels.2);
            drawn += pixels.0.len();
        }
        assert!(drawn > 100_000);
    }
}
