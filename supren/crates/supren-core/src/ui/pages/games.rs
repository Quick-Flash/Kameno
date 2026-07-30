/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! UI version of `games` (the games list) — see `common`'s module
//! doc for the shared mechanics this delegates to.

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use supren_games::GameId;

use crate::ui::display::RawPixelBytes;
use crate::ui::pages::common;

pub const ITEM_COUNT: usize = 17;
const LABELS: [&str; ITEM_COUNT] = [
    "Tetris",
    "Snake",
    "2048",
    "Uncle Worm",
    "Block Dude",
    "Celeste",
    "Celeste 2",
    "Minesweeper",
    "Arduventure",
    "Ardynia",
    "Balmung",
    "Just One Boss",
    "PicoZelda",
    "Blood Moon",
    "Fissure Blade",
    "Cryomancer",
    "Back",
];

/// Which game each of the first 15 items launches. Index 15 (`Back`) has
/// no `GameId` — input handling special-cases that index directly rather
/// than needing a sentinel value here (mirrors `games::Dest::Back`).
pub const DESTINATIONS: [GameId; ITEM_COUNT - 1] = [
    GameId::Tetris,
    GameId::Snake,
    GameId::Game2048,
    GameId::UncleWorm,
    GameId::BlockDude,
    GameId::Celeste,
    GameId::Celeste2,
    GameId::Minesweeper,
    GameId::Arduventure,
    GameId::Ardynia,
    GameId::Balmung,
    GameId::JustOneBoss,
    GameId::PicoZelda,
    GameId::BloodMoon,
    GameId::FissureBlade,
    GameId::Cryomancer,
];

#[allow(clippy::too_many_arguments)]
pub fn render<D>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    position_scaled: i32,
    bounce_position_scaled: i32,
    selected: usize,
    force_full: bool,
) -> (i32, i32)
where
    D: DrawTarget<Color = Rgb565> + RawPixelBytes,
{
    common::render_list(
        display,
        glyph_cache,
        "GAMES",
        &LABELS,
        position_scaled,
        bounce_position_scaled,
        selected,
        force_full,
    )
}

/// Real strip/DMA-window entry point (rendering overhaul's literal
/// Phase 5) — see `common::render_list_strip`'s doc comment.
#[allow(clippy::too_many_arguments)]
pub fn render_strip<D>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    position_scaled: i32,
    bounce_position_scaled: i32,
    selected: usize,
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
{
    common::render_list_strip(
        display,
        glyph_cache,
        "GAMES",
        &LABELS,
        position_scaled,
        bounce_position_scaled,
        selected,
        window_y0,
        window_height,
    )
}
