// SPDX-License-Identifier: MIT
// Copyright (c) 2019 Michel Heily
// Adapted from RustBoyAdvance-NG. See LICENSE-RustBoyAdvance.

use super::super::regs::*;
use super::super::*;
use bitfield::bitfield;

use crate::bits::bit_enum;

const OVRAM: u32 = 0x0601_0000;
const PALRAM_OFS_FG: u32 = 0x200;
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

        let affine_matrix = self.get_affine_matrix(attrs.affine_index());

        let half_width = bbox_w / 2;
        let half_height = bbox_h / 2;
        let screen_width = DISPLAY_WIDTH as i32;
        // A mosaic object samples the first line of its block (not above
        // its own top), and below, the first pixel of each block.
        let sample_y = (screen_y - screen_y % mosaic_h).max(ref_y);
        let iy = sample_y - (ref_y + half_height);

        macro_rules! render_loop {
            ($read_pixel_index_fn:ident) => {
                for ix in (-half_width)..(half_width) {
                    let screen_x = ref_x + half_width + ix;
                    if screen_x < 0 {
                        continue;
                    }
                    if screen_x >= screen_width {
                        break;
                    }
                    if self.obj_buffer_get(screen_x as usize).priority <= attrs.2.priority()
                        && !attrs.is_obj_window()
                    {
                        continue;
                    }

                    // `screen_x >= ref_x` here, so without mosaic no divide.
                    let sample_x = if mosaic_w == 1 { screen_x } else { (screen_x - screen_x % mosaic_w).max(ref_x) };
                    let ix = sample_x - (ref_x + half_width);
                    let transformed_x = (affine_matrix.pa * ix + affine_matrix.pb * iy) >> 8;
                    let transformed_y = (affine_matrix.pc * ix + affine_matrix.pd * iy) >> 8;
                    let texture_x = transformed_x + obj_w / 2;
                    let texture_y = transformed_y + obj_h / 2;
                    if texture_x >= 0 && texture_x < obj_w && texture_y >= 0 && texture_y < obj_h {
                        let (texture_x, texture_y) = (texture_x as u32, texture_y as u32);
                        let tile_x = texture_x % 8;
                        let tile_y = texture_y % 8;
                        let tile_addr = tile_base
                            + index2d!(u32, texture_x / 8, texture_y / 8, tile_array_width)
                                * (tile_size as u32);
                        let pixel_index =
                            self.$read_pixel_index_fn(tile_addr, tile_x as u32, tile_y as u32);
                        let pixel_color =
                            self.get_palette_color(pixel_index as u32, palette_bank, PALRAM_OFS_FG);
                        if pixel_color != Rgb15::TRANSPARENT {
                            self.write_obj_pixel(screen_x as usize, pixel_color, &attrs);
                        }
                    }
                }
            };
        }

        match pixel_format {
            PixelFormat::BPP4 => render_loop!(read_pixel_index_bpp4),
            PixelFormat::BPP8 => render_loop!(read_pixel_index_bpp8),
        }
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

        // render the pixels
        let first_x = ref_x.max(0);
        let end_x = (ref_x + obj_w).min(DISPLAY_WIDTH as i32);
        let sample_y = (screen_y - screen_y % mosaic_h).max(ref_y) - ref_y;
        let sprite_y = if attrs.1.v_flip() { obj_h - sample_y - 1 } else { sample_y };
        let tile_y = (sprite_y & 7) as u32;
        let tile_row_base =
            tile_base + (sprite_y / 8 * tile_array_width) as u32 * tile_size as u32;
        let h_flip = attrs.1.h_flip();
        let priority = attrs.2.priority();
        let window = attrs.is_obj_window();

        macro_rules! render_loop {
            ($read_pixel_index_fn:ident) => {
                for screen_x in first_x..end_x {
                    if !window && self.obj_buffer_get(screen_x as usize).priority <= priority {
                        continue;
                    }
                    let sample_x = if mosaic_w == 1 {
                        screen_x - ref_x
                    } else {
                        (screen_x - screen_x % mosaic_w).max(ref_x) - ref_x
                    };
                    let sprite_x = if h_flip { obj_w - sample_x - 1 } else { sample_x } as u32;
                    let tile_addr = tile_row_base + (sprite_x >> 3) * tile_size as u32;
                    let pixel_index = self.$read_pixel_index_fn(tile_addr, sprite_x & 7, tile_y);
                    let pixel_color =
                        self.get_palette_color(pixel_index as u32, palette_bank, PALRAM_OFS_FG);
                    if pixel_color != Rgb15::TRANSPARENT {
                        self.write_obj_pixel(
                            screen_x as usize,
                            pixel_color,
                            &attrs,
                        );
                    }
                }
            };
        }

        match pixel_format {
            PixelFormat::BPP4 => render_loop!(read_pixel_index_bpp4),
            PixelFormat::BPP8 => render_loop!(read_pixel_index_bpp8),
        }
    }

    fn write_obj_pixel(&mut self, x: usize, pixel_color: Rgb15, attrs: &ObjAttrs) {
        let current_obj = self.obj_buffer_get_mut(x);
        let obj_mode = attrs.0.objmode();
        match obj_mode {
            ObjMode::Normal | ObjMode::Sfx => {
                current_obj.color = pixel_color;
                current_obj.priority = attrs.2.priority();
                current_obj.alpha = obj_mode == ObjMode::Sfx;
                self.alpha_objects |= obj_mode == ObjMode::Sfx;
            }
            ObjMode::Window => {
                current_obj.window = true;
            }
            ObjMode::Forbidden => unreachable!(),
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

    pub(in super::super) fn render_objs(&mut self) {
        self.alpha_objects = false;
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
