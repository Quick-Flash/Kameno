/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Reusable initials-entry widget.  Games call this from their own
//! Initials state and add their own decoration around it.

use crate::text_ext::PutField as _;
use supren_no_panic::no_panic;
use supren_render::text::draw_text;

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use embedded_graphics::text::Alignment;
use heapless::String;
use multi_mono_font::MultiMonoTextStyle;

use crate::Color;
use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TITLE_FONT, TOKYO_BG, TOKYO_COMMENT, TOKYO_FG};
use crate::ui::game_theme::{draw_menu_button, draw_title_text, fill};

const HINT: Rectangle = Rectangle::new(Point::new(0, 302), Size::new(240, 14));

const HEADER_Y: i32 = 14;

/// Letter tile geometry: three beveled tiles.
const TILE: u32 = 40;
const TILE_GAP: i32 = 12;
const TILE_COLORS: [Color; 3] = [Color::Cyan, Color::Yellow, Color::Purple];

#[no_panic]
fn tile_rect(i: usize) -> Rectangle {
    let total = 3 * TILE as i32 + 2 * TILE_GAP;
    let x0 = (DISPLAY_WIDTH - total) / 2;
    Rectangle::new(
        Point::new(x0 + i as i32 * (TILE as i32 + TILE_GAP), 152),
        Size::new(TILE, TILE),
    )
}

/// Render the initials-entry page with a plain-text header.  The caller
/// adds its own decoration (game logo, bottom motif) around this.
///
/// `value` is the formatted score/time string displayed above the tiles.
#[no_panic]
pub fn render<D>(
    target: &mut D,
    title_color: Rgb565,
    value: &str,
    initials: &[u8; 3],
    cursor: usize,
) where
    D: DrawTarget<Color = Rgb565>,
{
    draw_title_text(target, "HIGH SCORE", HEADER_Y + 20, title_color);

    draw_text(
        target,
        "enter your initials",
        Point::new(DISPLAY_WIDTH / 2, 62),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        Alignment::Center,
    );
    let mut txt: String<16> = String::new();
    txt.field(value);
    draw_text(
        target,
        &txt,
        Point::new(DISPLAY_WIDTH / 2, 108),
        MultiMonoTextStyle::new(TITLE_FONT, TOKYO_FG),
        Alignment::Center,
    );

    for (i, &ch) in initials.iter().enumerate() {
        let buf = [ch];
        let s = core::str::from_utf8(&buf).unwrap_or("A");
        draw_menu_button(target, tile_rect(i), s, TILE_COLORS[i], i == cursor);
    }

    HINT.into_styled(fill(TOKYO_BG)).draw(target).ok();
    draw_text(
        target,
        "^v: letter  <>: move  ctr: done",
        Point::new(DISPLAY_WIDTH / 2, 312),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        Alignment::Center,
    );
}
