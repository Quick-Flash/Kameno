/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! 2048 gameplay — a 4×4 board of rounded numbered tiles under a compact HUD.
//! Its own look: warm value-graded tiles, no tetris blocks or snake cells.

use core::fmt::Write;

use crate::Game2048;
use crate::game2048::SIZE;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyleBuilder, Rectangle};
use embedded_graphics::text::{Alignment, Text};
use embedded_graphics::{draw_target::DrawTarget, pixelcolor::Rgb565};
use heapless::String;
use multi_mono_font::MultiMonoTextStyle;

use super::theme::{BOARD_BG, draw_2048_title, draw_tile};
use crate::ui::board::BoardGeometry;
use crate::ui::display::{
    rgb565, BODY_FONT, DISPLAY_WIDTH, TITLE_FONT, TOKYO_BG, TOKYO_COMMENT, TOKYO_FG,
};
use crate::ui::game_theme::fill;

const HUD: Rectangle = Rectangle::new(Point::new(0, 2), Size::new(240, 20));
const BOARD: Rectangle = Rectangle::new(Point::new(2, 26), Size::new(236, 236));

pub fn render<D>(target: &mut D, g: &Game2048, best_score: u32)
where
    D: DrawTarget<Color = Rgb565>,
{
    // ── HUD: SCORE left, BEST right ──
    HUD.into_styled(fill(TOKYO_BG)).draw(target).ok();
    let y = HUD.top_left.y + 14;
    let mut txt: String<20> = String::new();
    let _ = write!(txt, "SCORE {}", g.score);
    Text::with_alignment(
        &txt,
        Point::new(6, y),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG),
        Alignment::Left,
    )
    .draw(target)
    .ok();
    let mut txt: String<20> = String::new();
    let _ = write!(txt, "BEST {}", best_score.max(g.score));
    Text::with_alignment(
        &txt,
        Point::new(DISPLAY_WIDTH - 6, y),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        Alignment::Right,
    )
    .draw(target)
    .ok();

    // ── Board: a rounded panel of cells; tiles sit in each cell ──
    BOARD.into_styled(fill(BOARD_BG)).draw(target).ok();
    let geo = BoardGeometry::fit(BOARD, SIZE as i32, SIZE as i32, 4);
    for r in 0..SIZE {
        for c in 0..SIZE {
            let p = geo.cell_point(c as i32, r as i32);
            // A 1px gutter between tiles reads as the classic 2048 grid.
            draw_tile(
                target,
                p + Point::new(1, 1),
                (geo.cell - 2).max(1) as u32,
                g.board[r][c],
            );
        }
    }

    // ── Overlay: game over (or a subtle WIN banner up top) ──
    if g.game_over {
        let panel_w: u32 = 150;
        let panel_h: u32 = 70;
        let px = BOARD.top_left.x + (BOARD.size.width as i32 - panel_w as i32) / 2;
        let py = BOARD.top_left.y + (BOARD.size.height as i32 - panel_h as i32) / 2;
        let panel = Rectangle::new(Point::new(px, py), Size::new(panel_w, panel_h));
        panel.into_styled(fill(TOKYO_BG)).draw(target).ok();
        panel
            .into_styled(
                PrimitiveStyleBuilder::new()
                    .stroke_color(rgb565(0xF2C21B))
                    .stroke_width(2)
                    .build(),
            )
            .draw(target)
            .ok();
        Text::with_alignment(
            "GAME OVER",
            Point::new(px + panel_w as i32 / 2, py + 28),
            MultiMonoTextStyle::new(TITLE_FONT, TOKYO_FG),
            Alignment::Center,
        )
        .draw(target)
        .ok();
        let mut sc: String<20> = String::new();
        let _ = write!(sc, "SCORE {}", g.score);
        Text::with_alignment(
            &sc,
            Point::new(px + panel_w as i32 / 2, py + 52),
            MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
            Alignment::Center,
        )
        .draw(target)
        .ok();
    } else if g.won {
        // Non-blocking win badge (play continues past 2048).
        draw_2048_title(target, DISPLAY_WIDTH / 2, BOARD.top_left.y - 24, 0);
    }
}
