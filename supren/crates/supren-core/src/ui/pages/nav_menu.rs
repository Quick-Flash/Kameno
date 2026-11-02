/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The top-level menu: FLY and PLAY sections as rows, SETUP as tiles.

use heapless::String;
use supren_no_panic::no_panic;

use super::widgets::{self, Font, Window};
use crate::ui::display::RawPixelBytes;
use crate::ui::menu::MenuState;
use crate::ui::pages::common;
use crate::ui::text::PutText as _;
use crate::ui::theme::theme;

pub const ITEM_COUNT: usize = 12;
/// Focus order: FLY rows, PLAY rows, SETUP tiles (left to right, top to
/// bottom), then Back.
const LABELS: [&str; ITEM_COUNT] = [
    "Stick Inputs",
    "ELRS",
    "HID Output",
    "Games",
    "Music",
    "Settings",
    "Raw Inputs",
    "Control Cal.",
    "Stick Cal.",
    "CPU Usage",
    "About",
    "Back",
];

/// Which `MenuState` each item navigates to. The last entry (`Back`) is a
/// placeholder value, never actually used — input handling special-cases
/// that index to `MenuSystem::exit_menu()` instead, since "back" has no
/// fixed destination.
pub const DESTINATIONS: [MenuState; ITEM_COUNT] = [
    MenuState::StickInputs,
    MenuState::Elrs,
    MenuState::HidOutputs,
    MenuState::Games,
    MenuState::Music,
    MenuState::Settings,
    MenuState::RawInputs,
    MenuState::ButtonCalibration,
    MenuState::StickCalibration,
    MenuState::MainMenu,
    MenuState::About,
    MenuState::Menu,
];

/// (label, first item, item count) of the two row sections.
const SECTIONS: [(&str, usize, usize); 2] = [("FLY", 0, 3), ("PLAY", 3, 2)];
const TILES_FIRST: usize = 5;
const TILE_COUNT: usize = 6;
const ITEM_H: i32 = 20;
/// Item height plus the gap below it.
const ITEM_STEP: i32 = ITEM_H + 3;

const BACK: usize = ITEM_COUNT - 1;

/// Item below `i`: rows step down, tiles go down their own column, the
/// bottom tiles wrap to Back (the title card), and Back leads to the top row.
#[no_panic]
pub fn below(i: usize) -> usize {
    match i.checked_sub(TILES_FIRST) {
        None => i + 1,
        Some(k) if k + 2 < TILE_COUNT => i + 2,
        Some(k) if k < TILE_COUNT => BACK,
        Some(_) => 0,
    }
}

/// Item above `i`: the reverse of [`below`]; Back leads to the bottom-left
/// tile and the first tile row to the last PLAY row.
#[no_panic]
pub fn above(i: usize) -> usize {
    match i.checked_sub(TILES_FIRST) {
        None if i == 0 => BACK,
        None => i - 1,
        Some(k) if k >= TILE_COUNT => TILES_FIRST + TILE_COUNT - 2,
        Some(k) if k >= 2 => i - 2,
        Some(_) => TILES_FIRST - 1,
    }
}

/// The tile left of item `i` in the SETUP grid, if any.
#[no_panic]
pub fn tile_left(i: usize) -> Option<usize> {
    let k = i.checked_sub(TILES_FIRST)?;
    (k < TILE_COUNT && k % 2 == 1).then(|| i - 1)
}

/// The tile right of item `i` in the SETUP grid, if any.
#[no_panic]
pub fn tile_right(i: usize) -> Option<usize> {
    let k = i.checked_sub(TILES_FIRST)?;
    (k + 1 < TILE_COUNT && k % 2 == 0).then(|| i + 1)
}

#[no_panic]
pub fn render_strip<D>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    selected: usize,
    profile_name: &str,
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
{
    let win = Window {
        y0: window_y0,
        height: window_height,
    };
    let t = theme();
    common::blit_background_rows_windowed(display, window_y0, window_height);

    // Title card, also the Back item: name and active profile.
    let back = selected == BACK;
    let pressed = widgets::pressed();
    let (title_ink, profile_ink) = match (back, pressed) {
        (true, true) => (t.on_accent, t.on_accent),
        (true, false) => (t.text, t.muted),
        _ => (t.accent, t.muted),
    };
    if back {
        widgets::focus_box(display, win, 9, 7, 222, 34, t.radius);
    } else {
        widgets::rect(display, win, 9, 7, 222, 34, t.radius, t.surface);
    }
    widgets::text(
        display,
        glyph_cache,
        win,
        Font::Bold,
        17,
        10,
        "< Supren",
        title_ink,
    );
    let mut profile: String<32> = String::new();
    profile.put("Profile: ").put(if profile_name.is_empty() {
        "-"
    } else {
        profile_name
    });
    widgets::text(
        display,
        glyph_cache,
        win,
        Font::Small,
        17,
        27,
        &profile,
        profile_ink,
    );

    // FLY and PLAY rows, then the SETUP tiles: each item its own card. The
    // focused row is a step taller; a focused tile keeps its size and its
    // font steps up instead.
    let mut y = 46;
    for (label, first, count) in SECTIONS {
        widgets::text(
            display,
            glyph_cache,
            win,
            Font::Small,
            12,
            y,
            label,
            t.muted,
        );
        y += 12;
        for i in first..first + count {
            let focused = i == selected;
            let h = if focused {
                ITEM_H + widgets::FOCUS_GROW
            } else {
                ITEM_H
            };
            item_card(display, win, 9, y, 222, h, focused);
            let (font, ink, dim) = widgets::row_ink(focused);
            let top = widgets::row_text_top(y, focused);
            let name = LABELS.get(i).copied().unwrap_or_default();
            widgets::text(display, glyph_cache, win, font, 17, top, name, ink);
            widgets::text_right(display, glyph_cache, win, font, 223, top, ">", dim);
            y += h + 3;
        }
        y += 4;
    }
    widgets::text(
        display,
        glyph_cache,
        win,
        Font::Small,
        12,
        y,
        "SETUP",
        t.muted,
    );
    y += 12;
    for k in 0..TILE_COUNT {
        let i = TILES_FIRST + k;
        let tx = 9 + (k as i32 % 2) * 112;
        let ty = y + (k as i32 / 2) * ITEM_STEP;
        let focused = i == selected;
        item_card(display, win, tx, ty, 110, ITEM_H, focused);
        let name = LABELS.get(i).copied().unwrap_or_default();
        if focused {
            let (_, ink, _) = widgets::row_ink(true);
            widgets::text(
                display,
                glyph_cache,
                win,
                Font::Body,
                tx + 6,
                ty + 2,
                name,
                ink,
            );
        } else {
            widgets::text(
                display,
                glyph_cache,
                win,
                Font::Small,
                tx + 7,
                ty + 4,
                name,
                t.text,
            );
        }
    }
    widgets::footer(display, glyph_cache, win, "Up/Down: choose", "Center: open");
}

/// Card behind one menu item; the focused one gets the focus box.
#[no_panic]
fn item_card<D: RawPixelBytes>(
    display: &mut D,
    win: Window,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    focused: bool,
) {
    let t = theme();
    if focused {
        widgets::focus_box(display, win, x, y, w, h, t.radius);
    } else {
        widgets::rect(display, win, x, y, w, h, t.radius, t.surface);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes the menu, settings hub and games list to `$SUPREN_UI_DUMP`:
    /// `SUPREN_UI_DUMP=/some/dir cargo test -p supren-core dump_menu_pages -- --ignored`
    #[test]
    fn up_down_stay_in_their_column() {
        // Music -> Settings (left column), down the left column, then Back.
        assert_eq!(below(4), 5);
        assert_eq!(below(5), 7);
        assert_eq!(below(7), 9);
        assert_eq!(below(9), BACK);
        // Right column stays right until Back.
        assert_eq!(below(6), 8);
        assert_eq!(below(10), BACK);
        assert_eq!(below(BACK), 0);
        assert_eq!(above(BACK), 9);
        assert_eq!(above(8), 6);
        assert_eq!(above(6), 4);
        assert_eq!(above(5), 4);
        assert_eq!(above(0), BACK);
        assert_eq!(below(1), 2);
    }

    #[test]
    fn left_right_move_between_tile_columns() {
        // Settings | Raw Inputs, Control Cal. | Stick Cal., CPU Usage | About
        assert_eq!(tile_right(5), Some(6));
        assert_eq!(tile_left(6), Some(5));
        assert_eq!(tile_right(6), None);
        assert_eq!(tile_left(5), None);
        assert_eq!(tile_right(9), Some(10));
        // Rows and Back stay put.
        assert_eq!(tile_left(0), None);
        assert_eq!(tile_right(4), None);
        assert_eq!(tile_right(11), None);
        assert_eq!(tile_left(11), None);
    }

    #[test]
    #[ignore = "writes images; run by hand"]
    fn dump_menu_pages() {
        let mut cache = common::GlyphCache::new();
        common::warm_glyph_cache(&mut cache);
        widgets::dump_page("menu", |strip, y0| {
            render_strip(strip, &mut cache, 3, "Quad 5in", y0, 32);
        });
        widgets::dump_page("settings-hub", |strip, y0| {
            super::super::settings::render_strip(strip, &mut cache, 1, 0, "Quad 5in", y0, 32);
        });
        widgets::dump_page("games", |strip, y0| {
            super::super::games::render_strip(strip, &mut cache, 9, y0, 32);
        });
    }
}
