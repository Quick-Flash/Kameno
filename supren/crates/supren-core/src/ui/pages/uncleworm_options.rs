/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyleBuilder, Rectangle};
use embedded_graphics::text::{Alignment, Text};
use heapless::String;
use matrix_gui::prelude::*;
use multi_mono_font::MultiMonoTextStyle;
use supren_games::{Color, UncleWormOptions};

use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TOKYO_BG, TOKYO_COMMENT};
use crate::ui::pages::game_theme::{draw_menu_button, draw_option_row};
use crate::ui::pages::uncleworm_theme::{DECOR_H, draw_uncle_title, draw_worm_decor};

matrix_gui::free_form_region!(RegionId, (HINT, 0, 302, 240, 14),);

/// Rows, in order — speed, then back.
pub const ITEM_COUNT: usize = 2;
pub const ITEM_SPEED: usize = 0;
pub const ITEM_BACK: usize = 1;

fn item_rect(i: usize) -> Rectangle {
    Rectangle::new(Point::new(20, 120 + i as i32 * 40), Size::new(200, 30))
}

/// Uncle Worm options — click-to-edit `SPEED` (Slow/Medium/Fast), then back.
/// State owned by the renderer.
pub fn render<D>(
    ui: &mut Ui<'_, D, Rgb565>,
    opts: &UncleWormOptions,
    selected: usize,
    editing: bool,
) where
    D: DrawTarget<Color = Rgb565>,
{
    draw_uncle_title(ui, DISPLAY_WIDTH / 2, 36);
    draw_worm_decor(ui, Point::new(24, 296 - DECOR_H));

    let mut speed_val: String<12> = String::new();
    if editing && selected == ITEM_SPEED {
        let _ =
            core::fmt::Write::write_fmt(&mut speed_val, format_args!("< {} >", opts.speed.label()));
    } else {
        let _ = core::fmt::Write::write_str(&mut speed_val, opts.speed.label());
    }
    draw_option_row(
        ui,
        item_rect(ITEM_SPEED),
        "SPEED",
        &speed_val,
        Color::Cyan,
        selected == ITEM_SPEED,
    );
    draw_menu_button(
        ui,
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
    ui.draw(
        &HINT
            .rectangle()
            .into_styled(PrimitiveStyleBuilder::new().fill_color(TOKYO_BG).build()),
    )
    .ok();
    ui.draw(&Text::with_alignment(
        hint,
        Point::new(DISPLAY_WIDTH / 2, 312),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        Alignment::Center,
    ))
    .ok();
}
