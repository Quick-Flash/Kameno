/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! UI version of `nav_menu` (the top-level nav list) — see
//! `common`'s module doc for the shared mechanics this delegates to.

use crate::ui::display::RawPixelBytes;
use crate::ui::menu::MenuState;
use crate::ui::pages::common;
use supren_no_panic::no_panic;

pub const ITEM_COUNT: usize = 12;
const LABELS: [&str; ITEM_COUNT] = [
    "CPU Usage",
    "Control Calibration",
    "Stick Calibration",
    "Raw Inputs",
    "HID Output",
    "Stick Inputs",
    "ELRS",
    "Settings",
    "Games",
    "Music",
    "About",
    "Back",
];

/// Which `MenuState` each item navigates to. The last entry (`Back`) is a
/// placeholder value, never actually used — input handling special-cases
/// that index to `MenuSystem::exit_menu()` instead, since "back" has no
/// fixed destination.
pub const DESTINATIONS: [MenuState; ITEM_COUNT] = [
    MenuState::MainMenu,
    MenuState::ButtonCalibration,
    MenuState::StickCalibration,
    MenuState::RawInputs,
    MenuState::HidOutputs,
    MenuState::StickInputs,
    MenuState::Elrs,
    MenuState::Settings,
    MenuState::Games,
    MenuState::Music,
    MenuState::About,
    MenuState::Menu,
];

#[allow(clippy::too_many_arguments)]
#[no_panic]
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
        "MENU",
        &LABELS,
        position_scaled,
        bounce_position_scaled,
        selected,
        window_y0,
        window_height,
    )
}
