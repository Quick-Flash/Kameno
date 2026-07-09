/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use matrix_gui::prelude::*;
use supren_games::Color;

use crate::ui::display::{BODY_FONT, TITLE_FONT, TOKYO_BG, TOKYO_COMMENT};
use crate::ui::pages::game_theme::{draw_menu_button, fill};

matrix_gui::free_form_region!(
    RegionId,
    (TITLE, 0, 4, 240, 28),
    (HINT, 0, 302, 240, 14),
);

/// Menu rows, in order.
pub const ITEM_COUNT: usize = 2;
pub const ITEM_START: usize = 0;
pub const ITEM_BACK: usize = 1;

fn item_rect(i: usize) -> Rectangle {
    Rectangle::new(Point::new(20, 140 + i as i32 * 40), Size::new(200, 30))
}

/// Celeste start menu. Pure display; selection/activation owned by the
/// renderer.
pub fn render<D>(ui: &mut Ui<'_, D, Rgb565>, selected: usize)
where
    D: DrawTarget<Color = Rgb565>,
{
    // Title background
    ui.draw(
        &Rectangle::new(Point::zero(), Size::new(240, 120))
            .into_styled(fill(TOKYO_BG)),
    )
    .ok();

    ui.lazy_draw(TITLE.id(), |ui| {
        ui.add(
            Label::new(TITLE, "CELESTE")
                .with_font(TITLE_FONT)
                .with_align(HorizontalAlign::Center)
                .with_color(Rgb565::new(31, 0, 10)), // PICO-8 red (#FF004D)
        )
    });

    draw_menu_button(
        ui,
        item_rect(ITEM_START),
        "START GAME",
        Color::Green,
        selected == ITEM_START,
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
