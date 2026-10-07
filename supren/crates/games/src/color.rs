/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The shared game palette. Every game colors its cells from this set so the
//! UI's beveled-block renderer and theme shades cover all games uniformly.

use supren_no_panic::no_panic;

/// Cell colors following the Tetris guideline hues; other games pick from
/// the same palette so everything reads as one visual system.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Color {
    Cyan,   // I
    Yellow, // O
    Purple, // T
    Orange, // L
    Blue,   // J
    Green,  // S
    Red,    // Z
}

/// Uniform-ish palette pick from an RNG draw.
#[no_panic]
pub fn color_from_index(i: usize) -> Color {
    match i % 7 {
        0 => Color::Cyan,
        1 => Color::Yellow,
        2 => Color::Purple,
        3 => Color::Orange,
        4 => Color::Blue,
        5 => Color::Green,
        _ => Color::Red,
    }
}
