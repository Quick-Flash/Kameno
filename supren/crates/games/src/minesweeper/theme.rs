/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Minesweeper visual theme — cell colors, number palette, mine/flag symbols,
//! and the bottom-of-menu grid decoration.

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{Rectangle, StrokeAlignment};
use supren_no_panic::no_panic;
use supren_render::Rgb444;
use supren_render::text::PutText as _;
use supren_render::text::draw_text;

use crate::ui::display::rgb444;
use crate::ui::game_theme::fill;

/// Unrevealed cell background — dark slate blue.
pub const CELL_HIDDEN: Rgb444 = rgb444(0x283850);
/// Revealed empty cell background (same as canvas).
pub const CELL_EMPTY: Rgb444 = rgb444(0x101828);
/// Mine cell (game over).
pub const CELL_MINE: Rgb444 = rgb444(0xE82E2E);
/// Mine cell that was clicked (the fatal one).
pub const CELL_MINE_HIT: Rgb444 = rgb444(0xFF4444);
/// Flag color.
pub const FLAG_COLOR: Rgb444 = rgb444(0xF28C1B);
/// Cursor highlight border.
pub const CURSOR_COLOR: Rgb444 = rgb444(0xFFFFFF);

/// Classic Minesweeper number colors (1–8).
#[no_panic]
pub fn number_color(n: u8) -> Rgb444 {
    match n {
        1 => rgb444(0x2E5BE8), // blue
        2 => rgb444(0x3EDB2E), // green
        3 => rgb444(0xE82E2E), // red
        4 => rgb444(0xB042E8), // purple
        5 => rgb444(0xF28C1B), // orange
        6 => rgb444(0x00C2E0), // cyan
        7 => rgb444(0xF2D116), // yellow
        _ => rgb444(0x9898B0), // gray for 8
    }
}

/// Draw a single minesweeper cell at `top_left` with size `sz`.
/// `cursor` — whether to draw the cursor border on this cell.
#[allow(clippy::too_many_arguments)]
#[no_panic]
pub fn draw_cell<D>(
    target: &mut D,
    top_left: Point,
    sz: u32,
    is_hidden: bool,
    is_flagged: bool,
    is_mine_revealed: bool,
    is_hit: bool,
    neighbors: u8,
    cursor: bool,
) where
    D: DrawTarget<Color = Rgb444>,
{
    if sz == 0 {
        return;
    }
    let rect = Rectangle::new(top_left, Size::new(sz, sz));

    if is_hidden && !is_mine_revealed {
        // Unrevealed
        let bg = if is_flagged { FLAG_COLOR } else { CELL_HIDDEN };
        rect.into_styled(fill(bg)).draw(target).ok();
        // Inner bevel: lighter top-left, darker bottom-right
        if sz >= 4 && !is_flagged {
            let light = rgb444(0x3A5878);
            let dark = rgb444(0x101820);
            Rectangle::new(top_left, Size::new(sz, 1))
                .into_styled(fill(light))
                .draw(target)
                .ok();
            Rectangle::new(top_left, Size::new(1, sz))
                .into_styled(fill(light))
                .draw(target)
                .ok();
            Rectangle::new(top_left + Point::new(0, sz as i32 - 1), Size::new(sz, 1))
                .into_styled(fill(dark))
                .draw(target)
                .ok();
            Rectangle::new(top_left + Point::new(sz as i32 - 1, 0), Size::new(1, sz))
                .into_styled(fill(dark))
                .draw(target)
                .ok();
        }
        // Flag symbol: small filled square in center
        if is_flagged && sz >= 6 {
            let fsz = (sz / 3).max(2);
            let fx = top_left.x + (sz as i32 - fsz as i32) / 2;
            let fy = top_left.y + (sz as i32 - fsz as i32) / 2;
            Rectangle::new(Point::new(fx, fy), Size::new(fsz, fsz))
                .into_styled(fill(rgb444(0x101820)))
                .draw(target)
                .ok();
        }
    } else if is_mine_revealed {
        // Mine revealed (game over)
        let bg = if is_hit { CELL_MINE_HIT } else { CELL_MINE };
        rect.into_styled(fill(bg)).draw(target).ok();
        // Small dark circle approximation: inner square
        if sz >= 6 {
            let isz = (sz * 2 / 5).max(2);
            let ix = top_left.x + (sz as i32 - isz as i32) / 2;
            let iy = top_left.y + (sz as i32 - isz as i32) / 2;
            Rectangle::new(Point::new(ix, iy), Size::new(isz, isz))
                .into_styled(fill(rgb444(0x600000)))
                .draw(target)
                .ok();
        }
    } else {
        // Revealed non-mine cell
        rect.into_styled(fill(CELL_EMPTY)).draw(target).ok();
        // Draw neighbor count as a colored number using the system font
        if neighbors > 0 && sz >= 8 {
            use crate::ui::display::BODY_FONT;
            use embedded_graphics::text::Alignment;
            use multi_mono_font::MultiMonoTextStyle;
            let color = number_color(neighbors);
            let cx = top_left.x + sz as i32 / 2;
            // Baseline roughly at 75% of cell height
            let cy = top_left.y + sz as i32 * 3 / 4;
            let mut s = heapless::String::<2>::new();
            s.put_u32(u32::from(neighbors));
            draw_text(
                target,
                &s,
                Point::new(cx, cy),
                MultiMonoTextStyle::new(BODY_FONT, color),
                Alignment::Center,
            );
        }
    }

    // Cursor: bright border, always inside the cell rect so it never bleeds
    // into the 1-px gap between cells (default StrokeAlignment::Center would).
    if cursor {
        let bw = if sz >= 10 { 2u32 } else { 1u32 };
        rect.into_styled(
            embedded_graphics::primitives::PrimitiveStyleBuilder::new()
                .stroke_color(CURSOR_COLOR)
                .stroke_width(bw)
                .stroke_alignment(StrokeAlignment::Inside)
                .build(),
        )
        .draw(target)
        .ok();
    }
}

/// Draws a large decorative minesweeper board for the game's start menu,
/// showing a partially-solved game in progress.
#[no_panic]
pub fn draw_ms_menu_board<D>(target: &mut D, top_left: Point)
where
    D: DrawTarget<Color = Rgb444>,
{
    const COLS: usize = 24;
    const ROWS: usize = 14;
    const PX: i32 = 10;
    // 0=hidden, 1-8=revealed(N neighbors), 9=empty revealed, 10=flagged
    #[rustfmt::skip]
    const BOARD: [u8; COLS * ROWS] = [
        0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0, // row 0
        0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0, // row 1
        0,0,0,0,0,0,0,0,0,0,1,1,1,0,0,0,0,0,0,0,0,0,0,0, // row 2
        0,0,0,0,0,0,0,0,0,1,9,9,1,2,0,0,0,0,0,0,0,0,0,0, // row 3
        0,0,0,0,0,0,0,0,1,9,9,9,9,1,0,0,0,0,0,0,0,0,0,0, // row 4
        0,0,0,0,0,0,0,1,9,9,9,9,9,9,2,0,0,0,0,0,0,0,0,0, // row 5
        0,0,0,0,0,0,1,9,9,9,9,9,9,9,1,0,0,0,0,0,0,0,0,0, // row 6
        0,0,0,0,10,1,9,9,1,1,9,9,9,2,0,0,0,0,0,0,0,0,0,0, // row 7
        0,0,0,0,0,2,9,9,2,9,9,9,2,0,0,0,0,0,0,0,0,0,0,0, // row 8
        0,0,0,0,0,0,1,9,9,1,2,0,0,0,0,0,0,0,0,0,0,0,0,0, // row 9
        0,0,0,0,0,0,0,1,9,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0, // row 10
        0,0,0,0,0,0,0,0,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0, // row 11
        0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0, // row 12
        0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0, // row 13
    ];
    for row in 0..ROWS {
        for col in 0..COLS {
            let v = BOARD[row * COLS + col];
            let p = top_left + Point::new(col as i32 * PX, row as i32 * PX);
            let sz = (PX - 1) as u32;
            let hidden = v == 0 || v == 10;
            let flagged = v == 10;
            let neighbors = if (1..=8).contains(&v) { v } else { 0 };
            draw_cell(
                target, p, sz, hidden, flagged, false, false, neighbors, false,
            );
        }
    }
}

/// Draws a small decorative minesweeper grid (a few cells in different states)
/// for use at the bottom of the game's options screen.
#[no_panic]
pub fn draw_ms_decor<D>(target: &mut D, top_left: Point)
where
    D: DrawTarget<Color = Rgb444>,
{
    // A 12×3 strip of cells at 10px each showing a partially-solved board.
    let cell = 10i32;
    let states: &[(bool, bool, u8)] = &[
        // (hidden, flagged, neighbor_count_if_revealed)
        (false, false, 1),
        (false, false, 2),
        (false, false, 3),
        (false, false, 0),
        (false, false, 0),
        (true, true, 0),
        (true, false, 0),
        (true, true, 0),
        (false, false, 1),
        (false, false, 2),
        (false, false, 1),
        (false, false, 0),
        (false, false, 0),
        (false, false, 0),
        (false, false, 0),
        (false, false, 1),
        (false, false, 2),
        (true, false, 0),
        (true, true, 0),
        (false, false, 2),
        (false, false, 3),
        (false, false, 2),
        (false, false, 1),
        (false, false, 0),
    ];
    let cols = 12usize;
    for (i, &(hidden, flagged, n)) in states.iter().enumerate() {
        let col = (i % cols) as i32;
        let row = (i / cols) as i32;
        let p = top_left + Point::new(col * cell, row * cell);
        draw_cell(
            target,
            p,
            (cell - 1) as u32,
            hidden,
            flagged,
            false,
            false,
            n,
            false,
        );
    }
}
