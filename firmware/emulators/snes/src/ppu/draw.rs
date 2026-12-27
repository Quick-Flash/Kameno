/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Draws a piece of a line, which is mostly all of it: puts its layers together, and makes
//! colours of them.
//!
//! Everything here goes over plain arrays, and mostly without branches, so that the
//! compiler can vectorize it. [`exact`](crate::ppu::exact) has the same rules dot by dot, with
//! where they are from. Tests compare both.

use core::ops::Range;


use crate::ppu::background::{self, Layer};
use crate::ppu::beam::WIDTH;
use crate::ppu::colour::{self, FixedMath, Palette};
use crate::ppu::mode7;
use crate::ppu::objects::ObjectLine;
use crate::ppu::pieces;
use crate::ppu::priority::{MODES, OBJECTS};
use crate::ppu::registers::Registers;
use crate::ppu::scene::{DEPTH, EMPTY, MARGIN, MATH, Pixels, Scene, Shared, inside, inside_mut};
use kameno_pie::{Row, Wide, as_wide};
use crate::ppu::strip::Strips;
use crate::ppu::tiles::Ready;
use crate::ppu::unchanged::{MODE_7_PAGES, Pages};
use crate::ppu::window::{self, Mask, Windows};

/// How the main pixel to the left was made, which high resolution needs. The masks have
/// all bits or none. The first pixel of a line has the default: nothing is done to its
/// sub pixel (a guess. Super Famicom Development Wiki, "Rendering the Screen" says that
/// it is not known).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Previous {
    /// Its colour before math.
    pub colour: u16,
    /// A mask: it was made black.
    pub clipped: u16,
    /// A mask: it had math.
    pub math: u16,
    /// A mask: the math was with the sub screen, and not with the fixed colour. Only set
    /// with `math`.
    pub with_sub: u16,
    /// A mask: the result was halved. Only set with `math`.
    pub halved: u16,
}

impl Previous {

}

/// What is kept from one piece to the next, so that it is not made again. It is found
/// from the state, and is not part of it.
#[derive(Clone, Debug)]
pub struct Kept {
    windows: Windows,
    palette: Palette,
    strips: Strips,
    // Only used while a line is put together.
    main: Pixels,
    sub: Pixels,
    layer: Layer,
    mix: Mix,
}

impl Kept {
    /// With nothing.
    pub fn new() -> Self {
        Kept { windows: Windows::new(), palette: Palette::new(), strips: Strips::new(), main: EMPTY, sub: EMPTY, layer: Layer::EMPTY, mix: Mix::NEW }
    }

    /// Has to be called for each word of VRAM that changes.
    #[inline]
    pub fn word_changed(&mut self, address: usize) {
        self.strips.word_changed(address);
    }

    /// See [`Strips::ready`].
    pub fn ready(&mut self) -> &mut Ready {
        self.strips.ready()
    }

    /// Has to be called when any of it changed without that.
    pub fn all_changed(&mut self) {
        self.strips.all_changed();
        self.colours_changed();
    }

    /// Has to be called after any change of CGRAM, and before something is drawn.
    pub fn colours_changed(&mut self) {
        self.palette.mark_dirty();
    }

    /// The same, if only one colour changed.
    pub fn colour_changed(&mut self, at: u8) {
        self.palette.mark_changed(at);
    }
}

/// Whether there are two colours for each pixel.
pub fn is_hires(regs: &Registers) -> bool {
    regs.hires() && !regs.forced_blank()
}

/// Whether colour math can do anything in this line.
pub fn has_math(regs: &Registers) -> bool {
    regs.cgadsub & 0x3F != 0 && regs.cgwsel & 0x30 != 0x30
}

/// Whether no pixel changes with the colour math of this line, as far as can be told before it is drawn.
fn has_no_effect(scene: &Scene<'_>, shared: &Shared) -> bool {
    let regs = scene.regs;
    // Only black is there to be added. Without a pixel of the sub screen, nothing is halved.
    let is_black = regs.fixed_colour == 0
        && if regs.cgwsel & 2 != 0 { regs.screens[1] & 0x1F == 0 } else { regs.cgadsub & 0x40 == 0 };
    // The backdrop is always there.
    let layers = regs.cgadsub & (regs.screens[0] & 0x1F | 0x20);
    is_black
        || layers & 0x2F == 0
            && (shared.object_math == 0 || !scene.objects.any || !kameno_pie::has_any(inside(&scene.objects.pixels), 0x40))
}

/// Draws the pixels `range`, which is not empty, directly into `target` (`range.len()` entries
/// for low-res, or `2 * range.len()` for high-res). Returns the VRAM pages used.
pub fn draw_into(
    scene: &Scene<'_>,
    range: Range<usize>,
    previous: &mut Previous,
    kept: &mut Kept,
    target: &mut [u16],
) -> Pages {
    let regs = scene.regs;
    if regs.forced_blank() {
        target.fill(0);
        *previous = Previous::default();
        return 0;
    }
    let hires = is_hires(regs);
    let Kept { windows, palette: colours, strips, main, sub: sub_buf, layer, mix } = kept;
    let math = has_math(regs);
    let shared = Shared::new(regs, math);
    let from_sub = regs.cgwsel & 2 != 0;
    let clip = clip_areas(regs, windows);
    let clips = clip != 0;
    // Lines like these are quick without math, and many that could have it have no pixel that does.
    let is_simple = !hires && (!clips || range == (0..WIDTH) && !regs.direct_colour());
    let math = math && !(is_simple && has_no_effect(scene, &shared));
    let sub_needed = hires || (math && from_sub);
    kameno_pie::fill(&mut main.0, shared.backdrop);
    if sub_needed {
        kameno_pie::fill(&mut sub_buf.0, 0);
    }
    let sub_screen = sub_needed.then_some(&mut *sub_buf);
    let pages = screens(scene, &shared, range.clone(), main, sub_screen, windows, strips, layer);
    let level = regs.inidisp & 0x0F;
    let math = math && !(is_simple && range == (0..WIDTH) && !kameno_pie::has_any(inside(main), MATH));
    if !math && is_simple {
        let pixels = &main[MARGIN + range.start..MARGIN + range.end];
        let last = pixels[pixels.len() - 1];
        *previous = Previous { colour: colour_of(scene, last), ..Previous::default() };
        if regs.direct_colour() {
            look_up(scene, pixels, target);
            colour::darken(&mut target[..range.len()], level);
        } else {
            let palette = colours.get_tracked(scene.colours, level);
            if let Some(line) = as_wide(target) {
                kameno_pie::colors(line, inside(main), colours.table(), false);
                if clips {
                    // The end of the line, so nothing asks for the last pixel.
                    let Mix { nothing, all, half, .. } = mix;
                    kameno_pie::clip(line, half, nothing, by_window(clip, windows, nothing, all));
                }
                return pages;
            }
            for (colour, &pixel) in target.iter_mut().zip(pixels) {
                *colour = palette[usize::from(pixel as u8)];
            }
            if clips {
                let hidden = kameno_pie::flat_slice(by_window(clip, windows, &mix.nothing, &mix.all));
                target.iter_mut().zip(hidden).for_each(|(colour, &hidden)| *colour &= !hidden);
            }
        }
    } else if !clips
        && !from_sub
        && !hires
        && !regs.direct_colour()
        && range.end == WIDTH
    {
        // This is the end of the line, so how the last pixel was made does not matter.
        *previous = Previous::default();
        let math = FixedMath {
            colour: regs.fixed_colour,
            subtract: regs.cgadsub & 0x80 != 0,
            halve: regs.cgadsub & 0x40 != 0,
        };
        if colours.changes_often(math)
            && let Some(line) = as_wide(target)
        {
            colours.get_tracked(scene.colours, level);
            mix_line(regs, 0, inside(main), inside(sub_buf), colours.plain_table(), windows, mix, line);
            colour::darken(target, level);
            return pages;
        }
        hide_math(regs, main, range.clone(), windows);
        let palette = colours.get_with_math_tracked(scene.colours, level, math);
        if let Some(line) = as_wide(target) {
            kameno_pie::colors(line, inside(main), colours.table(), true);
            return pages;
        }
        for (colour, &pixel) in target.iter_mut().zip(&main[MARGIN + range.start..MARGIN + range.end]) {
            // Those with math come after the 256 without it.
            let entry = (pixel & 0xFF) | ((pixel & MATH) / (MATH / 256));
            *colour = palette[usize::from(entry)];
        }
    } else if !hires
        && !regs.direct_colour()
        && let Some(line) = as_wide(target)
    {
        *previous = Previous::default();
        colours.get_tracked(scene.colours, level);
        mix_line(regs, clip, inside(main), inside(sub_buf), colours.plain_table(), windows, mix, line);
        colour::darken(target, level);
    } else if !hires {
        *previous = pieces::mix_lores(scene, main, sub_buf, range.clone(), windows, target);
        colour::darken(&mut target[..range.len()], level);
    } else if !math && !clips && !regs.direct_colour() && range == (0..WIDTH) {
        *previous = Previous::default();
        colours.get_tracked(scene.colours, level);
        let Mix { main: odd, sub: even, .. } = mix;
        kameno_pie::colors(even, inside(sub_buf), colours.table(), false);
        kameno_pie::colors(odd, inside(main), colours.table(), false);
        pieces::in_turn(target, even, odd);
    } else if !regs.direct_colour() && range == (0..WIDTH) {
        *previous = Previous::default();
        colours.get_tracked(scene.colours, level);
        pieces::mix_wide_line(regs, clip, inside(main), inside(sub_buf), colours.plain_table(), windows, mix, target);
        colour::darken(target, level);
    } else {
        *previous = pieces::mix_hires(scene, main, sub_buf, range.clone(), *previous, windows, target);
        let len = range.len() << 1;
        colour::darken(&mut target[..len], level);
    }
    pages
}

/// Where the main screen is black: nowhere, outside the colour window, inside it or everywhere. An empty
/// window or one with everything is nowhere if it can be.
fn clip_areas(regs: &Registers, windows: &mut Windows) -> u8 {
    let clip = regs.cgwsel >> 6;
    if matches!(clip, 0 | 3) {
        return clip;
    }
    windows.prepare(regs, window::COLOUR);
    let window = windows.get(window::COLOUR);
    if if clip == 1 { window.everywhere } else { window.nowhere } { 0 } else { clip }
}

/// Set where the colour window chooses it: nowhere, outside, inside or everywhere.
pub(super) fn by_window<'a>(areas: u8, windows: &'a Windows, nothing: &'a Wide, all: &'a Wide) -> &'a Wide {
    match areas {
        0 => nothing,
        1 => &windows.not_colour.0,
        2 => &windows.get(window::COLOUR).mask.0,
        _ => all,
    }
}

/// Takes [`MATH`] away from pixels where the colour window prevents math. It does not
/// prevent it everywhere by itself, as there would be no math then.
fn hide_math(regs: &Registers, pixels: &mut Pixels, range: Range<usize>, windows: &mut Windows) {
    let (outside, within) = (regs.cgwsel & 0x10 != 0, regs.cgwsel & 0x20 != 0);
    if outside == within {
        return;
    }
    windows.prepare(regs, window::COLOUR);
    let window = windows.get(window::COLOUR);
    if (within && window.nowhere) || (outside && window.everywhere) {
        return;
    }
    let hidden = if outside { &windows.not_colour } else { &window.mask };
    if range == (0..WIDTH) {
        kameno_pie::clear(inside_mut(pixels), &hidden.0, MATH);
        return;
    }
    for (pixel, &hidden) in pixels[MARGIN + range.start..MARGIN + range.end].iter_mut().zip(&hidden[range]) {
        *pixel &= !(MATH & hidden);
    }
}

/// How much of a layer a screen shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shown {
    None,
    /// What its window leaves.
    Part,
    All,
}

/// Finds out how much of a layer the main and the sub screen show, and prepares its
/// window if it is needed.
fn shown(regs: &Registers, layer: usize, sub_needed: bool, windows: &mut Windows) -> [Shown; 2] {
    let bit = 1 << layer;
    [(0, true), (1, sub_needed)].map(|(screen, needed)| {
        if !needed || regs.screens[screen] & bit == 0 {
            return Shown::None;
        }
        if regs.windowed[screen] & bit == 0 {
            return Shown::All;
        }
        windows.prepare(regs, layer);
        match windows.get(layer) {
            window if window.everywhere => Shown::None,
            window if window.nowhere => Shown::All,
            _ => Shown::Part,
        }
    })
}

/// Makes the main screen and, if `sub` is `Some`, the sub screen. Layers that are off, or
/// hidden in all of the line, are not drawn. Also gives what was used of VRAM.
#[allow(clippy::too_many_arguments)]
fn screens(
    scene: &Scene<'_>,
    shared: &Shared,
    range: Range<usize>,
    main_screen: &mut Pixels,
    mut sub_screen: Option<&mut Pixels>,
    windows: &mut Windows,
    strips: &mut Strips,
    buffer: &mut Layer,
) -> Pages {
    let regs = scene.regs;
    let sub_needed = sub_screen.is_some();
    let mut pages = 0;
    let add = |main_screen: &mut Pixels,
               sub_screen: &mut Option<&mut Pixels>,
               shown: [Shown; 2],
               mask: &Mask,
               main: &Pixels,
               sub: &Pixels| {
        match shown[0] {
            Shown::None => {}
            Shown::Part => overlay(main_screen, main, Some(mask), range.clone()),
            Shown::All => overlay(main_screen, main, None, range.clone()),
        }
        if let Some(screen) = sub_screen.as_deref_mut() {
            match shown[1] {
                Shown::None => {}
                Shown::Part => overlay(screen, sub, Some(mask), range.clone()),
                Shown::All => overlay(screen, sub, None, range.clone()),
            }
        }
    };
    const NOWHERE: [Shown; 2] = [Shown::None; 2];

    if regs.mode() == 7 {
        let first = shown(regs, 0, sub_needed, windows);
        let second = if regs.extbg() { shown(regs, 1, sub_needed, windows) } else { NOWHERE };
        if first != NOWHERE || second != NOWHERE {
            pages = MODE_7_PAGES;
            let is_all = range == (0..WIDTH) && first == [Shown::All, Shown::None] && second == NOWHERE;
            if !is_all || !mode7::add_whole(scene, shared, main_screen) {
                let Layer { main: bg1, sub: bg2 } = &mut *buffer;
                kameno_pie::fill(&mut bg1.0, 0);
                kameno_pie::fill(&mut bg2.0, 0);
                let target = (second != NOWHERE).then_some(&mut *bg2);
                mode7::draw(scene, shared, range.start, range.end, bg1, target);
                add(main_screen, &mut sub_screen, first, &windows.get(0).mask, bg1, bg1);
                add(main_screen, &mut sub_screen, second, &windows.get(1).mask, bg2, bg2);
            }
        }
    } else {
        for (layer, &words) in MODES[regs.mode()].words.iter().enumerate() {
            if words == 0 {
                continue;
            }
            let shown = shown(regs, layer, sub_needed, windows);
            // Often only one screen has the layer, without a window.
            let only = match shown {
                _ if !background::can_be_added(regs, layer) => None,
                [Shown::All, Shown::None] => Some(0),
                [Shown::None, Shown::All] => Some(1),
                _ => None,
            };
            if let Some(screen) = only {
                let target = if screen == 0 {
                    &mut *main_screen
                } else {
                    sub_screen.as_deref_mut().expect("sub screen needed")
                };
                background::add(scene, shared, layer, range.clone(), strips, target);
                pages |= background::pages(regs, layer, strips);
            } else if shown != NOWHERE {
                let pixels = &mut *buffer;
                kameno_pie::fill(&mut pixels.main.0, 0);
                if regs.hires_mode() {
                    kameno_pie::fill(&mut pixels.sub.0, 0);
                }
                background::draw(scene, shared, layer, range.clone(), strips, pixels);
                pages |= background::pages(regs, layer, strips);
                let sub = if regs.hires_mode() { &pixels.sub } else { &pixels.main };
                add(
                    main_screen,
                    &mut sub_screen,
                    shown,
                    &windows.get(layer).mask,
                    &pixels.main,
                    sub,
                );
            }
        }
    }

    if scene.objects.any {
        let shown = shown(regs, OBJECTS, sub_needed, windows);
        if shown != NOWHERE {
            let pixels = &mut buffer.main;
            object_pixels(scene.objects, shared, range.clone(), pixels);
            add(main_screen, &mut sub_screen, shown, &windows.get(OBJECTS).mask, pixels, pixels);
        }
    }
    pages
}

/// All bits if `set`, and otherwise none.
#[inline(always)]
pub(super) fn mask_if(set: bool) -> u16 {
    if set { !0 } else { 0 }
}

/// Gives objects their depth, which depends on the mode, and [`MATH`].
fn object_pixels(objects: &ObjectLine, shared: &Shared, range: Range<usize>, pixels: &mut Pixels) {
    let [lowest, depths @ ..] = shared.objects;
    if range == (0..WIDTH) {
        // Bits 6 and 7 of an object's pixel, and its priority, choose what all its pixels share.
        let bits = core::array::from_fn(|at| {
            let math = if at & 1 != 0 { shared.object_math } else { 0 };
            u32::from(shared.objects[at >> 2] | math)
        });
        kameno_pie::mark(inside_mut(pixels), inside(&objects.pixels), &bits);
        return;
    }
    let place = MARGIN + range.start..MARGIN + range.end;
    for (pixel, &object) in pixels[place.clone()].iter_mut().zip(&objects.pixels[place]) {
        let priority = object >> 8;
        // Higher priorities are always nearer, so the largest that fits is right.
        let mut depth = lowest;
        for (i, &higher) in (1..).zip(&depths) {
            depth = depth.max(higher & mask_if(priority >= i));
        }
        let math = shared.object_math & mask_if(object & 0x40 != 0);
        *pixel = (depth | math | (object & 0xFF)) & mask_if(object != 0);
    }
}

/// Puts a layer into a screen, where the pixel that is nearer is kept. A mask hides the
/// layer where it is set.
fn overlay(screen: &mut Pixels, layer: &Pixels, mask: Option<&Mask>, range: Range<usize>) {
    if range == (0..WIDTH) {
        match mask {
            None => kameno_pie::nearer(inside_mut(screen), inside(layer)),
            Some(mask) => kameno_pie::nearer_shown(inside_mut(screen), inside(layer), &mask.0),
        }
        return;
    }
    let place = MARGIN + range.start..MARGIN + range.end;
    let pixels = screen[place.clone()].iter_mut().zip(&layer[place]);
    match mask {
        None => {
            for (pixel, &new) in pixels {
                *pixel = (*pixel).max(new);
            }
        }
        Some(mask) => {
            for ((pixel, &new), &hidden) in pixels.zip(&mask[range]) {
                *pixel = (*pixel).max(new & !hidden);
            }
        }
    }
}

/// The colour of a pixel, without the brightness. An empty one has the backdrop's.
#[inline(always)]
fn colour_of(scene: &Scene<'_>, pixel: u16) -> u16 {
    if scene.regs.direct_colour() && is_bg1(scene.regs, pixel) {
        colour::direct(pixel & 0x7FF)
    } else {
        scene.colours[usize::from(pixel as u8)]
    }
}

/// Whether a pixel is of BG1.
fn is_bg1(regs: &Registers, pixel: u16) -> bool {
    let depth = (pixel / DEPTH) as u8;
    depth != 0 && crate::ppu::priority::order_of(regs.bgmode).backgrounds[0].contains(&depth)
}

/// Looks up the colours of pixels.
pub(super) fn look_up(scene: &Scene<'_>, pixels: &[u16], target: &mut [u16]) {
    if scene.regs.direct_colour() {
        for (colour, &pixel) in target.iter_mut().zip(pixels) {
            *colour = colour_of(scene, pixel);
        }
    } else {
        for (colour, &pixel) in target.iter_mut().zip(pixels) {
            *colour = scene.colours[usize::from(pixel as u8)];
        }
    }
}

/// Lines that are only used while one is mixed, and two that stay as they are.
#[derive(Clone, Debug)]
pub(super) struct Mix {
    pub(super) nothing: Wide,
    pub(super) all: Wide,
    pub(super) main: Wide,
    pub(super) sub: Wide,
    pub(super) other: Wide,
    pub(super) math: Wide,
    pub(super) with_sub: Wide,
    pub(super) half: Wide,
}

impl Mix {
    const NEW: Mix = {
        const ZERO: Wide = Row::<32>::ZERO.0;
        let all = [kameno_pie::Pixels([!0; 8]); 32];
        Mix { nothing: ZERO, all, main: ZERO, sub: ZERO, other: ZERO, math: ZERO, with_sub: ZERO, half: ZERO }
    };
}

/// Colour math and clipping for a whole line with one pixel for each of the 256, before the brightness.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn mix_line(
    regs: &Registers,
    clip: u8,
    main: &Wide,
    sub: &Wide,
    colours: &[u32; 512],
    windows: &mut Windows,
    mix: &mut Mix,
    out: &mut Wide,
) {
    let Mix { nothing, all, main: main_colours, sub: sub_colours, other, math, with_sub, half: halved } = mix;
    let from_sub = regs.cgwsel & 2 != 0;
    let no_math = (regs.cgwsel >> 4) & 3;
    if clip | no_math != 0 {
        windows.prepare(regs, window::COLOUR);
    }
    let by_window = |areas: u8| by_window(areas, windows, nothing, all);

    kameno_pie::colors(main_colours, main, colours, false);
    // Without any pixel in it, the fixed colour is used.
    let sub = if from_sub && kameno_pie::has_any(sub, !0) { sub } else { &*nothing };
    if !core::ptr::eq(sub, nothing) {
        kameno_pie::colors(sub_colours, sub, colours, false);
    }
    kameno_pie::plan(other, math, with_sub, main, sub, sub_colours, by_window(no_math), regs.fixed_colour);

    let mut half = match (regs.cgadsub & 0x40 != 0, from_sub) {
        (false, _) => &*nothing,
        // Without a sub pixel, there is only the fixed colour, and no halving.
        (true, true) => &*with_sub,
        (true, false) => &*math,
    };
    if clip != 0 {
        kameno_pie::clip(main_colours, halved, half, by_window(clip));
        half = &*halved;
    }
    kameno_pie::blend(out, main_colours, other, math, half, regs.cgadsub & 0x80 != 0);
}
