/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::Color;
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use embedded_graphics::text::Alignment;
use multi_mono_font::MultiMonoTextStyle;
use supren_no_panic::no_panic;
use supren_render::text::draw_text;

use super::theme::draw_stack;
use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TOKYO_BG, TOKYO_COMMENT};
use crate::ui::game_theme::{DECOR_H, draw_block_word, draw_menu_button, fill, word_width};

const HINT: Rectangle = Rectangle::new(Point::new(0, 302), Size::new(240, 14));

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

#[no_panic]
fn item_rect(i: usize) -> Rectangle {
    Rectangle::new(Point::new(20, 68 + i as i32 * 36), Size::new(200, 30))
}

/// Tetris start menu — Start, options, high scores, back. Pure display;
/// selection and activation are owned by the renderer.
#[no_panic]
pub fn render<D>(target: &mut D, selected: usize)
where
    D: DrawTarget<Color = Rgb565>,
{
    let logo_x = (DISPLAY_WIDTH - word_width(LOGO_WORD, LOGO_BLOCK)) / 2;
    draw_block_word(target, LOGO_WORD, Point::new(logo_x, LOGO_Y), LOGO_BLOCK);
    draw_stack(target, Point::new(0, 296 - DECOR_H));

    draw_menu_button(
        target,
        item_rect(ITEM_START),
        "START GAME",
        Color::Green,
        selected == ITEM_START,
    );
    draw_menu_button(
        target,
        item_rect(ITEM_SPRINT),
        "SPRINT",
        Color::Yellow,
        selected == ITEM_SPRINT,
    );
    draw_menu_button(
        target,
        item_rect(ITEM_OPTIONS),
        "OPTIONS",
        Color::Cyan,
        selected == ITEM_OPTIONS,
    );
    draw_menu_button(
        target,
        item_rect(ITEM_SCORES),
        "HIGH SCORES",
        Color::Purple,
        selected == ITEM_SCORES,
    );
    draw_menu_button(
        target,
        item_rect(ITEM_BACK),
        "BACK",
        Color::Blue,
        selected == ITEM_BACK,
    );

    HINT.into_styled(fill(TOKYO_BG)).draw(target).ok();
    draw_text(
        target,
        "back   ^v: nav   ctr: select",
        Point::new(DISPLAY_WIDTH / 2, 312),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        Alignment::Center,
    );
}
