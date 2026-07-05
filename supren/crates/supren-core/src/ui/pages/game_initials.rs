/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::fmt::Write;

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use embedded_graphics::text::{Alignment, Text};
use heapless::String;
use matrix_gui::prelude::*;
use multi_mono_font::MultiMonoTextStyle;
use supren_games::{Color, GameId};

use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TITLE_FONT, TOKYO_COMMENT, TOKYO_FG};
use crate::ui::pages::game_decor;
use crate::ui::pages::game_theme::{
    DECOR_H, draw_block_word, draw_menu_button, draw_title_text, word_width,
};

matrix_gui::free_form_region!(
    RegionId,
    (LETTERS, 48, 150, 144, 44),
    (HINT, 0, 302, 240, 14),
);

const HEADER_WORD: &[u8] = b"HIGH SCORE";
const HEADER_BLOCK: i32 = 5;
const HEADER_Y: i32 = 14;

/// Letter tile geometry inside the LETTERS region: three beveled tiles.
const TILE: u32 = 40;
const TILE_GAP: i32 = 12;
const TILE_COLORS: [Color; 3] = [Color::Cyan, Color::Yellow, Color::Purple];

fn tile_rect(i: usize) -> Rectangle {
    let total = 3 * TILE as i32 + 2 * TILE_GAP;
    let x0 = (DISPLAY_WIDTH - total) / 2;
    Rectangle::new(
        Point::new(x0 + i as i32 * (TILE as i32 + TILE_GAP), 152),
        Size::new(TILE, TILE),
    )
}

/// Arcade-style initials entry, in the game's visual language: block-letter
/// header, the score you earned, and three beveled letter tiles (the cursor
/// tile is solid, like a focused menu button). Up/down changes the letter,
/// left/right moves, center confirms.
pub fn render<D>(
    ui: &mut Ui<'_, D, Rgb565>,
    game: GameId,
    value: &str,
    initials: &[u8; 3],
    cursor: usize,
) where
    D: DrawTarget<Color = Rgb565>,
{
    // Block letters are Tetris's signature; other games get plain text.
    if game == GameId::Tetris {
        let header_x = (DISPLAY_WIDTH - word_width(HEADER_WORD, HEADER_BLOCK)) / 2;
        draw_block_word(
            ui,
            HEADER_WORD,
            Point::new(header_x, HEADER_Y),
            HEADER_BLOCK,
        );
    } else {
        draw_title_text(
            ui,
            "HIGH SCORE",
            HEADER_Y + 20,
            crate::ui::display::ACCENT_TITLE,
        );
    }

    // "NEW BEST" tag + the earned score, front and center.
    ui.draw(&Text::with_alignment(
        "enter your initials",
        Point::new(DISPLAY_WIDTH / 2, 62),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        Alignment::Center,
    ))
    .ok();
    let mut txt: String<16> = String::new();
    let _ = write!(txt, "{value}");
    ui.draw(&Text::with_alignment(
        &txt,
        Point::new(DISPLAY_WIDTH / 2, 108),
        MultiMonoTextStyle::new(TITLE_FONT, TOKYO_FG),
        Alignment::Center,
    ))
    .ok();

    // Three letter tiles; the cursor's tile renders like a focused menu
    // button (solid beveled block, dark glyph).
    for (i, &ch) in initials.iter().enumerate() {
        let buf = [ch];
        let s = core::str::from_utf8(&buf).unwrap_or("A");
        draw_menu_button(ui, tile_rect(i), s, TILE_COLORS[i], i == cursor);
    }

    game_decor::draw(game, ui, Point::new(0, 296 - DECOR_H));

    ui.lazy_draw(HINT.id(), |ui| {
        ui.add(
            Label::new(HINT, "^v: letter  <>: move  ctr: done")
                .with_font(BODY_FONT)
                .with_color(TOKYO_COMMENT)
                .with_align(HorizontalAlign::Center),
        )
    });
}
