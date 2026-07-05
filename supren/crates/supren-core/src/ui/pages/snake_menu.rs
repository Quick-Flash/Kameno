/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use matrix_gui::prelude::*;
use supren_games::Color;

use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TOKYO_COMMENT};
use crate::ui::pages::game_theme::{DECOR_H, draw_menu_button};
use crate::ui::pages::snake_theme::{draw_snake, draw_snake_logo};

matrix_gui::free_form_region!(RegionId, (HINT, 0, 302, 240, 14),);

/// Menu rows, in order.
pub const ITEM_COUNT: usize = 4;
pub const ITEM_START: usize = 0;
pub const ITEM_OPTIONS: usize = 1;
pub const ITEM_SCORES: usize = 2;
pub const ITEM_BACK: usize = 3;

fn item_rect(i: usize) -> Rectangle {
    Rectangle::new(Point::new(20, 84 + i as i32 * 38), Size::new(200, 30))
}

/// Snake start menu — same shape as the tetris one, fewer rows. Pure
/// display; selection and activation are owned by the renderer.
pub fn render<D>(ui: &mut Ui<'_, D, Rgb565>, selected: usize)
where
    D: DrawTarget<Color = Rgb565>,
{
    // The "SNAKE" logo: gradient body letters + an eyed head reaching for an
    // apple. Block 8 leaves room for the head + apple within 240px.
    draw_snake_logo(ui, DISPLAY_WIDTH / 2, 12, 8);
    draw_snake(ui, Point::new(0, 296 - DECOR_H));

    draw_menu_button(
        ui,
        item_rect(ITEM_START),
        "START GAME",
        Color::Green,
        selected == ITEM_START,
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
