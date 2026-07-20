/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Alt-UI version of `nav_menu` (the top-level nav list) — see
//! `alt_common`'s module doc for the shared mechanics this delegates to.

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;

use crate::ui::display::RawPixelBytes;
use crate::ui::menu::MenuState;
use crate::ui::pages::alt_common;

pub const ITEM_COUNT: usize = 6;
const LABELS: [&str; ITEM_COUNT] = [
    "CPU Usage",
    "Calibration",
    "Settings",
    "Games",
    "About",
    "Back",
];

/// Which `MenuState` each item navigates to. The last entry (`Back`) is a
/// placeholder value, never actually used — input handling special-cases
/// that index to `MenuSystem::from_page()` instead, since "back" has no
/// fixed destination (mirrors `nav_menu::render`'s `back_page` parameter).
pub const DESTINATIONS: [MenuState; ITEM_COUNT] = [
    MenuState::MainMenu,
    MenuState::Calibration,
    MenuState::Settings,
    MenuState::Games,
    MenuState::About,
    MenuState::Menu,
];

#[allow(clippy::too_many_arguments)]
pub fn render<D>(
    display: &mut D,
    glyph_cache: &mut alt_common::AltGlyphCache,
    position_scaled: i32,
    bounce_position_scaled: i32,
    selected: usize,
    force_full: bool,
) -> (i32, i32)
where
    D: DrawTarget<Color = Rgb565> + RawPixelBytes,
{
    alt_common::render_list(
        display,
        glyph_cache,
        "MENU",
        &LABELS,
        position_scaled,
        bounce_position_scaled,
        selected,
        force_full,
    )
}

/// Real strip/DMA-window entry point (rendering overhaul's literal
/// Phase 5) — see `alt_common::render_list_strip`'s doc comment.
#[allow(clippy::too_many_arguments)]
pub fn render_strip<D>(
    display: &mut D,
    glyph_cache: &mut alt_common::AltGlyphCache,
    position_scaled: i32,
    bounce_position_scaled: i32,
    selected: usize,
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
{
    alt_common::render_list_strip(
        display,
        glyph_cache,
        "MENU",
        &LABELS,
        position_scaled,
        bounce_position_scaled,
        selected,
        window_y0,
        window_height,
    )
}
