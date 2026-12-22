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

/// Mix two colors per channel with 1/16-step weights (above 16 counts as
/// 16), saturating at 31. All three channels at once: green moves up to
/// bits 21..26, leaving each channel a lane of 10 or more bits that its
/// weighted sum (at most 31 * 16 * 2) cannot overflow.
const fn blend(upper: u16, lower: u16, upper_weight: u16, lower_weight: u16) -> u16 {
    const fn spread(color: u16) -> u32 {
        (color as u32 & 0x7c1f) | (color as u32 & 0x03e0) << 16
    }
    let upper_weight = if upper_weight > 16 { 16 } else { upper_weight } as u32;
    let lower_weight = if lower_weight > 16 { 16 } else { lower_weight } as u32;
    // Each lane's sum over 16, at bits 0, 10 and 21 (fraction bits of the
    // upper lanes land below them and are masked off).
    let sum = (spread(upper) * upper_weight + spread(lower) * lower_weight) >> 4;
    let over = (sum >> 5) & (1 | 1 << 10 | 1 << 21);
    let sum = (sum | over * 31) & 0x03e0_7c1f;
    (sum & 0x7c1f | (sum >> 16) & 0x03e0) as u16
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
        let y = self.regs.vcount as usize;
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

    /// The window flags of this line when [`paint_scanline`] can draw it,
    /// else `None`: the flags must be the same across the whole line (or
    /// there are no windows), and no color effect may apply to a background
    /// or the backdrop on top (effects off, out of the window, or no such
    /// first targets). Effects on objects on top are fine.
    ///
    /// [`paint_scanline`]: Self::paint_scanline
    pub(super) fn priority_layers(&self) -> Option<u16> {
        let flags = if self.regs.dispcnt.is_using_windows() { self.uniform_window_flags()? } else { 0x3f };
        let below_objects = self.regs.bldcnt.target1.bits() & !OBJ;
        let effects = flags & SFX != 0 && self.regs.bldcnt.mode != BlendMode::BldNone && below_objects != 0;
        (!effects).then_some(flags)
    }

    /// The window flags of this line if they are the same at every pixel
    /// (as [`window_flags`](Self::window_flags) would fill them).
    fn uniform_window_flags(&self) -> Option<u16> {
        if self.regs.dispcnt.enable_obj_window {
            return None;
        }
        let mut flags = self.regs.winout_flags.bits();
        let y = self.regs.vcount as usize;
        for (enabled, window) in [(self.regs.dispcnt.enable_window1, &self.regs.win1), (self.regs.dispcnt.enable_window0, &self.regs.win0)] {
            if enabled && window.contains_y(y) && window.left() < window.right() {
                if window.left() != 0 || window.right() != DISPLAY_WIDTH {
                    return None;
                }
                flags = window.flags.bits();
            }
        }
        Some(flags)
    }

    /// Draw a mode 0 line that [`priority_layers`](Self::priority_layers)
    /// allows, with its window flags `layers`: text backgrounds paint their
    /// opaque pixels straight into the row, then objects go over them by
    /// priority, blended with the layer under them where an effect applies.
    pub(super) fn paint_scanline(&mut self, layers: u16) {
        let backdrop = self.palette_ram.color(0);
        let mut backgrounds = [(0u16, 0usize); 4];
        let mut count = 0;
        for bg in 0..4 {
            if self.regs.dispcnt.enable_bg[bg] && layers & 1 << bg != 0 {
                backgrounds[count] = (self.regs.bgcnt[bg].priority, bg);
                count += 1;
            }
        }
        let backgrounds = &mut backgrounds[..count];
        backgrounds.sort_unstable();

        let y = self.regs.vcount as usize;
        // The front layer at each pixel: priority, and the index of its
        // layer bit above it (the backdrop, bit 5, at priority 4).
        let mut front = [4 | 5 << 4; DISPLAY_WIDTH];
        let row = output_row(&mut self.frame_buffer, &mut self.row, self.row_only, y);
        row.fill(backdrop);
        let objects = self.regs.dispcnt.enable_obj && layers & OBJ != 0;
        let horizontal_mosaic = self.regs.mosaic.bg_hsize() != 0;
        if backgrounds.iter().any(|&(_, bg)| self.regs.bgcnt[bg].mosaic && horizontal_mosaic) {
            for &(priority, bg) in backgrounds.iter().rev() {
                text_bg_pixels(&self.regs, &self.vram, &self.palette_ram, bg, |x, color| {
                    if let Some(pixel) = row.get_mut(x) {
                        *pixel = color;
                        if objects {
                            front[x] = priority as u8 | (bg as u8) << 4;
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
                            front[x] = priority as u8 | (bg as u8) << 4;
                        }
                    }
                });
                if covered.full() {
                    break;
                }
            }
        }
        if !objects {
            return;
        }
        // Effects on objects on top, as in `blend_scanline`.
        let mode = self.regs.bldcnt.mode;
        let target2 = self.regs.bldcnt.target2.bits();
        let (eva, evb, evy) = (self.regs.bldalpha.eva, self.regs.bldalpha.evb, self.regs.bldy);
        let effects = layers & SFX != 0 && mode != BlendMode::BldNone && self.regs.bldcnt.target1.bits() & OBJ != 0;
        if !effects && !self.alpha_objects {
            for ((pixel, &front), object) in row.iter_mut().zip(front.iter()).zip(self.obj_buffer.iter()) {
                if object.color.0 != TRANSPARENT && object.priority as u8 <= front & 15 {
                    *pixel = object.color.0;
                }
            }
            return;
        }
        for ((pixel, &front), object) in row.iter_mut().zip(front.iter()).zip(self.obj_buffer.iter()) {
            if object.color.0 == TRANSPARENT || object.priority as u8 > front & 15 {
                continue;
            }
            let (color, below, below_bit) = (object.color.0, *pixel, 1u16 << (front >> 4));
            *pixel = if object.alpha && target2 & below_bit != 0 {
                blend(color, below, eva, evb)
            } else if effects {
                match mode {
                    BlendMode::BldAlpha if target2 & below_bit != 0 => blend(color, below, eva, evb),
                    BlendMode::BldWhite => blend(color, 0x7fff, 16 - evy, evy),
                    BlendMode::BldBlack => blend(color, 0, 16 - evy, evy),
                    _ => color,
                }
            } else {
                color
            };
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
        let y = self.regs.vcount as usize;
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
        let y = self.regs.vcount as usize;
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
    use super::*;

    /// Wherever `priority_layers` lets a line skip the general path, the
    /// priority-only path draws it the same, windows and effects included.
    #[test]
    fn priority_path_matches_the_general_path() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed as u32
        };
        let mut renderer = Renderer::new(Gpu::new().regs);
        for byte in renderer.vram.iter_mut() {
            *byte = if next() % 4 == 0 { 0 } else { next() as u8 };
        }
        for index in 0..512 {
            renderer.palette_ram.write_16(index * 2, next() as u16);
        }
        for byte in renderer.oam.iter_mut() {
            *byte = next() as u8;
        }
        let (mut fast, mut hiding, mut object_effects) = (0, 0, 0);
        for _ in 0..4000 {
            let regs = &mut renderer.regs;
            // Mode 0, all backgrounds, objects, windows as drawn.
            regs.dispcnt.write(0x1f00 | (next() as u16 & 0xe040));
            for bg in 0..4 {
                regs.bgcnt[bg].write(next() as u16 & !0x40);
                regs.bg_hofs[bg] = next() as u16 & 0x1ff;
                regs.bg_vofs[bg] = next() as u16 & 0x1ff;
            }
            // Window 0 often the whole width; window 1 often off this line.
            regs.win0 = Window { left: 0, right: 240, top: 0, bottom: 160, flags: WindowFlags::from_bits_truncate(next() as u16 & 0x3f) };
            if next() % 3 == 0 {
                (regs.win0.left, regs.win0.right) = (next() as u8, next() as u8);
            }
            regs.win1 = Window { left: next() as u8, right: next() as u8, top: 200, bottom: 210, flags: WindowFlags::from_bits_truncate(next() as u16) };
            regs.winout_flags = WindowFlags::from_bits_truncate(next() as u16 & 0x3f);
            // No first targets, objects only (with mode and second targets),
            // or anything.
            regs.bldcnt.write(next() as u16 & [0x3fe0, 0x3fd0, 0x3fff][next() as usize % 3]);
            regs.bldalpha.write(next() as u16 & 0x1f1f);
            regs.bldy = (next() as u16 & 31).min(16);
            regs.vcount = next() % 160;
            // As `render_scanline` does before drawing objects.
            renderer.obj_buffer.fill(ObjBufferEntry::default());
            renderer.render_objs();
            let Some(layers) = renderer.priority_layers() else { continue };
            fast += 1;
            hiding += usize::from(layers & 0x1f != 0x1f);
            let blending = renderer.regs.bldcnt.mode != BlendMode::BldNone && renderer.regs.bldcnt.target1.bits() & OBJ != 0;
            object_effects += usize::from(renderer.alpha_objects || blending);
            let y = renderer.regs.vcount as usize;
            let line = y * DISPLAY_WIDTH..(y + 1) * DISPLAY_WIDTH;
            renderer.paint_scanline(layers);
            let painted = renderer.frame_buffer[line.clone()].to_vec();
            renderer.blend_scanline();
            assert_eq!(painted, &renderer.frame_buffer[line], "layers {layers:#x}");
        }
        assert!(fast > 100 && hiding > 50 && object_effects > 100, "fast {fast}, hiding {hiding}, object effects {object_effects}");
    }

    #[test]
    fn blend_saturates_each_channel() {
        assert_eq!(blend(0x7fff, 0x7fff, 16, 16), 0x7fff);
        assert_eq!(blend(0x001f, 0, 8, 0), 0x000f);
        assert_eq!(blend(0x7c00, 0x03e0, 16, 16), 0x7fe0);
        // Every channel value and weight against the per-channel rule.
        for shift in [0, 5, 10] {
            for (a, b) in (0..32u16).flat_map(|a| (0..32u16).map(move |b| (a, b))) {
                for (wa, wb) in (0..32u16).flat_map(|wa| (0..32u16).map(move |wb| (wa, wb))) {
                    let expected = ((a * wa.min(16) + b * wb.min(16)) >> 4).min(31) << shift;
                    // The other channels at full, to catch carries between lanes.
                    let rest = 0x7fff & !(31 << shift);
                    let got = blend(a << shift | rest, b << shift | rest, wa, wb);
                    assert_eq!(got & 31 << shift, expected, "{a} {b} {wa} {wb} at {shift}");
                }
            }
        }
    }
}
