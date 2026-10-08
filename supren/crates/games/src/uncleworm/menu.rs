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

use super::theme::{DECOR_H, draw_uncle_title, draw_worm_decor};
use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TOKYO_BG, TOKYO_COMMENT};
use crate::ui::game_theme::{draw_menu_button, fill};

const HINT: Rectangle = Rectangle::new(Point::new(0, 302), Size::new(240, 14));

/// Menu rows, in order.
pub const ITEM_COUNT: usize = 4;
pub const ITEM_START: usize = 0;
pub const ITEM_OPTIONS: usize = 1;
pub const ITEM_SCORES: usize = 2;
pub const ITEM_BACK: usize = 3;

#[no_panic]
fn item_rect(i: usize) -> Rectangle {
    Rectangle::new(Point::new(20, 110 + i as i32 * 40), Size::new(200, 30))
}

/// Uncle Worm start menu. Pure display; selection/activation owned by the
/// renderer.
#[no_panic]
pub fn render<D>(target: &mut D, selected: usize)
where
    D: DrawTarget<Color = Rgb565>,
{
    draw_uncle_title(target, DISPLAY_WIDTH / 2, 40);
    draw_worm_decor(target, Point::new(24, 296 - DECOR_H));

    draw_menu_button(
        target,
        item_rect(ITEM_START),
        "START GAME",
        Color::Green,
        selected == ITEM_START,
    );
    draw_menu_button(
        target,
        item_rect(ITEM_OPTIONS),
        "OPTIONS",
        Color::Orange,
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
