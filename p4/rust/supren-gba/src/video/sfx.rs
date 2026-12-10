/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Scanline composition: layer priority, windows and color special effects.
//!
//! Follows the rules of RustBoyAdvance-NG's compositor (MIT, see
//! LICENSE-RustBoyAdvance), restructured to work on plain 15-bit colors and
//! layer bit masks with the window decided once per scanline.

use super::regs::*;
use super::render::text::{Covered, text_bg_behind, text_bg_pixels};
use super::*;

/// Layer bits, as used by BLDCNT and the window control registers.
const OBJ: u16 = 1 << 4;
const BACKDROP: u16 = 1 << 5;
const SFX: u16 = 1 << 5;
const TRANSPARENT: u16 = Rgb15::TRANSPARENT.0;

/// One candidate layer for a pixel: color, priority (lower is in front)
/// and its layer bit.
#[derive(Clone, Copy)]
struct Layer {
    color: u16,
    priority: u16,
    bit: u16,
}

/// Mix two colors per channel with 1/16-step weights, saturating at 31.
const fn blend(upper: u16, lower: u16, upper_weight: u16, lower_weight: u16) -> u16 {
    let mut result = 0;
    let mut shift = 0;
    while shift < 15 {
        let a = (upper >> shift) & 31;
        let b = (lower >> shift) & 31;
        let channel = (a * upper_weight + b * lower_weight) >> 4;
        result |= if channel > 31 { 31 } else { channel } << shift;
        shift += 5;
    }
    result
}

impl Renderer {
    /// Compose backgrounds `bg_start..=bg_end`, objects and the backdrop into
    /// the frame buffer row for the current scanline.
    ///
    /// Backgrounds are painted back to front into the two front-most layers
    /// per pixel; objects are then placed by their priority; one last pass
    /// applies the color effects.
    pub fn finalize_scanline(&mut self, bg_start: usize, bg_end: usize) {
        let backdrop = self.palette_ram.color(0);

        // Enabled backgrounds in drawing order: priority, then number.
        let mut backgrounds = [(0u16, 0usize); 4];
        let mut count = 0;
        for bg in bg_start..=bg_end.min(3) {
            if self.regs.dispcnt.enable_bg[bg] {
                backgrounds[count] = (self.regs.bgcnt[bg].priority, bg);
                count += 1;
            }
        }
        let backgrounds = &mut backgrounds[..count];
        backgrounds.sort_unstable();

        let objects = self.regs.dispcnt.enable_obj;
        let y = self.regs.vcount;
        let effects = self.regs.dispcnt.is_using_windows()
            || self.regs.bldcnt.mode != BlendMode::BldNone
            || (objects && self.alpha_objects);
        if !effects {
            // The common case: only priority decides each pixel, so paint the
            // layers back to front straight into the row.
            let row = output_row(&mut self.frame_buffer, &mut self.row, self.row_only, y);
            row.fill(backdrop);
            let mut front = [4u8; DISPLAY_WIDTH];
            for &(priority, bg) in backgrounds.iter().rev() {
                for ((pixel, front), color) in row.iter_mut().zip(front.iter_mut()).zip(&self.bg_line[bg & 3]) {
                    if color.0 != TRANSPARENT {
                        *pixel = color.0;
                        *front = priority as u8;
                    }
                }
            }
            if objects {
                for ((pixel, &front), object) in row.iter_mut().zip(front.iter()).zip(self.obj_buffer.iter()) {
                    if object.color.0 != TRANSPARENT && object.priority as u8 <= front {
                        *pixel = object.color.0;
                    }
                }
            }
            return;
        }

        let mut flags = [0x3f; DISPLAY_WIDTH];
        self.window_flags(&mut flags);
        let mut top = [Layer { color: backdrop, priority: 4, bit: BACKDROP }; DISPLAY_WIDTH];
        let mut bottom = [Layer { color: backdrop, priority: 4, bit: BACKDROP }; DISPLAY_WIDTH];
        for &(priority, bg) in backgrounds.iter().rev() {
            let bit = 1 << (bg & 3);
            let line = &self.bg_line[bg & 3];
            for (((top, bottom), &window), color) in top.iter_mut().zip(bottom.iter_mut()).zip(flags.iter()).zip(line) {
                if color.0 != TRANSPARENT && window & bit != 0 {
                    *bottom = *top;
                    *top = Layer { color: color.0, priority, bit };
                }
            }
        }

        if objects {
            for (((top, bottom), &window), object) in top.iter_mut().zip(bottom.iter_mut()).zip(flags.iter()).zip(self.obj_buffer.iter()) {
                if window & OBJ == 0 || object.color.0 == TRANSPARENT {
                    continue;
                }
                let layer = Layer { color: object.color.0, priority: object.priority, bit: OBJ };
                if layer.priority <= top.priority {
                    *bottom = *top;
                    *top = layer;
                } else if layer.priority <= bottom.priority {
                    *bottom = layer;
                }
            }
        }

        let mode = self.regs.bldcnt.mode;
        let target1 = self.regs.bldcnt.target1.bits();
        let target2 = self.regs.bldcnt.target2.bits();
        let (eva, evb, evy) = (self.regs.bldalpha.eva, self.regs.bldalpha.evb, self.regs.bldy);
        let row = output_row(&mut self.frame_buffer, &mut self.row, self.row_only, y);
        for ((((pixel, top), bottom), &window), object) in
            row.iter_mut().zip(top.iter()).zip(bottom.iter()).zip(flags.iter()).zip(self.obj_buffer.iter())
        {
            *pixel = if top.bit == OBJ && object.alpha && target2 & bottom.bit != 0 {
                blend(top.color, bottom.color, eva, evb)
            } else if window & SFX != 0 && mode != BlendMode::BldNone && target1 & top.bit != 0 {
                match mode {
                    BlendMode::BldAlpha if target2 & bottom.bit != 0 => blend(top.color, bottom.color, eva, evb),
                    BlendMode::BldWhite => blend(top.color, 0x7fff, 16 - evy, evy),
                    BlendMode::BldBlack => blend(top.color, 0, 16 - evy, evy),
                    _ => top.color,
                }
            } else {
                top.color
            };
        }
    }

    /// Whether this line needs only priority to decide each pixel: no
    /// windows, no color effects and no semi-transparent objects. Objects
    /// must already be drawn.
    pub(super) fn priority_only(&self) -> bool {
        !self.regs.dispcnt.is_using_windows()
            && self.regs.bldcnt.mode == BlendMode::BldNone
            && !(self.regs.dispcnt.enable_obj && self.alpha_objects)
    }

    /// Draw a mode 0 line that is [`priority_only`](Self::priority_only):
    /// text backgrounds paint their opaque pixels straight into the row,
    /// back to front, then objects go over them by priority.
    pub(super) fn paint_scanline(&mut self) {
        let backdrop = self.palette_ram.color(0);
        let mut backgrounds = [(0u16, 0usize); 4];
        let mut count = 0;
        for bg in 0..4 {
            if self.regs.dispcnt.enable_bg[bg] {
                backgrounds[count] = (self.regs.bgcnt[bg].priority, bg);
                count += 1;
            }
        }
        let backgrounds = &mut backgrounds[..count];
        backgrounds.sort_unstable();

        let y = self.regs.vcount;
        let mut front = [4u8; DISPLAY_WIDTH];
        let row = output_row(&mut self.frame_buffer, &mut self.row, self.row_only, y);
        row.fill(backdrop);
        let objects = self.regs.dispcnt.enable_obj;
        let horizontal_mosaic = self.regs.mosaic.bg_hsize() != 0;
        if backgrounds.iter().any(|&(_, bg)| self.regs.bgcnt[bg].mosaic && horizontal_mosaic) {
            for &(priority, bg) in backgrounds.iter().rev() {
                text_bg_pixels(&self.regs, &self.vram, &self.palette_ram, bg, |x, color| {
                    if let Some(pixel) = row.get_mut(x) {
                        *pixel = color;
                        if objects {
                            front[x] = priority as u8;
                        }
                    }
                });
            }
        } else {
            // Front to back: each pixel is painted once, by the front-most
            // opaque background, and tiles already hidden are skipped.
            let mut covered = Covered::new();
            for &(priority, bg) in backgrounds.iter() {
                let line = if self.regs.bgcnt[bg].mosaic {
                    let block_h = self.regs.mosaic.bg_vsize() + 1;
                    y as u32 / block_h * block_h
                } else {
                    y as u32
                };
                text_bg_behind(&self.regs, &self.vram, &self.palette_ram, bg, line, &mut covered, |x, color| {
                    if let Some(pixel) = row.get_mut(x) {
                        *pixel = color;
                        if objects {
                            front[x] = priority as u8;
                        }
                    }
                });
                if covered.full() {
                    break;
                }
            }
        }
        if objects {
            for ((pixel, &front), object) in row.iter_mut().zip(front.iter()).zip(self.obj_buffer.iter()) {
                if object.color.0 != TRANSPARENT && object.priority as u8 <= front {
                    *pixel = object.color.0;
                }
            }
        }
    }

    /// Draw a mode 0 line with windows or color effects: text backgrounds
    /// paint into the two front-most layers per pixel (each packed into a
    /// word), objects go in by priority, then the effects apply.
    pub(super) fn blend_scanline(&mut self) {
        // color | priority << 16 | layer bit << 24
        const fn pack(color: u16, priority: u16, bit: u16) -> u32 {
            color as u32 | (priority as u32) << 16 | (bit as u32) << 24
        }
        let backdrop = self.palette_ram.color(0);
        let mut backgrounds = [(0u16, 0usize); 4];
        let mut count = 0;
        for bg in 0..4 {
            if self.regs.dispcnt.enable_bg[bg] {
                backgrounds[count] = (self.regs.bgcnt[bg].priority, bg);
                count += 1;
            }
        }
        let backgrounds = &mut backgrounds[..count];
        backgrounds.sort_unstable();

        let mut flags = [0x3f; DISPLAY_WIDTH];
        self.window_flags(&mut flags);
        let windowed = self.regs.dispcnt.is_using_windows();
        let mut top = [pack(backdrop, 4, BACKDROP); DISPLAY_WIDTH];
        let mut bottom = [pack(backdrop, 4, BACKDROP); DISPLAY_WIDTH];
        for &(priority, bg) in backgrounds.iter().rev() {
            let bit = 1u16 << bg;
            text_bg_pixels(&self.regs, &self.vram, &self.palette_ram, bg, |x, color| {
                if let (Some(top), Some(bottom), Some(&window)) = (top.get_mut(x), bottom.get_mut(x), flags.get(x))
                    && (!windowed || window & bit != 0)
                {
                    *bottom = *top;
                    *top = pack(color, priority, bit);
                }
            });
        }
        if self.regs.dispcnt.enable_obj {
            for (((top, bottom), &window), object) in top.iter_mut().zip(bottom.iter_mut()).zip(flags.iter()).zip(self.obj_buffer.iter()) {
                if window & OBJ == 0 || object.color.0 == TRANSPARENT {
                    continue;
                }
                let layer = pack(object.color.0, object.priority, OBJ);
                if object.priority <= (*top >> 16 & 0xff) as u16 {
                    *bottom = *top;
                    *top = layer;
                } else if object.priority <= (*bottom >> 16 & 0xff) as u16 {
                    *bottom = layer;
                }
            }
        }

        let mode = self.regs.bldcnt.mode;
        let target1 = self.regs.bldcnt.target1.bits();
        let target2 = self.regs.bldcnt.target2.bits();
        let (eva, evb, evy) = (self.regs.bldalpha.eva, self.regs.bldalpha.evb, self.regs.bldy);
        let y = self.regs.vcount;
        let row = output_row(&mut self.frame_buffer, &mut self.row, self.row_only, y);
        for ((((pixel, &top), &bottom), &window), object) in
            row.iter_mut().zip(top.iter()).zip(bottom.iter()).zip(flags.iter()).zip(self.obj_buffer.iter())
        {
            let (top_color, top_bit) = (top as u16, (top >> 24) as u16);
            let (bottom_color, bottom_bit) = (bottom as u16, (bottom >> 24) as u16);
            *pixel = if top_bit == OBJ && object.alpha && target2 & bottom_bit != 0 {
                blend(top_color, bottom_color, eva, evb)
            } else if window & SFX != 0 && mode != BlendMode::BldNone && target1 & top_bit != 0 {
                match mode {
                    BlendMode::BldAlpha if target2 & bottom_bit != 0 => blend(top_color, bottom_color, eva, evb),
                    BlendMode::BldWhite => blend(top_color, 0x7fff, 16 - evy, evy),
                    BlendMode::BldBlack => blend(top_color, 0, 16 - evy, evy),
                    _ => top_color,
                }
            } else {
                top_color
            };
        }
    }

    /// The window control bits in effect at each pixel of this scanline.
    /// Window 0 wins over window 1, which wins over the object window, and
    /// the outside window covers the rest.
    fn window_flags(&self, flags: &mut [u16; DISPLAY_WIDTH]) {
        if !self.regs.dispcnt.is_using_windows() {
            flags.fill(0x3f);
            return;
        }
        flags.fill(self.regs.winout_flags.bits());
        if self.regs.dispcnt.enable_obj_window {
            let inside = self.regs.winobj_flags.bits();
            for (flag, object) in flags.iter_mut().zip(self.obj_buffer.iter()) {
                if object.window {
                    *flag = inside;
                }
            }
        }
        let y = self.regs.vcount;
        for (enabled, window) in [(self.regs.dispcnt.enable_window1, &self.regs.win1), (self.regs.dispcnt.enable_window0, &self.regs.win0)] {
            if enabled && window.contains_y(y) {
                let span = flags.get_mut(window.left()..window.right()).unwrap_or_default();
                span.fill(window.flags.bits());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::blend;

    #[test]
    fn blend_saturates_each_channel() {
        assert_eq!(blend(0x7fff, 0x7fff, 16, 16), 0x7fff);
        assert_eq!(blend(0x001f, 0, 8, 0), 0x000f);
        assert_eq!(blend(0x7c00, 0x03e0, 16, 16), 0x7fe0);
    }
}
