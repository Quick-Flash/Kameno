/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! UI version of `games` (the games list) — see `common`'s module
//! doc for the shared mechanics this delegates to.

use supren_games::GameId;

use crate::ui::display::RawPixelBytes;
use crate::ui::pages::common;

/// One more than `GameId::COUNT`, for the trailing "Back" row — derived
/// so registering a game with `define_games!` is enough to make it show
/// up in this menu too, with no second list to keep in sync.
pub const ITEM_COUNT: usize = GameId::COUNT + 1;

/// `GameId::ALL` (registration order) plus "Back" as the final label.
/// The destination for row `idx < GameId::COUNT` is simply
/// `GameId::ALL[idx]` — `GameId::ALL` already *is* the destinations
/// list, so there's no separate array to fall out of sync with `LABELS`.
const LABELS: [&str; ITEM_COUNT] = {
    let mut labels = [""; ITEM_COUNT];
    let mut i = 0;
    while i < GameId::COUNT {
        labels[i] = GameId::ALL[i].display_name();
        i += 1;
    }
    labels[GameId::COUNT] = "Back";
    labels
};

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
