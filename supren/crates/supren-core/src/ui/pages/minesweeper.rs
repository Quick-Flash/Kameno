/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Minesweeper gameplay — a scrollable grid with cursor, HUD (mines/flags/time),
//! and overlays for win and loss. The viewport follows the cursor with a
//! one-cell scroll margin so the player always sees one tile ahead.
//! When `show_overlay` is false (player dismissed the end-of-game panel by
//! moving the cursor), the full board is visible for inspection; the HUD
//! becomes a colored status bar and the overlay panel is hidden.

use core::fmt::Write;

use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyleBuilder, Rectangle};
use embedded_graphics::text::{Alignment, Text};
use embedded_graphics::{draw_target::DrawTarget, pixelcolor::Rgb565};
use heapless::String;
use matrix_gui::prelude::*;
use multi_mono_font::MultiMonoTextStyle;
use supren_games::Minesweeper;

use crate::ui::display::{
    BODY_FONT, DISPLAY_HEIGHT, DISPLAY_WIDTH, TITLE_FONT, TOKYO_BG, TOKYO_COMMENT, TOKYO_FG,
};
use crate::ui::pages::game_theme::fill;
use crate::ui::pages::minesweeper_theme::{CELL_MINE, draw_cell, number_color};

matrix_gui::free_form_region!(RegionId, (HUD, 0, 0, 240, 22), (BOARD, 0, 22, 240, 298),);

/// Full repaint of the minesweeper game — called on entry, after a reveal, or
/// after a cursor move. `now_ms` drives the live timer in the HUD.
/// `show_overlay` controls whether the end-of-game panel is drawn; when false
/// the HUD becomes a colored status bar and the board is fully visible.
pub fn render<D>(ui: &mut Ui<'_, D, Rgb565>, m: &Minesweeper, now_ms: u64, show_overlay: bool)
where
    D: DrawTarget<Color = Rgb565>,
{
    render_hud(ui, m, now_ms, show_overlay);
    render_board(ui, m);

    if show_overlay {
        if m.won {
            render_win_overlay(ui, m, now_ms);
        } else if m.game_over {
            render_game_over_overlay(ui, m);
        }
    }
}

pub fn render_hud<D>(ui: &mut Ui<'_, D, Rgb565>, m: &Minesweeper, now_ms: u64, show_overlay: bool)
where
    D: DrawTarget<Color = Rgb565>,
{
    let hud = HUD.rectangle();

    // Browse mode: solid colored bar shows game result, full board visible.
    if (m.game_over || m.won) && !show_overlay {
        let bc = if m.game_over {
            CELL_MINE
        } else {
            number_color(2)
        };
        ui.draw(&hud.into_styled(fill(bc))).ok();
        let label = if m.game_over { "GAME OVER" } else { "YOU WIN!" };
        ui.draw(&Text::with_alignment(
            label,
            Point::new(DISPLAY_WIDTH / 2, hud.top_left.y + 14),
            MultiMonoTextStyle::new(BODY_FONT, TOKYO_BG),
            Alignment::Center,
        ))
        .ok();
        return;
    }

    ui.draw(&hud.into_styled(fill(TOKYO_BG))).ok();

    let elapsed_s = m.elapsed_ms(now_ms) / 1000;
    let mins = elapsed_s / 60;
    let secs = elapsed_s % 60;

    let mut left: String<24> = String::new();
    let _ = write!(left, "M:{}/{}  F:{}", m.mines_remaining(), m.mines, m.flags);

    let mut right: String<20> = String::new();
    let _ = write!(right, "{:02}:{:02}", mins, secs);

    let y = hud.top_left.y + 15;
    ui.draw(&Text::with_alignment(
        &left,
        Point::new(6, y),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG),
        Alignment::Left,
    ))
    .ok();
    ui.draw(&Text::with_alignment(
        &right,
        Point::new(DISPLAY_WIDTH - 6, y),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        Alignment::Right,
    ))
    .ok();
}

fn render_board<D>(ui: &mut Ui<'_, D, Rgb565>, m: &Minesweeper)
where
    D: DrawTarget<Color = Rgb565>,
{
    let board = BOARD.rectangle();
    ui.draw(&board.into_styled(fill(TOKYO_BG))).ok();

    let cell = m.cell_px as i32;
    let (vcols, vrows) = m.view_dims();
    let (vx, vy) = m.viewport;
    let (cx, cy) = m.cursor;

    // Center the visible grid in the board area.
    let content_w = vcols as i32 * cell;
    let content_h = vrows as i32 * cell;
    let ox = board.top_left.x + (board.size.width as i32 - content_w) / 2;
    let oy = board.top_left.y + (board.size.height as i32 - content_h) / 2;

    for sr in 0..vrows as i32 {
        for sc in 0..vcols as i32 {
            let bc = vx as i32 + sc;
            let br = vy as i32 + sr;
            if bc >= m.cols as i32 || br >= m.rows as i32 {
                continue;
            }
            let cell_data = m.cell(bc as u8, br as u8);
            let p = Point::new(ox + sc * cell, oy + sr * cell);
            let sz = (cell - 1).max(1) as u32;
            let is_cursor = bc == cx as i32 && br == cy as i32;
            let is_mine_rev = cell_data.is_mine() && cell_data.is_revealed();

            draw_cell(
                ui,
                p,
                sz,
                !cell_data.is_revealed(),
                cell_data.is_flagged(),
                is_mine_rev,
                is_mine_rev && bc == cx as i32 && br == cy as i32,
                cell_data.neighbors(),
                is_cursor,
            );
        }
    }

    // Scroll indicators: small arrows when there's board outside the viewport.
    let total_cols = m.cols;
    let total_rows = m.rows;
    let arrow_color = TOKYO_FG;
    const HALF: i32 = 5; // arrow half-size → 11px total, visible at any zoom
    if (vx as i32 + vcols as i32) < total_cols as i32 {
        // Right arrow
        let ax = board.top_left.x + board.size.width as i32 - HALF - 2;
        let ay = board.top_left.y + board.size.height as i32 / 2;
        for dy in -HALF..=HALF {
            let w = (HALF - dy.abs()) as u32 + 1;
            ui.draw(
                &Rectangle::new(Point::new(ax + dy.abs(), ay + dy), Size::new(w, 1))
                    .into_styled(fill(arrow_color)),
            )
            .ok();
        }
    }
    if vx > 0 {
        // Left arrow
        let ax = board.top_left.x + 2;
        let ay = board.top_left.y + board.size.height as i32 / 2;
        for dy in -HALF..=HALF {
            let w = (HALF - dy.abs()) as u32 + 1;
            ui.draw(
                &Rectangle::new(Point::new(ax, ay + dy), Size::new(w, 1))
                    .into_styled(fill(arrow_color)),
            )
            .ok();
        }
    }
    if (vy as i32 + vrows as i32) < total_rows as i32 {
        // Down arrow
        let ax = board.top_left.x + board.size.width as i32 / 2;
        let ay = board.top_left.y + board.size.height as i32 - HALF - 2;
        for dx in -HALF..=HALF {
            let h = (HALF - dx.abs()) as u32 + 1;
            ui.draw(
                &Rectangle::new(Point::new(ax + dx, ay + dx.abs()), Size::new(1, h))
                    .into_styled(fill(arrow_color)),
            )
            .ok();
        }
    }
    if vy > 0 {
        // Up arrow
        let ax = board.top_left.x + board.size.width as i32 / 2;
        let ay = board.top_left.y + 2;
        for dx in -HALF..=HALF {
            let h = (HALF - dx.abs()) as u32 + 1;
            ui.draw(
                &Rectangle::new(Point::new(ax + dx, ay), Size::new(1, h))
                    .into_styled(fill(arrow_color)),
            )
            .ok();
        }
    }
}

/// Redraw a specific set of board cells at their current screen positions.
/// Cells equal to `m.cursor` receive the cursor highlight. Returns the dirty
/// pixel-row band covering all redrawn cells so the display task can transmit
/// only those rows. Returns `(DISPLAY_HEIGHT, 0)` if no cells were visible.
pub fn render_cells<D>(
    ui: &mut Ui<'_, D, Rgb565>,
    m: &Minesweeper,
    cells: &[(u8, u8)],
) -> (i32, i32)
where
    D: DrawTarget<Color = Rgb565>,
{
    let board = BOARD.rectangle();
    let cell_sz = m.cell_px as i32;
    let (vcols, vrows) = m.view_dims();
    let (vx, vy) = m.viewport;
    let content_w = vcols as i32 * cell_sz;
    let content_h = vrows as i32 * cell_sz;
    let ox = board.top_left.x + (board.size.width as i32 - content_w) / 2;
    let oy = board.top_left.y + (board.size.height as i32 - content_h) / 2;
    let sz = (cell_sz - 1).max(1) as u32;

    let mut y0 = DISPLAY_HEIGHT;
    let mut y1 = 0i32;

    for &pos in cells {
        let bc = pos.0 as i32;
        let br = pos.1 as i32;
        let sc = bc - vx as i32;
        let sr = br - vy as i32;
        if sc < 0 || sr < 0 || sc >= vcols as i32 || sr >= vrows as i32 {
            continue;
        }
        if bc >= m.cols as i32 || br >= m.rows as i32 {
            continue;
        }
        let p = Point::new(ox + sc * cell_sz, oy + sr * cell_sz);
        let cell_data = m.cell(bc as u8, br as u8);
        let is_cursor = pos == m.cursor;
        let is_mine_rev = cell_data.is_mine() && cell_data.is_revealed();
        draw_cell(
            ui,
            p,
            sz,
            !cell_data.is_revealed(),
            cell_data.is_flagged(),
            is_mine_rev,
            is_mine_rev && is_cursor,
            cell_data.neighbors(),
            is_cursor,
        );
        y0 = y0.min(p.y);
        y1 = y1.max(p.y + cell_sz);
    }

    (y0, y1)
}

fn render_game_over_overlay<D>(ui: &mut Ui<'_, D, Rgb565>, m: &Minesweeper)
where
    D: DrawTarget<Color = Rgb565>,
{
    let board = BOARD.rectangle();
    let panel_w: u32 = 160;
    let panel_h: u32 = 80;
    let px = board.top_left.x + (board.size.width as i32 - panel_w as i32) / 2;
    let py = board.top_left.y + (board.size.height as i32 - panel_h as i32) / 2;
    let panel = Rectangle::new(Point::new(px, py), Size::new(panel_w, panel_h));

    ui.draw(&panel.into_styled(fill(TOKYO_BG))).ok();
    ui.draw(
        &panel.into_styled(
            PrimitiveStyleBuilder::new()
                .stroke_color(CELL_MINE)
                .stroke_width(2)
                .build(),
        ),
    )
    .ok();
    ui.draw(&Text::with_alignment(
        "GAME OVER",
        Point::new(px + panel_w as i32 / 2, py + 28),
        MultiMonoTextStyle::new(TITLE_FONT, CELL_MINE),
        Alignment::Center,
    ))
    .ok();
    let mut info: String<24> = String::new();
    let _ = write!(info, "{} / {} revealed", m.revealed, m.non_mine_cells);
    ui.draw(&Text::with_alignment(
        &info,
        Point::new(px + panel_w as i32 / 2, py + 50),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        Alignment::Center,
    ))
    .ok();
    ui.draw(&Text::with_alignment(
        "move: browse   ctr: new",
        Point::new(px + panel_w as i32 / 2, py + 68),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        Alignment::Center,
    ))
    .ok();
}

fn render_win_overlay<D>(ui: &mut Ui<'_, D, Rgb565>, m: &Minesweeper, now_ms: u64)
where
    D: DrawTarget<Color = Rgb565>,
{
    let board = BOARD.rectangle();
    let panel_w: u32 = 160;
    let panel_h: u32 = 80;
    let px = board.top_left.x + (board.size.width as i32 - panel_w as i32) / 2;
    let py = board.top_left.y + (board.size.height as i32 - panel_h as i32) / 2;
    let panel = Rectangle::new(Point::new(px, py), Size::new(panel_w, panel_h));

    let win_color = number_color(2); // green
    ui.draw(&panel.into_styled(fill(TOKYO_BG))).ok();
    ui.draw(
        &panel.into_styled(
            PrimitiveStyleBuilder::new()
                .stroke_color(win_color)
                .stroke_width(2)
                .build(),
        ),
    )
    .ok();
    ui.draw(&Text::with_alignment(
        "YOU WIN!",
        Point::new(px + panel_w as i32 / 2, py + 28),
        MultiMonoTextStyle::new(TITLE_FONT, win_color),
        Alignment::Center,
    ))
    .ok();
    let elapsed_s = m.elapsed_ms(now_ms) / 1000;
    let mut time_str: String<16> = String::new();
    let _ = write!(time_str, "{}:{:02}", elapsed_s / 60, elapsed_s % 60);
    ui.draw(&Text::with_alignment(
        &time_str,
        Point::new(px + panel_w as i32 / 2, py + 50),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG),
        Alignment::Center,
    ))
    .ok();
    ui.draw(&Text::with_alignment(
        "move: browse   ctr: new",
        Point::new(px + panel_w as i32 / 2, py + 68),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        Alignment::Center,
    ))
    .ok();
}
