/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use matrix_gui::prelude::*;
use supren_games::tetris::Color;

use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TOKYO_COMMENT};
use crate::ui::pages::game_theme::{DECOR_H, draw_block_word, draw_menu_button, word_width};
use crate::ui::pages::tetris_theme::draw_stack;

matrix_gui::free_form_region!(RegionId, (HINT, 0, 302, 240, 14),);

/// Menu rows, in order.
pub const ITEM_COUNT: usize = 5;
pub const ITEM_START: usize = 0;
pub const ITEM_SPRINT: usize = 1;
pub const ITEM_OPTIONS: usize = 2;
pub const ITEM_SCORES: usize = 3;
pub const ITEM_BACK: usize = 4;

const LOGO_WORD: &[u8] = b"TETRIS";
const LOGO_BLOCK: i32 = 8;
const LOGO_Y: i32 = 16;

fn item_rect(i: usize) -> Rectangle {
    Rectangle::new(Point::new(20, 68 + i as i32 * 36), Size::new(200, 30))
}

/// Tetris start menu — Start, options, high scores, back. Pure display;
/// selection and activation are owned by the renderer.
pub fn render<D>(ui: &mut Ui<'_, D, Rgb565>, selected: usize)
where
    D: DrawTarget<Color = Rgb565>,
{
    // Decorations and rows are raw primitives (no widget state): this page
    // only renders on entry repaints and selection changes, so unconditional
    // redraws are cheap and always correct.
    let logo_x = (DISPLAY_WIDTH - word_width(LOGO_WORD, LOGO_BLOCK)) / 2;
    draw_block_word(ui, LOGO_WORD, Point::new(logo_x, LOGO_Y), LOGO_BLOCK);
    draw_stack(ui, Point::new(0, 296 - DECOR_H));

    draw_menu_button(
        ui,
        item_rect(ITEM_START),
        "START GAME",
        Color::Green,
        selected == ITEM_START,
    );
    draw_menu_button(
        ui,
        item_rect(ITEM_SPRINT),
        "SPRINT",
        Color::Yellow,
        selected == ITEM_SPRINT,
    );
    draw_menu_button(
        ui,
        item_rect(ITEM_OPTIONS),
        "OPTIONS",
        Color::Cyan,
        selected == ITEM_OPTIONS,
    );
    draw_menu_button(
        ui,
        item_rect(ITEM_SCORES),
        "HIGH SCORES",
        Color::Purple,
        selected == ITEM_SCORES,
    );
    draw_menu_button(
        ui,
        item_rect(ITEM_BACK),
        "BACK",
        Color::Blue,
        selected == ITEM_BACK,
    );

    ui.lazy_draw(HINT.id(), |ui| {
        ui.add(
            Label::new(HINT, "< back   ^v: nav   ctr: select")
                .with_font(BODY_FONT)
                .with_color(TOKYO_COMMENT)
                .with_align(HorizontalAlign::Center),
        )
    });
}
