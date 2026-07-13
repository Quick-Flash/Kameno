/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Per-game menu decoration dispatch. The shared flow pages (pause, scores,
//! initials) show whichever game they belong to, so they draw its motif
//! through here rather than hardcoding one game's look.

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::Point;
use matrix_gui::prelude::*;
use supren_games::GameId;

use super::{
    blockdude_theme, game2048_theme, minesweeper_theme, snake_theme, tetris_theme, uncleworm_theme,
};

/// Draws the active game's bottom-of-menu decoration at `top_left`.
pub(crate) fn draw<D>(game: GameId, ui: &mut Ui<'_, D, Rgb565>, top_left: Point)
where
    D: DrawTarget<Color = Rgb565>,
{
    match game {
        GameId::Tetris => tetris_theme::draw_stack(ui, top_left),
        GameId::Snake => snake_theme::draw_snake(ui, top_left),
        GameId::Game2048 => game2048_theme::draw_2048_decor(ui, top_left),
        GameId::UncleWorm => uncleworm_theme::draw_worm_decor(ui, top_left),
        // Block Dude only uses this (via the pause screen) — show its controls.
        GameId::BlockDude => blockdude_theme::draw_pause_controls(ui, top_left),
        // Celeste has no menu decoration.
        GameId::Celeste | GameId::Celeste2 => {}
        GameId::Minesweeper => minesweeper_theme::draw_ms_decor(ui, top_left),
        GameId::Arduventure => {}
    }
}
