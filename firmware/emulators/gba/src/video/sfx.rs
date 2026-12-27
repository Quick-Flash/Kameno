/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Scanline composition: layer priority, windows and color special effects.
//!
//! Follows the rules of RustBoyAdvance-NG's compositor (MIT, see
//! LICENSE-RustBoyAdvance), restructured to work on plain 15-bit colors and
//! layer bit masks with the window decided once per scanline.

use super::regs::*;
use super::render::text::{Covered, affine_bg_tiles, bitmap_tiles, text_bg_tiles, vram_words};
use super::*;
use kameno_pie::{ONES, Pixels, Tiles, WHITE, ZERO, flat, flat_mut};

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
    let sum = (sum | (over * 31)) & 0x03e0_7c1f;
    (sum & 0x7c1f | (sum >> 16) & 0x03e0) as u16
}

/// What [`Renderer::compose_scanline`] works on, kept off the stacks.
pub(super) struct Work {
    tiles: Tiles,
    /// The background being laid down, and as its effect leaves it.
    layer: Line,
    colors: Line,
    /// Masks: where windows hide it, and where they hold off effects.
    hidden: Line,
    plain: Line,
    /// Each pixel's front layer so far, before effects, and a mask of those
    /// that a layer in front may mix with (its "second target").
    raw: Line,
    seconds: Line,
}

impl Work {
    pub(super) const fn new() -> Self {
        Self { tiles: [Pixels([0; 8]); 31], layer: ZERO, colors: ZERO, hidden: ZERO, plain: ZERO, raw: ZERO, seconds: ZERO }
    }
}

impl LineRegisters {
    /// The backgrounds that the mode has.
    fn backgrounds(&self) -> core::ops::Range<usize> {
        match self.dispcnt.mode {
            0 => 0..4,
            1 => 0..3,
            2 => 2..4,
            _ => 2..3,
        }
    }

    /// Whether background `bg` of modes 0 to 2 can turn and scale.
    fn is_affine(&self, bg: usize) -> bool {
        matches!((self.dispcnt.mode, bg), (1, 2) | (2, _))
    }

    /// The line background `bg` shows here, with its vertical mosaic.
    fn mosaic_line(&self, bg: usize) -> u32 {
        if !self.bgcnt[bg].mosaic {
            return self.vcount;
        }
        let height = self.mosaic.bg_vsize() + 1;
        self.vcount / height * height
    }
}

/// [`window_flags`](Renderer::window_flags) the other way around: for each
/// flag bit, the pixels that have it.
fn window_masks(regs: &LineRegisters, obj_window: &Covered) -> [Covered; 6] {
    let fill = |flags: u16, bit: usize| if flags & 1 << bit != 0 { !0u32 } else { 0 };
    let outside = regs.winout_flags.bits();
    let mut masks: [Covered; 6] = core::array::from_fn(|bit| Covered([fill(outside, bit); 8]));
    let mut apply = |inside: &Covered, flags: u16| {
        for (bit, mask) in masks.iter_mut().enumerate() {
            let value = fill(flags, bit);
            for (word, inside) in mask.0.iter_mut().zip(inside.0) {
                *word = *word & !inside | value & inside;
            }
        }
    };
    if regs.dispcnt.enable_obj_window {
        apply(obj_window, regs.winobj_flags.bits());
    }
    let y = regs.vcount as usize;
    for (enabled, window) in [(regs.dispcnt.enable_window1, &regs.win1), (regs.dispcnt.enable_window0, &regs.win0)] {
        if enabled && window.contains_y(y) && window.left() < window.right() {
            // The bits from `x` up, of the word that starts at `at`.
            let from = |x: usize, at: usize| if x >= at + 32 { 0 } else { !0u32 << x.saturating_sub(at) };
            let inside = core::array::from_fn(|word| from(window.left(), word * 32) & !from(window.right(), word * 32));
            apply(&Covered(inside), window.flags.bits());
        }
    }
    masks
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
                self.obj_shown.each(|x| {
                    let object = &self.obj_buffer[x];
                    if object.priority() <= front[x] {
                        row[x] = object.color();
                    }
                });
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
            self.obj_shown.each(|x| {
                if flags[x] & OBJ == 0 {
                    return;
                }
                let (object, top, bottom) = (&self.obj_buffer[x], &mut top[x], &mut bottom[x]);
                let layer = Layer { color: object.color(), priority: u16::from(object.priority()), bit: OBJ };
                if layer.priority <= top.priority {
                    *bottom = *top;
                    *top = layer;
                } else if layer.priority <= bottom.priority {
                    *bottom = layer;
                }
            });
        }

        let mode = self.regs.bldcnt.mode;
        let target1 = self.regs.bldcnt.target1.bits();
        let target2 = self.regs.bldcnt.target2.bits();
        let (eva, evb, evy) = (self.regs.bldalpha.eva, self.regs.bldalpha.evb, self.regs.bldy);
        let row = output_row(&mut self.frame_buffer, &mut self.row, self.row_only, y);
        for ((((pixel, top), bottom), &window), object) in
            row.iter_mut().zip(top.iter()).zip(bottom.iter()).zip(flags.iter()).zip(self.obj_buffer.iter())
        {
            *pixel = if top.bit == OBJ && object.alpha() && target2 & bottom.bit != 0 {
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

    /// Draw a line layer by layer: slow, but it does all the
    /// hardware does. Horizontal mosaic needs it, and the tests compare the
    /// fast paths with it.
    #[inline(never)]
    pub(super) fn layer_scanline(&mut self) {
        let backgrounds = self.regs.backgrounds();
        for bg in backgrounds.clone() {
            if !self.regs.dispcnt.enable_bg[bg] {
                continue;
            }
            match self.regs.dispcnt.mode {
                3 => self.render_mode3(bg),
                4 => self.render_mode4(bg),
                5 => self.render_mode5(bg),
                _ if self.regs.is_affine(bg) => self.render_aff_bg(bg),
                _ => self.render_reg_bg(bg),
            }
        }
        self.finalize_scanline(backgrounds.start, backgrounds.end - 1);
    }

    /// Whether an enabled background repeats pixels sideways, which
    /// [`compose_scanline`](Self::compose_scanline) does not draw.
    pub(super) fn horizontal_mosaic(&self) -> bool {
        self.regs.mosaic.bg_hsize() != 0 && (0..4).any(|bg| self.regs.dispcnt.enable_bg[bg] && self.regs.bgcnt[bg].mosaic)
    }

    /// Draw a line without horizontal mosaic as
    /// [`layer_scanline`](Self::layer_scanline) does, eight pixels at a time.
    ///
    /// Layers go down back to front, each over all before it. An effect needs
    /// only the layer in front and the one under it, so it is applied as each
    /// goes down, to the layer under it as it was before its own effect.
    #[inline(never)]
    pub(super) fn compose_scanline(&mut self) {
        let Some(vram) = vram_words(&self.vram) else { return };
        let (regs, palette) = (&self.regs, &self.palette_ram);
        let Work { tiles, layer, colors, hidden, plain, raw, seconds } = &mut *self.work;
        let shown = &mut *self.row;

        let windowed = regs.dispcnt.is_using_windows();
        let windows = if windowed { window_masks(regs, &self.obj_window) } else { [Covered([!0; 8]); 6] };
        let mode = regs.bldcnt.mode;
        let (eva, evb, evy) = (regs.bldalpha.eva.min(16), regs.bldalpha.evb.min(16), regs.bldy);
        // Games leave effects on at weights that change nothing.
        let nothing = match mode {
            BlendMode::BldNone => true,
            BlendMode::BldAlpha => eva >= 16 && evb == 0,
            BlendMode::BldWhite | BlendMode::BldBlack => evy == 0,
        };
        let target1 = if nothing || windows[5].0 == [0; 8] { 0 } else { regs.bldcnt.target1.bits() };
        let target2 = regs.bldcnt.target2.bits();
        let objects = Covered(core::array::from_fn(|i| if regs.dispcnt.enable_obj { self.obj_shown.0[i] & windows[4].0[i] } else { 0 }));
        let any_object = objects.0 != [0; 8];
        // The enabled layers but objects, and those an effect can mix in.
        let enabled = regs.backgrounds().filter(|&bg| regs.dispcnt.enable_bg[bg]).fold(BACKDROP, |bits, bg| bits | 1 << bg);
        let under = target2 & enabled;
        let see_through = any_object && self.alpha_objects && under != 0;
        // A fade of all layers is done once, on the finished line.
        let all = if any_object { enabled | OBJ } else { enabled };
        let fade = matches!(mode, BlendMode::BldWhite | BlendMode::BldBlack) && target1 & all == all && !see_through;
        let target1 = if fade { 0 } else { target1 & all };
        let object_effects = see_through || target1 & OBJ != 0;
        // The backgrounds still to come that have an effect.
        let mut mixing = target1 & !(OBJ | BACKDROP);
        // Whether `raw` and `seconds` are kept: the layer in front at each
        // pixel without its effect, and whether it can be mixed in. Until an
        // effect is drawn the first is what is shown, and the second is the
        // same everywhere if all layers or none can be.
        let same = (under == enabled || under == 0) && (!any_object || mixing == 0 || (target2 & OBJ != 0) == (under != 0));
        let mut stacked = target1 & BACKDROP != 0 || !same && target1 | u16::from(see_through) != 0;
        let all_seconds = if under != 0 { 0xffff } else { 0 };

        let backdrop = palette.color(0);
        kameno_pie::fill(shown, backdrop);
        let plain = if (fade || target1 != 0) && !windows[5].full() {
            kameno_pie::hide(plain, &windows[5].0);
            &*plain
        } else {
            &ZERO
        };
        // `layer` with its effect, into `colors`.
        let mix = |colors: &mut Line, layer: &Line, raw: &Line, seconds: &Line| match mode {
            BlendMode::BldWhite => kameno_pie::mix(colors, layer, &WHITE, &ONES, plain, 16 - evy, evy),
            BlendMode::BldBlack => kameno_pie::mix(colors, layer, &ZERO, &ONES, plain, 16 - evy, evy),
            _ => kameno_pie::mix(colors, layer, raw, seconds, plain, eva, evb),
        };
        if stacked {
            kameno_pie::fill(raw, backdrop);
            kameno_pie::fill(seconds, if target2 & BACKDROP != 0 { 0xffff } else { 0 });
            if target1 & BACKDROP != 0 {
                mix(shown, raw, raw, seconds);
            }
        }

        // The objects in front at each pixel, by priority: those of a lower
        // one hide the others.
        let mut left = objects;
        let by_priority = self.obj_priorities.map(|set| {
            Covered(core::array::from_fn(|i| {
                let front = set.0[i] & left.0[i];
                left.0[i] ^= front;
                front
            }))
        });

        for priority in (0..4).rev() {
            for bg in regs.backgrounds().rev() {
                if !regs.dispcnt.enable_bg[bg] || usize::from(regs.bgcnt[bg].priority) != priority || windows[bg].0 == [0; 8] {
                    continue;
                }
                stacked &= mixing != 0 || object_effects;
                if !stacked && mixing & 1 << bg != 0 {
                    (*raw, stacked) = (*shown, true);
                    kameno_pie::fill(seconds, all_seconds);
                }
                mixing &= !(1 << bg);
                let from = if regs.dispcnt.mode >= 3 {
                    bitmap_tiles(regs, vram, palette, tiles)
                } else if regs.is_affine(bg) {
                    affine_bg_tiles(regs, vram, palette, bg, tiles)
                } else {
                    let Some(from) = text_bg_tiles(regs, vram, palette, bg, regs.mosaic_line(bg), tiles) else { continue };
                    from
                };
                let hidden = if !windows[bg].full() {
                    kameno_pie::hide(hidden, &windows[bg].0);
                    &*hidden
                } else {
                    &ZERO
                };
                if !stacked {
                    kameno_pie::over(shown, tiles, from, hidden);
                    continue;
                }
                kameno_pie::align(layer, tiles, from, hidden);
                let colors = if target1 & 1 << bg != 0 {
                    mix(colors, layer, raw, seconds);
                    &*colors
                } else {
                    &*layer
                };
                kameno_pie::stack(shown, raw, seconds, colors, layer, target2 & 1 << bg != 0);
            }
            let objects = &by_priority[priority];
            if objects.0 == [0; 8] {
                continue;
            }
            if !stacked && object_effects && mixing != 0 {
                (*raw, stacked) = (*shown, true);
                kameno_pie::fill(seconds, all_seconds);
            }
            let shown = flat_mut(shown);
            if !stacked && !object_effects {
                objects.each(|x| shown[x] = self.obj_buffer[x].color());
                continue;
            }
            let (raw, seconds) = (flat_mut(raw), flat_mut(seconds));
            objects.each(|x| {
                let (color, alpha) = (self.obj_buffer[x].color(), self.obj_buffer[x].alpha());
                let (below, second) = if stacked { (raw[x], seconds[x] != 0) } else { (shown[x], under != 0) };
                shown[x] = if alpha && second {
                    blend(color, below, eva, evb)
                } else if target1 & OBJ != 0 && windows[5].bits(x) & 1 != 0 {
                    match mode {
                        BlendMode::BldAlpha if second => blend(color, below, eva, evb),
                        BlendMode::BldWhite => blend(color, 0x7fff, 16 - evy, evy),
                        BlendMode::BldBlack => blend(color, 0, 16 - evy, evy),
                        _ => color,
                    }
                } else {
                    color
                };
                raw[x] = color;
                seconds[x] = if target2 & OBJ != 0 { 0xffff } else { 0 };
            });
        }
        if fade {
            mix(colors, shown, raw, seconds);
            *shown = *colors;
        }
        if !self.row_only {
            let start = regs.vcount as usize * DISPLAY_WIDTH;
            if let Some(out) = self.frame_buffer.get_mut(start..start + DISPLAY_WIDTH) {
                out.copy_from_slice(flat(shown));
            }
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
            self.obj_window.each(|x| flags[x] = inside);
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

    /// `compose_scanline` draws every line without horizontal mosaic as
    /// `layer_scanline` does, whatever the windows and effects.
    #[test]
    fn composed_lines_match_the_general_path() {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed as u32
        };
        let mut renderer = Renderer::new(Gpu::new().regs);
        // Mostly empty tile rows and pixels, so that layers show through.
        for row in renderer.vram.as_chunks_mut::<4>().0 {
            let empty = next() % 2 == 0;
            row.fill_with(|| if empty || next() % 3 == 0 { 0 } else { next() as u8 });
        }
        for index in 0..512 {
            renderer.palette_ram.write_16(index * 2, next() as u16);
        }
        let mut modes = [0; 4];
        for _ in 0..12_000 {
            if next() % 16 == 0 {
                renderer.oam.fill_with(|| next() as u8);
            }
            let bits = next() as u16;
            let regs = &mut renderer.regs;
            regs.dispcnt.write(bits & 0xff40);
            for bg in 0..4 {
                regs.bgcnt[bg].write(next() as u16);
                regs.bg_hofs[bg] = next() as u16 & 0x1ff;
                regs.bg_vofs[bg] = next() as u16 & 0x1ff;
            }
            // Vertical mosaic only.
            regs.mosaic = RegMosaic(next() as u16 & 0xf0);
            let mut window = || Window {
                left: next() as u8,
                right: next() as u8,
                top: 0,
                bottom: if next() % 4 == 0 { 80 } else { 160 },
                flags: WindowFlags::from_bits_truncate(next() as u16),
            };
            (regs.win0, regs.win1) = (window(), window());
            regs.winout_flags = WindowFlags::from_bits_truncate(next() as u16);
            regs.winobj_flags = WindowFlags::from_bits_truncate(next() as u16);
            regs.bldcnt.write(next() as u16);
            // Sometimes weights that change nothing, or halves.
            regs.bldalpha.write(match next() % 6 {
                0 => 16,
                1 => 0x0808,
                _ => next() as u16 & 0x1f1f,
            });
            regs.bldy = if next() % 4 == 0 { 0 } else { (next() as u16 & 31).min(16) };
            regs.vcount = next() % 160;
            modes[regs.bldcnt.mode as usize] += 1;
            renderer.render_objs();
            let y = renderer.regs.vcount as usize;
            let line = y * DISPLAY_WIDTH..(y + 1) * DISPLAY_WIDTH;
            renderer.compose_scanline();
            let composed = renderer.frame_buffer[line.clone()].to_vec();
            renderer.layer_scanline();
            assert_eq!(composed, &renderer.frame_buffer[line], "dispcnt {bits:#x}, {:?}", renderer.regs.bldcnt);
        }
        assert!(modes.iter().all(|&count| count > 1000), "{modes:?}");
    }

    /// As above, for modes 1 to 5.
    #[test]
    fn affine_lines_match_the_general_path() {
        let mut seed = 0x6a09_e667_f3bc_c909u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed as u32
        };
        let mut renderer = Renderer::new(Gpu::new().regs);
        for row in renderer.vram.as_chunks_mut::<4>().0 {
            let empty = next() % 2 == 0;
            row.fill_with(|| if empty || next() % 3 == 0 { 0 } else { next() as u8 });
        }
        for index in 0..512 {
            renderer.palette_ram.write_16(index * 2, next() as u16);
        }
        for _ in 0..12_000 {
            if next() % 16 == 0 {
                renderer.oam.fill_with(|| next() as u8);
            }
            let regs = &mut renderer.regs;
            regs.dispcnt.write(next() as u16 & 0xff50 & [0x1fff, 0xffff][next() as usize % 2] | (1 + (next() % 5) as u16));
            for bg in 0..4 {
                regs.bgcnt[bg].write(next() as u16);
                regs.bg_hofs[bg] = next() as u16 & 0x1ff;
                regs.bg_vofs[bg] = next() as u16 & 0x1ff;
            }
            for affine in &mut regs.bg_aff {
                // As drawn, or turned and scaled; often partly off the map.
                (affine.pa, affine.pc) = if next() % 3 == 0 { (0x100, 0) } else { (next() as i16 >> 5, next() as i16 >> 6) };
                (affine.internal_x, affine.internal_y) = (next() as i32 >> 14, next() as i32 >> 14);
            }
            regs.mosaic = RegMosaic(next() as u16 & 0xf0);
            let mut window = || Window {
                left: next() as u8,
                right: next() as u8,
                top: 0,
                bottom: 160,
                flags: WindowFlags::from_bits_truncate(next() as u16),
            };
            (regs.win0, regs.win1) = (window(), window());
            regs.winout_flags = WindowFlags::from_bits_truncate(next() as u16);
            regs.winobj_flags = WindowFlags::from_bits_truncate(next() as u16);
            regs.bldcnt.write(next() as u16 & [0x3fd0, 0x3fff][next() as usize % 2]);
            regs.bldalpha.write(next() as u16 & 0x1f1f);
            regs.bldy = (next() as u16 & 31).min(16);
            regs.vcount = next() % 160;
            renderer.render_objs();
            let y = renderer.regs.vcount as usize;
            let line = y * DISPLAY_WIDTH..(y + 1) * DISPLAY_WIDTH;
            renderer.compose_scanline();
            let fast = renderer.frame_buffer[line.clone()].to_vec();
            renderer.layer_scanline();
            assert_eq!(fast, &renderer.frame_buffer[line], "{:?} {:?}", renderer.regs.dispcnt, renderer.regs.bldcnt);
        }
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
