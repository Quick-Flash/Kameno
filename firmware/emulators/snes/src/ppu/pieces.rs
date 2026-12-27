/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Colour math for a piece of a line, or for two colours in each pixel. Both are rare, so this is not with the
//! rest of [`draw`](crate::ppu::draw), which the frame runs from internal RAM.

use core::ops::Range;

use crate::ppu::beam::WIDTH;
use crate::ppu::colour::{self, choose};
use crate::ppu::draw::{Mix, Previous, by_window, look_up, mask_if, mix_line};
use crate::ppu::registers::Registers;
use crate::ppu::scene::{DEPTH, MARGIN, MATH, Pixels, Scene};
use crate::ppu::window::{self, Windows};
use kameno_pie::{Row, Wide};

/// Fused branchless colour math and clipping for non-hires lines, keeping the blend loop
/// auto-vectorizable while avoiding [`Mixer`]'s five intermediate mask arrays.
#[inline(never)]
pub(super) fn mix_lores(
    scene: &Scene<'_>,
    main: &Pixels,
    sub: &Pixels,
    range: Range<usize>,
    windows: &mut Windows,
    target: &mut [u16],
) -> Previous {
    let regs = scene.regs;
    let subtract = regs.cgadsub & 0x80 != 0;
    let halves = regs.cgadsub & 0x40 != 0;
    match (subtract, halves) {
        (false, false) => mix_lores_inner::<false, false>(scene, main, sub, range, windows, target),
        (false, true) => mix_lores_inner::<false, true>(scene, main, sub, range, windows, target),
        (true, false) => mix_lores_inner::<true, false>(scene, main, sub, range, windows, target),
        (true, true) => mix_lores_inner::<true, true>(scene, main, sub, range, windows, target),
    }
}

fn mix_lores_inner<const SUBTRACT: bool, const HALVE: bool>(
    scene: &Scene<'_>,
    main: &Pixels,
    sub: &Pixels,
    range: Range<usize>,
    windows: &mut Windows,
    target: &mut [u16],
) -> Previous {
    let regs = scene.regs;
    let len = range.len();
    let main = &main[MARGIN + range.start..MARGIN + range.end];
    let sub = &sub[MARGIN + range.start..MARGIN + range.end];
    let fixed = regs.fixed_colour;
    let from_sub = mask_if(regs.cgwsel & 2 != 0);

    let mut main_colours = [0u16; WIDTH];
    look_up(scene, main, &mut main_colours[..len]);
    let mut sub_colours = [0u16; WIDTH];
    if from_sub != 0 {
        look_up(scene, sub, &mut sub_colours[..len]);
    }

    let (clip, no_math) = (regs.cgwsel >> 6, (regs.cgwsel >> 4) & 3);
    let [clip_outside, clip_inside] = [mask_if(clip & 1 != 0), mask_if(clip & 2 != 0)];
    let [none_outside, none_inside] = [mask_if(no_math & 1 != 0), mask_if(no_math & 2 != 0)];
    let needs_window = clip_outside != clip_inside || none_outside != none_inside;

    let main_c = &main_colours[..len];
    let sub_c = &sub_colours[..len];
    let out = &mut target[..len];

    let last_inside = if needs_window {
        windows.prepare(regs, window::COLOUR);
        let window = &windows.get(window::COLOUR).mask[range];
        for i in 0..len {
            let inside = window[i];
            let clipped = choose(inside, clip_inside, clip_outside);
            let colour = main_c[i] & !clipped;
            let math_mask =
                mask_if(main[i] & MATH != 0) & !choose(inside, none_inside, none_outside);
            let with_sub = from_sub & mask_if(sub[i] >= DEPTH) & math_mask;
            let other = choose(with_sub, sub_c[i], fixed);
            let mixed = if HALVE {
                let halved = !clipped & (with_sub | !from_sub) & math_mask;
                colour::blend::<SUBTRACT>(colour, other, halved)
            } else {
                colour::blend::<SUBTRACT>(colour, other, 0)
            };
            out[i] = choose(math_mask, mixed, colour);
        }
        window[len - 1]
    } else {
        let clipped = clip_outside;
        let not_clipped = !clipped;
        let not_none = !none_outside;
        for i in 0..len {
            let colour = main_c[i] & not_clipped;
            let math_mask = mask_if(main[i] & MATH != 0) & not_none;
            let with_sub = from_sub & mask_if(sub[i] >= DEPTH) & math_mask;
            let other = choose(with_sub, sub_c[i], fixed);
            let mixed = if HALVE {
                let halved = not_clipped & (with_sub | !from_sub) & math_mask;
                colour::blend::<SUBTRACT>(colour, other, halved)
            } else {
                colour::blend::<SUBTRACT>(colour, other, 0)
            };
            out[i] = choose(math_mask, mixed, colour);
        }
        0
    };

    let last = len - 1;
    let clipped = choose(last_inside, clip_inside, clip_outside);
    let colour = main_c[last] & !clipped;
    let math_mask =
        mask_if(main[last] & MATH != 0) & !choose(last_inside, none_inside, none_outside);
    let with_sub = from_sub & mask_if(sub[last] >= DEPTH) & math_mask;
    let halved = if HALVE { !clipped & (with_sub | !from_sub) & math_mask } else { 0 };
    Previous { colour, clipped, math: math_mask, with_sub, halved }
}

/// The same with two colours for each pixel.
#[inline(never)]
pub(super) fn mix_hires(
    scene: &Scene<'_>,
    main: &Pixels,
    sub: &Pixels,
    range: Range<usize>,
    previous: Previous,
    windows: &mut Windows,
    target: &mut [u16],
) -> Previous {
    let mixer = Mixer::new(scene, main, sub, range, previous, windows);
    match scene.regs.cgadsub & 0x80 != 0 {
        false => mixer.mix::<false>(target),
        true => mixer.mix::<true>(target),
    }
    mixer.last()
}

/// Puts the pixels of two lines into one, in turn.
pub(super) fn in_turn(target: &mut [u16], even: &Wide, odd: &Wide) {
    let pixels = kameno_pie::flat_slice(even).iter().zip(kameno_pie::flat_slice(odd));
    for (pair, (&even, &odd)) in target.as_chunks_mut().0.iter_mut().zip(pixels) {
        *pair = [even, odd];
    }
}

/// The same line one pixel further right, with 0 before it.
fn moved(to: &mut Wide, from: &Wide) {
    if let ([first, to @ ..], [from @ .., _]) = (kameno_pie::flat_slice_mut(to), kameno_pie::flat_slice(from)) {
        *first = 0;
        to.copy_from_slice(from);
    }
}

/// Colour math and clipping for a whole line with two pixels for each of the 256, before the brightness. The first
/// of the two is that of the sub screen. It is treated as the pixel of the main screen to its left was, and mixed
/// with that.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn mix_wide_line(
    regs: &Registers,
    clip: u8,
    main: &Wide,
    sub: &Wide,
    colours: &[u32; 512],
    windows: &mut Windows,
    mix: &mut Mix,
    target: &mut [u16],
) {
    let mut odd = Row::<32>::ZERO.0;
    mix_line(regs, clip, main, sub, colours, windows, mix, &mut odd);

    let Mix { nothing, all, main: main_colours, sub: sub_colours, other, math, with_sub, half } = mix;
    let from_sub = regs.cgwsel & 2 != 0;
    let none = by_window((regs.cgwsel >> 4) & 3, windows, nothing, all);
    let with = if from_sub { sub } else { &*nothing };
    kameno_pie::plan(other, math, with_sub, main, with, main_colours, none, regs.fixed_colour);
    kameno_pie::colors(sub_colours, sub, colours, false);

    let [mut moved_other, mut moved_math, mut moved_half] = [Row::<32>::ZERO.0; 3];
    moved(&mut moved_other, other);
    moved(&mut moved_math, math);
    if regs.cgadsub & 0x40 != 0 {
        moved(&mut moved_half, if from_sub { with_sub } else { math });
    }
    if clip != 0 {
        moved(other, by_window(clip, windows, nothing, all));
        kameno_pie::clip(sub_colours, half, &moved_half, other);
    } else {
        *half = moved_half;
    }
    kameno_pie::blend(main_colours, sub_colours, &moved_other, &moved_math, half, regs.cgadsub & 0x80 != 0);
    in_turn(target, main_colours, &odd);
}

/// One value for each pixel of a piece, with the one to its left before them.
type Values = [u16; 1 + WIDTH];

/// Makes colours in a piece with math, black areas or high resolution. The fields are
/// those of [`Previous`], for each pixel.
struct Mixer {
    len: usize,
    fixed: u16,
    /// The sub screen's colours, where an empty pixel has the colour of the main backdrop.
    sub: [u16; WIDTH],
    colour: Values,
    clipped: Values,
    math: Values,
    with_sub: Values,
    halved: Values,
}

impl Mixer {
    fn new(
        scene: &Scene<'_>,
        main: &Pixels,
        sub: &Pixels,
        range: Range<usize>,
        previous: Previous,
        windows: &mut Windows,
    ) -> Self {
        let regs = scene.regs;
        let len = range.len();
        let main = &main[MARGIN + range.start..MARGIN + range.end];
        let sub = &sub[MARGIN + range.start..MARGIN + range.end];
        let mut mixer = Mixer {
            len,
            fixed: regs.fixed_colour,
            sub: [0; WIDTH],
            colour: [previous.colour; 1 + WIDTH],
            clipped: [previous.clipped; 1 + WIDTH],
            math: [previous.math; 1 + WIDTH],
            with_sub: [previous.with_sub; 1 + WIDTH],
            halved: [previous.halved; 1 + WIDTH],
        };
        if regs.hires() || regs.cgwsel & 2 != 0 {
            look_up(scene, sub, &mut mixer.sub);
        }
        look_up(scene, main, &mut mixer.colour[1..]);

        // Where the screen is black, and where there is no math: each is nowhere, outside
        // of the colour window, in it, or everywhere.
        let (clip, no_math) = (regs.cgwsel >> 6, (regs.cgwsel >> 4) & 3);
        let areas = [clip, no_math].map(|area| [mask_if(area & 1 != 0), mask_if(area & 2 != 0)]);
        let [[clip_outside, clip_inside], [none_outside, none_inside]] = areas;
        windows.prepare(regs, window::COLOUR);
        let window = &windows.get(window::COLOUR).mask[range];
        let from_sub = mask_if(regs.cgwsel & 2 != 0);
        let halves = mask_if(regs.cgadsub & 0x40 != 0);

        let pixels = main.iter().zip(sub).zip(window);
        let made = mixer.colour[1..]
            .iter_mut()
            .zip(&mut mixer.clipped[1..])
            .zip(&mut mixer.math[1..])
            .zip(&mut mixer.with_sub[1..])
            .zip(&mut mixer.halved[1..]);
        for (((&main, &sub), &inside), ((((colour, clipped), math), with_sub), halved)) in
            pixels.zip(made)
        {
            *clipped = choose(inside, clip_inside, clip_outside);
            *colour &= !*clipped;
            *math = mask_if(main & MATH != 0) & !choose(inside, none_inside, none_outside);
            // Without a sub pixel, there is only the fixed colour, and no halving.
            *with_sub = from_sub & mask_if(sub >= DEPTH) & *math;
            *halved = halves & !*clipped & (*with_sub | !from_sub) & *math;
        }
        mixer
    }

    /// How the last pixel was made.
    fn last(&self) -> Previous {
        let last = self.len;
        Previous {
            colour: self.colour[last],
            clipped: self.clipped[last],
            math: self.math[last],
            with_sub: self.with_sub[last],
            halved: self.halved[last],
        }
    }

    fn mix<const SUBTRACT: bool>(&self, target: &mut [u16]) {
        let mut main = [0; WIDTH];
        for (i, result) in main.iter_mut().enumerate() {
            let colour = self.colour[i + 1];
            let other = choose(self.with_sub[i + 1], self.sub[i], self.fixed);
            let mixed = colour::blend::<SUBTRACT>(colour, other, self.halved[i + 1]);
            *result = choose(self.math[i + 1], mixed, colour);
        }
        // Sub pixels come first, and are treated as the main pixel to their left was.
        let mut first = [0; WIDTH];
        for (i, result) in first.iter_mut().enumerate() {
            let colour = self.sub[i] & !self.clipped[i];
            let other = choose(self.with_sub[i], self.colour[i], self.fixed);
            let mixed = colour::blend::<SUBTRACT>(colour, other, self.halved[i]);
            *result = choose(self.math[i], mixed, colour);
        }
        for ((pair, first), main) in target.as_chunks_mut().0.iter_mut().zip(first).zip(main) {
            *pair = [first, main];
        }
    }
}
