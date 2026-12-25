// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The loops in plain Rust.

use crate::{CLEAR, Line, Pixels, Tile4, Tiles, flat, flat_mut};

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

/// Every pixel `value`.
pub fn fill(out: &mut Line, value: u16) {
    flat_mut(out).fill(value);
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
