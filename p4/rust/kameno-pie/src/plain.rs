// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The loops in plain Rust.

use crate::{CLEAR, Eight, Line, Pixels, Tile4, Tiles, flat, flat_mut, WIDE_TILES, Wide, flat_slice_mut};

/// Turn the vector instructions on for this core.
pub fn enable() {}

/// `line` as two rows of RGB565 (red in the high bits, green's top bit
/// repeated below it), every pixel twice.
pub fn double_line(rows: &mut [Pixels], line: &[Pixels]) {
    let (first, second) = rows.split_at_mut(line.len() * 2);
    let colors = line.iter().flat_map(|pixels| pixels.0).map(|c| (c & 31) << 11 | (c >> 5 & 31) << 6 | (c >> 9 & 1) << 5 | c >> 10 & 31);
    let rows = first.iter_mut().flat_map(|p| &mut p.0).zip(second.iter_mut().flat_map(|p| &mut p.0));
    for ((a, b), color) in rows.zip(colors.flat_map(|c| [c, c])) {
        (*a, *b) = (color, color);
    }
}

/// The colors of `tiles`.
pub fn tiles4(out: &mut Tiles, tiles: &[Tile4; 31]) {
    for (out, tile) in out.iter_mut().zip(tiles) {
        out.0 = core::array::from_fn(|i| tile.colors[(tile.pixels >> (i * 4) & 15) as usize] as u16);
    }
}

/// The colors of rows of eight 8-bit pixels, the left one in the low bits.
pub fn tiles8(out: &mut Tiles, tiles: &[[u32; 2]; 31], colors: &[u32; 256]) {
    for (out, tile) in out.iter_mut().zip(tiles) {
        out.0 = core::array::from_fn(|i| colors[(tile[i / 4] >> (i % 4 * 8) & 0xff) as usize] as u16);
    }
}

/// Pixels of the SNES's map that is turned: `out[0]` begins at `from`, with 8 bits of fraction, and each
/// is `step` further. The map repeats after 1024 pixels. Pixels that are not 0 also have the bits of `shared`, and
/// only stay out of `out` where that is larger already.
///
/// `memory` is video memory, two of its halfwords in each. The low bytes are 128x128 tiles, and the high
/// ones the 64 pixels of each tile.
pub fn turned(out: &mut [Pixels], memory: &[u32; 16384], from: [i32; 2], step: [i32; 2], shared: u16) {
    let half = |at: usize| memory[at / 2] >> (at % 2 * 16);
    let [mut x, mut y] = from;
    for out in flat_slice_mut(out) {
        let (column, row) = ((x >> 8) as usize % 1024, (y >> 8) as usize % 1024);
        let tile = half(row / 8 * 128 + column / 8) as usize & 0xff;
        let pixel = (half(tile * 64 + row % 8 * 8 + column % 8) >> 8) as u16 & 0xff;
        *out = (*out).max(if pixel == 0 { 0 } else { pixel | shared });
        x += step[0];
        y += step[1];
    }
}

/// Samples as loud as `by` says: 2048 is all of it.
pub fn scale(out: &mut [Eight], samples: &[Eight], by: &[Pixels]) {
    for ((out, samples), by) in out.iter_mut().zip(samples).zip(by) {
        for ((out, &sample), &by) in out.0.iter_mut().zip(&samples.0).zip(&by.0) {
            *out = ((i32::from(sample) * i32::from(by)) >> 11) as i16;
        }
    }
}

/// Adds samples times `by`, shifted right by `SHIFT`. Sums that do not fit are the largest or the smallest that does.
pub fn add_scaled<const SHIFT: u32>(sum: &mut [Eight], samples: &[Eight], by: i8) {
    for (sum, samples) in sum.iter_mut().zip(samples) {
        for (sum, &sample) in sum.0.iter_mut().zip(&samples.0) {
            *sum = sum.saturating_add(((i32::from(sample) * i32::from(by)) >> SHIFT) as i16);
        }
    }
}

/// As [`add_scaled`], but only the low 16 bits of the sums are kept.
pub fn add_scaled_wrapping(sum: &mut [Eight], samples: &[Eight], by: i8) {
    for (sum, samples) in sum.iter_mut().zip(samples) {
        for (sum, &sample) in sum.0.iter_mut().zip(&samples.0) {
            *sum = sum.wrapping_add(((i32::from(sample) * i32::from(by)) >> 6) as i16);
        }
    }
}

/// Says that this is written soon.
pub fn expect(_: &[Pixels]) {}

/// Every pixel `value`.
pub fn fill(out: &mut [Pixels], value: u16) {
    flat_slice_mut(out).fill(value);
}

/// The mask of the pixels whose bit in `shown` is clear.
pub fn hide(out: &mut Line, shown: &[u32; 8]) {
    for (x, out) in flat_mut(out).iter_mut().enumerate() {
        *out = if shown[x / 32] >> (x % 32) & 1 != 0 { 0 } else { 0xffff };
    }
}

/// The line that starts at pixel `from` (below 8) of `tiles`, [`CLEAR`] where
/// `hidden`.
pub fn align(out: &mut Line, tiles: &Tiles, from: usize, hidden: &Line) {
    let pixels = tiles.iter().flat_map(|pixels| pixels.0).skip(from);
    for ((out, pixel), hidden) in flat_mut(out).iter_mut().zip(pixels).zip(flat(hidden)) {
        *out = pixel & !hidden | CLEAR & hidden;
    }
}

/// Lay [`align`]'s line over `shown`.
pub fn over(shown: &mut Line, tiles: &Tiles, from: usize, hidden: &Line) {
    let pixels = tiles.iter().flat_map(|pixels| pixels.0).skip(from);
    for ((shown, pixel), &hidden) in flat_mut(shown).iter_mut().zip(pixels).zip(flat(hidden)) {
        if pixel != CLEAR && hidden == 0 {
            *shown = pixel;
        }
    }
}

/// `upper` and `lower` mixed with weights in sixteenths (up to 16 each), each
/// channel at most 31, in the pixels of mask `mixed` not in `except`;
/// `upper` in the others. A mixed [`CLEAR`] gives any color.
pub fn mix(out: &mut Line, upper: &Line, lower: &Line, mixed: &Line, except: &Line, upper_weight: u16, lower_weight: u16) {
    let pixels = flat(upper).iter().zip(flat(lower)).zip(flat(mixed)).zip(flat(except));
    for (out, (((&upper, &lower), &mixed), &except)) in flat_mut(out).iter_mut().zip(pixels) {
        let channel = |shift: u32| {
            let sum = (upper >> shift & 31) * upper_weight + (lower >> shift & 31) * lower_weight;
            (sum >> 4).min(31) << shift
        };
        *out = if mixed & !except != 0 { channel(0) | channel(5) | channel(10) } else { upper };
    }
}

/// Lay a line over another where `layer` has a color: `colors` over `shown`,
/// `layer` itself over `raw`, and all bits or none (`second`) over `seconds`.
pub fn stack(shown: &mut Line, raw: &mut Line, seconds: &mut Line, colors: &Line, layer: &Line, second: bool) {
    let under = flat_mut(shown).iter_mut().zip(flat_mut(raw)).zip(flat_mut(seconds));
    for (((shown, raw), seconds), (&color, &pixel)) in under.zip(flat(colors).iter().zip(flat(layer))) {
        if pixel != CLEAR {
            (*shown, *raw, *seconds) = (color, pixel, if second { 0xffff } else { 0 });
        }
    }
}

fn each(out: &mut Wide) -> impl Iterator<Item = (usize, &mut u16)> {
    flat_slice_mut(out).iter_mut().enumerate()
}

fn at(line: &Wide, x: usize) -> u16 {
    line[x / 8].0[x % 8]
}

/// Lay `layer` over `screen`: the larger pixel is nearer.
pub fn nearer(screen: &mut Wide, layer: &Wide) {
    for (x, pixel) in each(screen) {
        *pixel = (*pixel).max(at(layer, x));
    }
}

/// As [`nearer`], without the pixels where `hidden` is set.
pub fn nearer_shown(screen: &mut Wide, layer: &Wide, hidden: &Wide) {
    for (x, pixel) in each(screen) {
        *pixel = (*pixel).max(at(layer, x) & !at(hidden, x));
    }
}

/// Take `bits` away from the pixels where `hidden` is set.
pub fn clear(pixels: &mut Wide, hidden: &Wide, bits: u16) {
    for (pixel, hidden) in flat_slice_mut(pixels).iter_mut().zip(crate::flat_slice(hidden)) {
        *pixel &= !(bits & hidden);
    }
}

/// Black (0) in `colors` where `clipped` is set, and `half` without those pixels in `halved`.
pub fn clip(colors: &mut Wide, halved: &mut Wide, half: &Wide, clipped: &Wide) {
    for (x, color) in each(colors) {
        *color &= !at(clipped, x);
    }
    for (x, halved) in each(halved) {
        *halved = at(half, x) & !at(clipped, x);
    }
}

/// Lay a line of tiles over `screen`, which starts at pixel `from` (0 to 7) of the first one: the larger pixel
/// is nearer. Each has 8 pixels in its bytes, and those that are not 0 also have the bits of its `shared`.
pub fn tiles_nearer(screen: &mut Wide, tiles: &[u64; WIDE_TILES], shared: &[u16; WIDE_TILES], from: usize) {
    let pixels = tiles.iter().zip(shared).flat_map(|(tile, &shared)| {
        tile.to_le_bytes().map(|pixel| if pixel == 0 { 0 } else { u16::from(pixel) | shared })
    });
    for ((_, place), pixel) in each(screen).zip(pixels.skip(from)) {
        *place = (*place).max(pixel);
    }
}

/// Give the pixels of objects their depth and math: the low eight bits of each, with those of `bits`
/// (their low halves) for its bits 6 to 9. 0 stays 0.
pub fn mark(out: &mut Wide, objects: &Wide, bits: &[u32; 16]) {
    for (x, out) in each(out) {
        let object = at(objects, x);
        *out = if object == 0 { 0 } else { object & 0xff | bits[usize::from(object >> 6 & 15)] as u16 };
    }
}

/// Look up the low eight bits of each pixel in `table` (the low halves). `with_math` takes those with
/// bit 11 from the second half.
pub fn colors(out: &mut Wide, pixels: &Wide, table: &[u32; 512], with_math: bool) {
    for (x, out) in each(out) {
        let pixel = usize::from(at(pixels, x));
        let half = if with_math { pixel >> 3 & 0x100 } else { 0 };
        *out = table[pixel & 0xff | half] as u16;
    }
}

/// Find out how each pixel of `main` is mixed. `math` is set where it is at all: where it has bit 11 and
/// `none` is not set. `with_sub` is set where that is with `sub`, which has to have a depth there. `other` is
/// what it is mixed with: `sub_colors`, or `fixed`.
#[allow(clippy::too_many_arguments)]
pub fn plan(other: &mut Wide, math: &mut Wide, with_sub: &mut Wide, main: &Wide, sub: &Wide, sub_colors: &Wide, none: &Wide, fixed: u16) {
    for (((x, other), math), with_sub) in each(other).zip(flat_slice_mut(math)).zip(flat_slice_mut(with_sub)) {
        *math = if at(main, x) & 0x800 != 0 { !at(none, x) } else { 0 };
        *with_sub = if at(sub, x) > 0xfff { *math } else { 0 };
        *other = at(sub_colors, x) & *with_sub | fixed & !*with_sub;
    }
}

/// Makes RGB555 colors darker: each channel becomes `channel * factor / 16`. `factor` is at most 16.
pub fn darken(colors: &mut [Pixels], factor: u16) {
    for color in crate::flat_slice_mut(colors) {
        *color = [0x001f, 0x03e0, 0x7c00].map(|bits| (u32::from(*color & bits) * u32::from(factor) >> 4) as u16 & bits).iter().sum();
    }
}

/// Add `other` to the colors `main` where `math` is set, or subtract it. A channel stays in its range. Where
/// `half` is set, the result is halved; a sum is not kept in its range before that.
pub fn blend(out: &mut Wide, main: &Wide, other: &Wide, math: &Wide, half: &Wide, subtract: bool) {
    for (x, out) in each(out) {
        let (a, b, half) = (at(main, x), at(other, x), at(half, x));
        let mixed = [0, 5, 10].into_iter().fold(0, |all, shift| {
            let (a, b) = (a >> shift & 31, b >> shift & 31);
            let new = match (subtract, half != 0) {
                (false, false) => (a + b).min(31),
                (false, true) => (a + b) / 2,
                (true, false) => a.saturating_sub(b),
                (true, true) => a.saturating_sub(b) / 2,
            };
            all | new << shift
        });
        *out = mixed & at(math, x) | a & !at(math, x);
    }
}
