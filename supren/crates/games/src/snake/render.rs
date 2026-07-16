/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Snake gameplay — its own look, distinct from tetris: a near-full-screen
//! playfield with a thick border that lines up exactly with the grid, a faint
//! in-field grid, rounded cells, a head with eyes, an apple, and a single
//! compact HUD line (no tetris-style side panel, no block-letter text).
//!
//! Two render paths: [`render`] draws the whole page (on page entry / new
//! game), and [`render_step`] applies just one step's delta (a couple of
//! cells) so per-frame work stays O(1) as the snake grows. Snake runs
//! single-buffered, so the persistent framebuffer makes the delta valid.

use core::fmt::Write;

use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyleBuilder, Rectangle};
use embedded_graphics::text::{Alignment, Text};
use embedded_graphics::{draw_target::DrawTarget, pixelcolor::Rgb565};
use heapless::String;
use multi_mono_font::MultiMonoTextStyle;

use crate::Color;
use crate::snake::Snake;
use crate::ui::board::{BoardGeometry, draw_grid};
use crate::ui::display::{
    BODY_FONT, DISPLAY_WIDTH, TITLE_FONT, TOKYO_BG, TOKYO_COMMENT, TOKYO_FG, rgb565,
};
use crate::ui::game_theme::{cell_shades, fill};

use super::theme::{
    SNAKE_BG, draw_food, draw_head, draw_round_cell, draw_snake_word, snake_word_width,
};

// A compact HUD strip up top; the board takes essentially the rest of the
// screen (snake is its own game — it doesn't need tetris's stat column).
const HUD: Rectangle = Rectangle::new(Point::new(0, 2), Size::new(240, 20));
const BOARD: Rectangle = Rectangle::new(Point::new(2, 26), Size::new(236, 292));

/// Board border thickness (px) — chunky so the edge reads at every size.
const BORDER: i32 = 3;
/// Faint in-field grid, like the tetris playfield.
const GRID_COLOR: Rgb565 = rgb565(0x1A2A1A);

/// Board geometry for the current grid size.
fn geo(s: &Snake) -> (BoardGeometry, Rectangle) {
    BoardGeometry::framed(BOARD, s.width() as i32, s.height() as i32, BORDER)
}

/// The compact HUD line: SCORE left, LENGTH center, BEST right.
fn draw_hud<D>(target: &mut D, s: &Snake, best_score: u32)
where
    D: DrawTarget<Color = Rgb565>,
{
    HUD.into_styled(fill(TOKYO_BG)).draw(target).ok();
    let bright = MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG);
    let dim = MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT);
    let y = HUD.top_left.y + 14;
    let mut txt: String<20> = String::new();
    let _ = write!(txt, "SCORE {}", s.score);
    Text::with_alignment(&txt, Point::new(6, y), bright, Alignment::Left)
        .draw(target)
        .ok();
    let mut txt: String<16> = String::new();
    let _ = write!(txt, "LENGTH {}", s.len);
    Text::with_alignment(
        &txt,
        Point::new(DISPLAY_WIDTH / 2, y),
        dim,
        Alignment::Center,
    )
    .draw(target)
    .ok();
    let mut txt: String<20> = String::new();
    let _ = write!(txt, "BEST {}", best_score.max(s.score));
    Text::with_alignment(
        &txt,
        Point::new(DISPLAY_WIDTH - 6, y),
        dim,
        Alignment::Right,
    )
    .draw(target)
    .ok();
}

/// Clears one grid cell back to the field background. Cells are drawn one
/// pixel smaller than the pitch, so the 1px grid lines live in the gap and are
/// left untouched — no grid restore needed.
fn clear_cell<D>(target: &mut D, g: &BoardGeometry, cell: (i8, i8))
where
    D: DrawTarget<Color = Rgb565>,
{
    let b = g.block();
    Rectangle::new(g.cell_point(cell.0 as i32, cell.1 as i32), Size::new(b, b))
        .into_styled(fill(SNAKE_BG))
        .draw(target)
        .ok();
}

/// The game-over overlay (drawn over whatever board is already on screen).
fn draw_game_over<D>(target: &mut D, s: &Snake, accent: Rgb565)
where
    D: DrawTarget<Color = Rgb565>,
{
    let panel_w: u32 = 130;
    let panel_h: u32 = 108;
    let px = BOARD.top_left.x + (BOARD.size.width as i32 - panel_w as i32) / 2;
    let py = BOARD.top_left.y + (BOARD.size.height as i32 - panel_h as i32) / 2;
    let panel = Rectangle::new(Point::new(px, py), Size::new(panel_w, panel_h));
    panel.into_styled(fill(TOKYO_BG)).draw(target).ok();
    panel
        .into_styled(
            PrimitiveStyleBuilder::new()
                .stroke_color(accent)
                .stroke_width(2)
                .build(),
        )
        .draw(target)
        .ok();
    const GO_BLOCK: i32 = 7;
    let word_x = |w: &[u8]| px + (panel_w as i32 - snake_word_width(w, GO_BLOCK)) / 2;
    draw_snake_word(
        target,
        b"GAME",
        Point::new(word_x(b"GAME"), py + 12),
        GO_BLOCK,
    );
    draw_snake_word(
        target,
        b"OVER",
        Point::new(word_x(b"OVER"), py + 50),
        GO_BLOCK,
    );
    let mut sc: String<20> = String::new();
    let _ = write!(sc, "SCORE {}", s.score);
    Text::with_alignment(
        &sc,
        Point::new(px + panel_w as i32 / 2, py + 98),
        MultiMonoTextStyle::new(TITLE_FONT, TOKYO_FG),
        Alignment::Center,
    )
    .draw(target)
    .ok();
}

/// Full page draw — the whole board and every segment. Used on page entry and
/// on a fresh game (see [`render_step`] for the per-frame delta path).
pub fn render<D>(target: &mut D, s: &Snake, best_score: u32)
where
    D: DrawTarget<Color = Rgb565>,
{
    draw_hud(target, s, best_score);

    // Board: a frame that hugs the grid exactly, the dark field, then grid.
    let (g, frame) = geo(s);
    let green = cell_shades(Color::Green);
    frame.into_styled(fill(green.1)).draw(target).ok();
    g.content_rect()
        .into_styled(fill(SNAKE_BG))
        .draw(target)
        .ok();
    draw_grid(target, &g, GRID_COLOR);

    let block = g.block();
    let cell_point = |c: (i8, i8)| g.cell_point(c.0 as i32, c.1 as i32);
    draw_food(target, cell_point(s.food), block, SNAKE_BG);
    for i in (0..s.len).rev() {
        let p = cell_point(s.segment(i));
        if i == 0 {
            draw_head(target, p, block, s.direction(), SNAKE_BG);
        } else {
            draw_round_cell(target, p, block, Color::Green, SNAKE_BG);
        }
    }

    if s.game_over {
        draw_game_over(target, s, green.0);
    }
}

/// Applies a single step's delta to the persistent framebuffer: clear the
/// vacated tail (if the snake didn't grow), redraw the previous head as a
/// plain body cell (dropping its eyes), draw the new head, refresh the apple,
/// and the HUD. O(1) regardless of length.
pub fn render_step<D>(target: &mut D, s: &Snake, cleared: Option<(i8, i8)>, best: u32)
where
    D: DrawTarget<Color = Rgb565>,
{
    let (g, _) = geo(s);
    let green = cell_shades(Color::Green);

    if s.game_over {
        // The snake didn't move on the fatal step — just lay the overlay over
        // the existing board.
        draw_game_over(target, s, green.0);
        return;
    }

    let block = g.block();
    if let Some(tail) = cleared {
        clear_cell(target, &g, tail);
    }
    // Old head → plain body (removes the eyes); new head with eyes.
    if s.len >= 2 {
        let old = s.segment(1);
        draw_round_cell(
            target,
            g.cell_point(old.0 as i32, old.1 as i32),
            block,
            Color::Green,
            SNAKE_BG,
        );
    }
    let head = s.segment(0);
    draw_head(
        target,
        g.cell_point(head.0 as i32, head.1 as i32),
        block,
        s.direction(),
        SNAKE_BG,
    );
    // The apple only moves when eaten (then its old cell is now the head), so
    // a single redraw keeps it correct.
    draw_food(
        target,
        g.cell_point(s.food.0 as i32, s.food.1 as i32),
        block,
        SNAKE_BG,
    );
    draw_hud(target, s, best);
}
