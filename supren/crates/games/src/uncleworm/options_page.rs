/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::text_ext::PutField as _;
pub use crate::uncleworm::options::{ITEM_BACK, ITEM_COUNT, ITEM_SPEED};
use crate::{Color, UncleWormOptions};
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use embedded_graphics::text::Alignment;
use heapless::String;
use multi_mono_font::MultiMonoTextStyle;
use supren_no_panic::no_panic;
use supren_render::text::PutText as _;
use supren_render::text::draw_text;

use super::theme::{DECOR_H, draw_uncle_title, draw_worm_decor};
use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TOKYO_BG, TOKYO_COMMENT};
use crate::ui::game_theme::{draw_menu_button, draw_option_row, fill};

const HINT: Rectangle = Rectangle::new(Point::new(0, 302), Size::new(240, 14));

#[no_panic]
fn item_rect(i: usize) -> Rectangle {
    Rectangle::new(Point::new(20, 120 + i as i32 * 40), Size::new(200, 30))
}

/// Uncle Worm options — click-to-edit `SPEED` (Slow/Medium/Fast), then back.
/// State owned by the renderer.
#[no_panic]
pub fn render<D>(target: &mut D, opts: &UncleWormOptions, selected: usize, editing: bool)
where
    D: DrawTarget<Color = Rgb565>,
{
    draw_uncle_title(target, DISPLAY_WIDTH / 2, 36);
    draw_worm_decor(target, Point::new(24, 296 - DECOR_H));

    let mut speed_val: String<12> = String::new();
    if editing && selected == ITEM_SPEED {
        let _ = speed_val.put("< ").field(opts.speed.label()).put(" >");
    } else {
        let _ = core::fmt::Write::write_str(&mut speed_val, opts.speed.label());
    }
    draw_option_row(
        target,
        item_rect(ITEM_SPEED),
        "SPEED",
        &speed_val,
        Color::Cyan,
        selected == ITEM_SPEED,
    );
    draw_menu_button(
        target,
        item_rect(ITEM_BACK),
        "BACK",
        Color::Blue,
        selected == ITEM_BACK,
    );

    let hint = if editing {
        "^v: change   ctr: done   back: cancel"
    } else {
        "back   ^v: nav   ctr: edit"
    };
    HINT.into_styled(fill(TOKYO_BG)).draw(target).ok();
    draw_text(
        target,
        hint,
        Point::new(DISPLAY_WIDTH / 2, 312),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        Alignment::Center,
    );
}
