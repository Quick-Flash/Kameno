/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Block Dude gameplay — a tile world drawn with the original 16×16 sprites,
//! scrolled by a camera that follows the dude (levels are wider than the
//! screen). Turn-based, so the whole board is redrawn each move (cheap at
//! that cadence), double-buffered like 2048.

use core::fmt::Write;

use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyleBuilder, Rectangle};
use embedded_graphics::text::{Alignment, Text};
use embedded_graphics::{draw_target::DrawTarget, pixelcolor::Rgb565};
use heapless::String;
use matrix_gui::prelude::*;
use multi_mono_font::MultiMonoTextStyle;
use supren_games::BlockDude;
use supren_games::blockdude::EMPTY;

use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TITLE_FONT, TOKYO_BG, TOKYO_COMMENT, TOKYO_FG};
use crate::ui::pages::blockdude_theme::{ACCENT, SKY, TILE, draw_carried, draw_dude, draw_tile};
use crate::ui::pages::game_theme::fill;

// A two-line HUD strip (stats + a control hint), then the board.
const HUD_H: i32 = 28;
const BOARD_Y: i32 = HUD_H;
const BOARD_H: i32 = 320 - HUD_H;
const SCREEN_W: i32 = 240;

/// Camera coordinate along one axis: the world pixel drawn at the view's
/// start. If the level is smaller than the view it's pinned to the end (so
/// short levels sit on the floor); otherwise the camera follows the player,
/// clamped to the level bounds.
fn cam(follow: i32, level_px: i32, view_px: i32) -> i32 {
    let max = level_px - view_px;
    if max <= 0 { max } else { follow.clamp(0, max) }
}

/// Camera `(x, y)` in world pixels for the current player position.
fn camera(g: &BlockDude) -> (i32, i32) {
    let px = g.x as i32 * TILE + TILE / 2;
    let py = g.y as i32 * TILE + TILE / 2;
    let cx = cam(px - SCREEN_W / 2, g.width() as i32 * TILE, SCREEN_W);
    let cy = cam(py - BOARD_H / 2, g.height() as i32 * TILE, BOARD_H);
    (cx, cy)
}

fn draw_hud<D>(ui: &mut Ui<'_, D, Rgb565>, g: &BlockDude, best: u16)
where
    D: DrawTarget<Color = Rgb565>,
{
    ui.draw(
        &Rectangle::new(Point::zero(), Size::new(SCREEN_W as u32, HUD_H as u32))
            .into_styled(fill(TOKYO_BG)),
    )
    .ok();
    let y = 11;
    let bright = MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG);
    let dim = MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT);
    let mut t: String<16> = String::new();
    let _ = write!(t, "LEVEL {}", g.level + 1);
    ui.draw(&Text::with_alignment(
        &t,
        Point::new(6, y),
        bright,
        Alignment::Left,
    ))
    .ok();
    let mut t: String<16> = String::new();
    let _ = write!(t, "MOVES {}", g.moves);
    ui.draw(&Text::with_alignment(
        &t,
        Point::new(DISPLAY_WIDTH / 2, y),
        dim,
        Alignment::Center,
    ))
    .ok();
    if best > 0 {
        let mut t: String<16> = String::new();
        let _ = write!(t, "BEST {best}");
        ui.draw(&Text::with_alignment(
            &t,
            Point::new(DISPLAY_WIDTH - 6, y),
            dim,
            Alignment::Right,
        ))
        .ok();
    }
    // Second line: a persistent, simplified control hint (kept short to fit).
    ui.draw(&Text::with_alignment(
        "L/R move  DN grab  WHEEL undo/redo",
        Point::new(DISPLAY_WIDTH / 2, 24),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        Alignment::Center,
    ))
    .ok();
}

fn draw_solved<D>(ui: &mut Ui<'_, D, Rgb565>, g: &BlockDude)
where
    D: DrawTarget<Color = Rgb565>,
{
    let (pw, ph): (u32, u32) = (180, 74);
    let px = (SCREEN_W - pw as i32) / 2;
    let py = BOARD_Y + (BOARD_H - ph as i32) / 2;
    let panel = Rectangle::new(Point::new(px, py), Size::new(pw, ph));
    ui.draw(&panel.into_styled(fill(TOKYO_BG))).ok();
    ui.draw(
        &panel.into_styled(
            PrimitiveStyleBuilder::new()
                .stroke_color(ACCENT)
                .stroke_width(2)
                .build(),
        ),
    )
    .ok();
    ui.draw(&Text::with_alignment(
        "SOLVED!",
        Point::new(px + pw as i32 / 2, py + 26),
        MultiMonoTextStyle::new(TITLE_FONT, ACCENT),
        Alignment::Center,
    ))
    .ok();
    let mut t: String<24> = String::new();
    let _ = write!(t, "{} moves  -  press any", g.moves);
    ui.draw(&Text::with_alignment(
        &t,
        Point::new(px + pw as i32 / 2, py + ph as i32 - 14),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        Alignment::Center,
    ))
    .ok();
}

/// The controls legend, shown until the player makes their first move on a
/// level (so we always learn the buttons, without eating board space in play).
fn draw_controls<D>(ui: &mut Ui<'_, D, Rgb565>)
where
    D: DrawTarget<Color = Rgb565>,
{
    const ROWS: [(&str, &str); 5] = [
        ("LEFT / RIGHT", "walk / climb"),
        ("UP", "forward"),
        ("DOWN", "grab / drop"),
        ("WHEEL", "undo / redo"),
        ("HOLD CTR", "pause"),
    ];
    let (pw, ph): (u32, u32) = (210, 116);
    let px = (SCREEN_W - pw as i32) / 2;
    let py = BOARD_Y + (BOARD_H - ph as i32) / 2;
    let panel = Rectangle::new(Point::new(px, py), Size::new(pw, ph));
    ui.draw(&panel.into_styled(fill(TOKYO_BG))).ok();
    ui.draw(
        &panel.into_styled(
            PrimitiveStyleBuilder::new()
                .stroke_color(ACCENT)
                .stroke_width(2)
                .build(),
        ),
    )
    .ok();
    ui.draw(&Text::with_alignment(
        "CONTROLS",
        Point::new(px + pw as i32 / 2, py + 16),
        MultiMonoTextStyle::new(BODY_FONT, ACCENT),
        Alignment::Center,
    ))
    .ok();
    let key = MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG);
    let act = MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT);
    for (i, (k, a)) in ROWS.iter().enumerate() {
        let y = py + 34 + i as i32 * 15;
        ui.draw(&Text::with_alignment(
            k,
            Point::new(px + 12, y),
            key,
            Alignment::Left,
        ))
        .ok();
        ui.draw(&Text::with_alignment(
            a,
            Point::new(px + pw as i32 - 12, y),
            act,
            Alignment::Right,
        ))
        .ok();
    }
}

/// Full page draw — HUD, the visible slice of the tile map, and the dude.
pub fn render<D>(ui: &mut Ui<'_, D, Rgb565>, g: &BlockDude, best: u16)
where
    D: DrawTarget<Color = Rgb565>,
{
    // Board background.
    ui.draw(
        &Rectangle::new(
            Point::new(0, BOARD_Y),
            Size::new(SCREEN_W as u32, BOARD_H as u32),
        )
        .into_styled(fill(SKY)),
    )
    .ok();

    let (cam_x, cam_y) = camera(g);
    let screen = |c: i32, r: i32| Point::new(c * TILE - cam_x, BOARD_Y + r * TILE - cam_y);

    let first_col = (cam_x / TILE).max(0);
    let last_col = ((cam_x + SCREEN_W) / TILE + 1).min(g.width() as i32);
    let first_row = (cam_y / TILE).max(0);
    let last_row = ((cam_y + BOARD_H) / TILE + 1).min(g.height() as i32);
    for c in first_col..last_col {
        for r in first_row..last_row {
            let t = g.tile(c as i16, r as i16);
            if t != EMPTY {
                draw_tile(ui, screen(c, r), t);
            }
        }
    }

    // The dude, and the block above his head when carrying.
    let dude = screen(g.x as i32, g.y as i32);
    if g.holding {
        draw_carried(ui, dude - Point::new(0, TILE));
    }
    draw_dude(ui, dude, g.facing_right);

    // HUD drawn last so tiles that scrolled up under it are covered.
    draw_hud(ui, g, best);

    if g.won {
        draw_solved(ui, g);
    } else if !g.started() {
        draw_controls(ui);
    }
}
