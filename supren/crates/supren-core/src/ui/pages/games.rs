/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The games page: the drone simulator as a bar, the two consoles as large
//! tiles (each opens its ROM list), then the other games as small tiles.
//! Back is the header.

use supren_games::GameId;
use supren_no_panic::no_panic;

use heapless::String;

use crate::ui::display::RawPixelBytes;
use crate::ui::pages::common;
use crate::ui::pages::widgets::{self, Font, Window};
use crate::ui::text::PutText as _;
use crate::ui::theme::theme;

/// One more than `GameId::COUNT`, for the trailing "Back" row — derived
/// so registering a game with `define_games!` is enough to make it show
/// up in this menu too, with no second list to keep in sync.
pub const ITEM_COUNT: usize = GameId::COUNT + 1;

/// Menu order stays separate from registration order because registration
/// order assigns persistent flash keys.
pub const MENU_ORDER: [GameId; GameId::COUNT] = [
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
    GameId::Mario,
    GameId::Cryomancer,
    GameId::CursedFlail,
    GameId::HotWax,
    GameId::Checkmate,
    GameId::GameBoy,
    GameId::NES,
    GameId::DroneSim,
];

/// Item order: the simulator, Game Boy, NES, the other games, then Back.
pub const SIM: usize = 0;
pub const GAME_BOY: usize = 1;
pub const NES: usize = 2;
const TILES_FIRST: usize = 3;
const OTHER_COUNT: usize = GameId::COUNT - 3;
/// Index of Back: the header.
pub const BACK: usize = GameId::COUNT;

/// `MENU_ORDER` without the simulator and the consoles.
const OTHER: [GameId; OTHER_COUNT] = {
    let mut out = [GameId::Tetris; OTHER_COUNT];
    let (mut i, mut n) = (0, 0);
    while i < GameId::COUNT {
        let game = MENU_ORDER[i];
        if !matches!(game, GameId::DroneSim | GameId::GameBoy | GameId::NES) {
            out[n] = game;
            n += 1;
        }
        i += 1;
    }
    out
};

/// The game item `i` starts, if it is one (not a console or Back).
#[no_panic]
pub fn game_at(i: usize) -> Option<GameId> {
    match i {
        SIM => Some(GameId::DroneSim),
        _ => OTHER.get(i.checked_sub(TILES_FIRST)?).copied(),
    }
}

const SIM_Y: i32 = 36;
const SIM_H: i32 = 24;
const CONSOLES_Y: i32 = SIM_Y + SIM_H + 18;
const CONSOLE_H: i32 = 44;
const TILES_Y: i32 = CONSOLES_Y + CONSOLE_H + 18;
pub(super) const TILE_H: i32 = 20;
pub(super) const TILE_STEP: i32 = TILE_H + 3;
/// Tile rows that fit between the consoles and the footer.
const ROWS_SHOWN: usize = ((302 - TILES_Y + 3) / TILE_STEP) as usize;

/// Item below `i`: the bar leads to Game Boy, the consoles to the tiles
/// under them, tiles down their column, the last row to Back.
#[no_panic]
pub fn below(i: usize) -> usize {
    match i {
        SIM => GAME_BOY,
        GAME_BOY | NES => i + 2,
        BACK => SIM,
        _ if i + 2 < BACK => i + 2,
        _ => BACK,
    }
}

/// Item above `i`: the reverse of [`below`].
#[no_panic]
pub fn above(i: usize) -> usize {
    match i {
        SIM => BACK,
        GAME_BOY | NES => SIM,
        BACK => TILES_FIRST + (OTHER_COUNT - 1) / 2 * 2,
        _ => i - 2,
    }
}

/// The item left of `i`, if any.
#[no_panic]
pub fn left(i: usize) -> Option<usize> {
    match i {
        NES => Some(GAME_BOY),
        _ if i > TILES_FIRST && i < BACK && (i - TILES_FIRST) % 2 == 1 => Some(i - 1),
        _ => None,
    }
}

/// The item right of `i`, if any.
#[no_panic]
pub fn right(i: usize) -> Option<usize> {
    match i {
        GAME_BOY => Some(NES),
        _ if i >= TILES_FIRST && i + 1 < BACK && (i - TILES_FIRST).is_multiple_of(2) => Some(i + 1),
        _ => None,
    }
}

#[no_panic]
pub fn render_strip<D>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    selected: usize,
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
    widgets::list_header(display, glyph_cache, win, "Games", selected == BACK);

    // The simulator, across the full width.
    let focused = selected == SIM;
    item_box(display, win, 9, SIM_Y, 222, SIM_H, focused);
    let (font, ink, dim) = widgets::row_ink(focused);
    widgets::text(
        display,
        glyph_cache,
        win,
        font,
        17,
        SIM_Y + 4,
        "Drone Sim",
        ink,
    );
    widgets::text_right(display, glyph_cache, win, font, 223, SIM_Y + 4, ">", dim);

    // Consoles: a lettered badge, the name and the folder its ROMs are in.
    widgets::text(
        display,
        glyph_cache,
        win,
        Font::Small,
        12,
        CONSOLES_Y - 12,
        "CONSOLES",
        t.muted,
    );
    for (i, name, letter, folder, tint) in [
        (GAME_BOY, "Game Boy", "G", "/GB", t.good),
        (NES, "NES", "N", "/NES", t.bad),
    ] {
        let x = 9 + (i - GAME_BOY) as i32 * 112;
        let focused = selected == i;
        item_box(display, win, x, CONSOLES_Y, 110, CONSOLE_H, focused);
        let (_, ink, _) = widgets::row_ink(focused);
        let sub = if focused && widgets::pressed() {
            ink
        } else {
            t.muted
        };
        let y = CONSOLES_Y;
        widgets::rect(display, win, x + 7, y + 7, 30, 30, t.radius - 2, tint);
        widgets::text(
            display,
            glyph_cache,
            win,
            Font::Bold,
            x + 18,
            y + 14,
            letter,
            t.canvas,
        );
        widgets::text(
            display,
            glyph_cache,
            win,
            Font::Body,
            x + 43,
            y + 6,
            name,
            ink,
        );
        widgets::text(
            display,
            glyph_cache,
            win,
            Font::Small,
            x + 43,
            y + 25,
            folder,
            sub,
        );
    }

    // The other games, two to a row, scrolling with the focus.
    widgets::text(
        display,
        glyph_cache,
        win,
        Font::Small,
        12,
        TILES_Y - 12,
        "GAMES",
        t.muted,
    );
    let rows = OTHER_COUNT.div_ceil(2);
    let first_row = match selected.checked_sub(TILES_FIRST) {
        Some(k) if selected < BACK => (k / 2)
            .saturating_sub(ROWS_SHOWN / 2)
            .min(rows.saturating_sub(ROWS_SHOWN)),
        _ => 0,
    };
    for k in first_row * 2..((first_row + ROWS_SHOWN) * 2).min(OTHER_COUNT) {
        let Some(game) = OTHER.get(k) else {
            break;
        };
        let x = 9 + (k % 2) as i32 * 112;
        let y = TILES_Y + (k / 2 - first_row) as i32 * TILE_STEP;
        if y >= window_y0 + window_height || y + TILE_H <= window_y0 {
            continue;
        }
        tile(
            display,
            glyph_cache,
            win,
            x,
            y,
            game.display_name(),
            selected == TILES_FIRST + k,
        );
    }
    let mut range: String<16> = String::new();
    range
        .put_u32(first_row as u32 * 2 + 1)
        .put("-")
        .put_u32(((first_row + ROWS_SHOWN) * 2).min(OTHER_COUNT) as u32)
        .put(" of ")
        .put_u32(OTHER_COUNT as u32);
    widgets::footer(display, glyph_cache, win, &range, "Center: open");
}

/// A 110-wide game tile. Focused, the name steps up a font size when it
/// fits, and scrolls when it is too long for the tile.
#[no_panic]
pub(super) fn tile<D: RawPixelBytes>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    win: Window,
    x: i32,
    y: i32,
    name: &str,
    focused: bool,
) {
    item_box(display, win, x, y, 110, TILE_H, focused);
    let body = focused && Font::Body.width(name) <= 98;
    let (font, top) = if body {
        (Font::Body, y + 2)
    } else {
        (Font::Small, y + 4)
    };
    let (_, ink, _) = widgets::row_ink(focused);
    let mut label: String<40> = String::new();
    if focused {
        let _ = label.push_str(widgets::scroll_text(name, 16));
    } else if name.chars().count() <= 16 {
        let _ = label.push_str(name);
    } else {
        for ch in name.chars().take(13) {
            let _ = label.push(ch);
        }
        let _ = label.push_str("...");
    }
    widgets::text(display, glyph_cache, win, font, x + 6, top, &label, ink);
}

/// A card, or the focus box when focused.
#[no_panic]
fn item_box<D: RawPixelBytes>(
    display: &mut D,
    win: Window,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    focused: bool,
) {
    if focused {
        widgets::focus_box(display, win, x, y, w, h, theme().radius);
    } else {
        widgets::card(display, win, x, y, w, h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_moves_by_column() {
        assert_eq!(below(SIM), GAME_BOY);
        assert_eq!(below(NES), TILES_FIRST + 1);
        assert_eq!(above(TILES_FIRST), GAME_BOY);
        assert_eq!(above(TILES_FIRST + 1), NES);
        assert_eq!(above(GAME_BOY), SIM);
        assert_eq!(above(SIM), BACK);
        assert_eq!(below(BACK), SIM);
        assert_eq!(below(BACK - 1), BACK);
        assert_eq!(right(GAME_BOY), Some(NES));
        assert_eq!(left(TILES_FIRST + 1), Some(TILES_FIRST));
        assert_eq!(left(TILES_FIRST), None);
        assert_eq!(right(BACK), None);
        assert_eq!(game_at(SIM), Some(GameId::DroneSim));
        assert_eq!(game_at(NES), None);
        assert!(!OTHER.contains(&GameId::NES));
    }

    /// `SUPREN_UI_DUMP=/some/dir cargo test -p supren-core dump_games -- --ignored`
    #[test]
    #[ignore = "writes images; run by hand"]
    fn dump_games() {
        let mut cache = common::GlyphCache::new();
        common::warm_glyph_cache(&mut cache);
        widgets::dump_page("games-home", |strip, y0| {
            render_strip(strip, &mut cache, TILES_FIRST + 5, y0, 32);
        });
    }
}
