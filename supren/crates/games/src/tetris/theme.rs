/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Tetris-only theme: the whole-board palette rotation and the decorative
//! locked-tetromino stack that sits along the bottom of Tetris's menus.
//! Built on the shared kit in [`crate::ui::game_theme`]; nothing here is used by
//! other games.

use crate::Color;
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::prelude::*;
use supren_no_panic::no_panic;
use supren_render::Rgb444;

use crate::ui::game_theme::{COLOR_CYCLE, DECOR_BLOCK, draw_block};

/// Recolors a piece for the current level: the whole palette rotates one step
/// per level (NES-style), so every level looks distinct while the seven
/// pieces stay distinguishable from each other.
#[no_panic]
pub fn level_variant(c: Color, level: u32) -> Color {
    let idx = COLOR_CYCLE.iter().position(|&p| p == c).unwrap_or(0);
    COLOR_CYCLE[(idx + level as usize) % COLOR_CYCLE.len()]
}

/// A decorative mid-game stack: real tetromino clusters locked into the
/// bottom rows, gaps included. `(col, row, color)` on a 24×3 grid.
const STACK: &[(i8, i8, Color)] = &[
    // I
    (0, 2, Color::Cyan),
    (1, 2, Color::Cyan),
    (2, 2, Color::Cyan),
    (3, 2, Color::Cyan),
    // O
    (4, 1, Color::Yellow),
    (5, 1, Color::Yellow),
    (4, 2, Color::Yellow),
    (5, 2, Color::Yellow),
    // L
    (6, 2, Color::Orange),
    (7, 2, Color::Orange),
    (8, 2, Color::Orange),
    (8, 1, Color::Orange),
    // I (support under the T)
    (9, 2, Color::Cyan),
    (10, 2, Color::Cyan),
    (11, 2, Color::Cyan),
    (12, 2, Color::Cyan),
    // T
    (10, 1, Color::Purple),
    (11, 1, Color::Purple),
    (12, 1, Color::Purple),
    (11, 0, Color::Purple),
    // Z
    (14, 1, Color::Red),
    (15, 1, Color::Red),
    (15, 2, Color::Red),
    (16, 2, Color::Red),
    // J
    (18, 1, Color::Blue),
    (18, 2, Color::Blue),
    (19, 2, Color::Blue),
    (20, 2, Color::Blue),
    // O
    (22, 1, Color::Yellow),
    (23, 1, Color::Yellow),
    (22, 2, Color::Yellow),
    (23, 2, Color::Yellow),
];

/// Draws the decorative tetromino stack with its top-left at `top_left`.
#[no_panic]
pub fn draw_stack<D>(target: &mut D, top_left: Point)
where
    D: DrawTarget<Color = Rgb444>,
{
    for &(col, row, color) in STACK {
        let p = top_left + Point::new(col as i32 * DECOR_BLOCK, row as i32 * DECOR_BLOCK);
        draw_block(target, p, (DECOR_BLOCK - 1) as u32, color);
    }
}
