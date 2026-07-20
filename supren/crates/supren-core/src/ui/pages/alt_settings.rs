/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Alt-UI version of `settings` (the top-level settings list) — see
//! `alt_common`'s module doc for the shared mechanics this delegates to.
//!
//! The real `settings` page shows "Profile Settings #N" plus the active
//! profile name as a two-line button, and lets you switch profiles via a
//! hold-right shortcut (`MenuAction::OpenProfileSelect`) that has no
//! on-screen indication at all. This version shows the profile name
//! directly in the list (single line — there's no room for the two-line
//! "#N" + name layout at this font size) and adds a real, visible
//! "Switch Profile" item instead of relying on the hidden gesture.
//!
//! The name item is prefixed `"Profile: "` rather than shown
//! bare — a bare name floating in the list read as an unlabeled mystery
//! item, easy to miss as *the* thing "Switch Profile" (right below it)
//! acts on.

use core::fmt::Write as _;

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use heapless::String;

use crate::ui::display::RawPixelBytes;
use crate::ui::menu::MenuState;
use crate::ui::pages::alt_common;

pub const ITEM_COUNT: usize = 5;

/// Index of the "Switch Profile" item — special-cased in input handling
/// (needs the full `ProfileSelect` entry setup `OpenProfileSelect`'s
/// handler does elsewhere: `psel_selected`/`psel_scroll`/
/// `request_profile_names`), not a plain `MenuState` destination like
/// the others in `DESTINATIONS`.
pub const SWITCH_PROFILE_INDEX: usize = 2;

/// Which `MenuState` each item navigates to. `SWITCH_PROFILE_INDEX`'s
/// entry is an unused placeholder (see its own doc comment). Unlike
/// `alt_nav_menu`, `Back` here has a fixed destination
/// (`MenuState::Menu`) — matches `settings::render`'s own `Back` button,
/// which doesn't use `MenuSystem::from_page()` either.
pub const DESTINATIONS: [MenuState; ITEM_COUNT] = [
    MenuState::SettingsGroup(0),
    MenuState::SettingsGroup(1),
    MenuState::Menu, // placeholder — see SWITCH_PROFILE_INDEX
    MenuState::SettingsGroup(3),
    MenuState::Menu,
];

#[allow(clippy::too_many_arguments)]
pub fn render<D>(
    display: &mut D,
    glyph_cache: &mut alt_common::AltGlyphCache,
    position_scaled: i32,
    bounce_position_scaled: i32,
    selected: usize,
    active_profile_idx: u8,
    active_profile_name: &str,
    force_full: bool,
) -> (i32, i32)
where
    D: DrawTarget<Color = Rgb565> + RawPixelBytes,
{
    let mut profile_label: String<48> = String::new();
    if active_profile_name.is_empty() {
        let _ = write!(profile_label, "Profile #{}", active_profile_idx);
    } else {
        let _ = write!(profile_label, "Profile: {}", active_profile_name);
    }

    let labels: [&str; ITEM_COUNT] = [
        "Global",
        &profile_label,
        "Switch Profile",
        "Hardware",
        "Back",
    ];

    alt_common::render_list(
        display,
        glyph_cache,
        "SETTINGS",
        &labels,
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
    active_profile_idx: u8,
    active_profile_name: &str,
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
{
    let mut profile_label: String<48> = String::new();
    if active_profile_name.is_empty() {
        let _ = write!(profile_label, "Profile #{}", active_profile_idx);
    } else {
        let _ = write!(profile_label, "Profile: {}", active_profile_name);
    }

    let labels: [&str; ITEM_COUNT] = [
        "Global",
        &profile_label,
        "Switch Profile",
        "Hardware",
        "Back",
    ];

    alt_common::render_list_strip(
        display,
        glyph_cache,
        "SETTINGS",
        &labels,
        position_scaled,
        bounce_position_scaled,
        selected,
        window_y0,
        window_height,
    )
}
