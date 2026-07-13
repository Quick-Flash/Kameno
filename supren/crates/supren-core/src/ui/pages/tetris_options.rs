/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::fmt::Write;

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use heapless::String;
use matrix_gui::prelude::*;
use supren_games::TetrisOptions;
use supren_games::tetris::Color;

use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TOKYO_COMMENT};
use crate::ui::pages::game_theme::{
    DECOR_H, draw_block_word, draw_menu_button, draw_option_row, word_width,
};
use crate::ui::pages::tetris_theme::draw_stack;

matrix_gui::free_form_region!(RegionId, (HINT, 0, 302, 240, 14),);

/// Rows, in order — two adjustable options, then back.
pub const ITEM_COUNT: usize = 3;
pub const ITEM_LEVEL: usize = 0;
pub const ITEM_HEIGHT: usize = 1;
pub const ITEM_BACK: usize = 2;

const LOGO_WORD: &[u8] = b"OPTIONS";
const LOGO_BLOCK: i32 = 7;
const LOGO_Y: i32 = 16;

fn item_rect(i: usize) -> Rectangle {
    Rectangle::new(Point::new(20, 92 + i as i32 * 40), Size::new(200, 30))
}

/// Tetris options page — click-to-edit: center enters edit on the selected
/// row (value shows `< n >`), up/down or the encoder adjusts, center
/// confirms, left cancels. Pure display; state is owned by the renderer.
pub fn render<D>(ui: &mut Ui<'_, D, Rgb565>, opts: &TetrisOptions, selected: usize, editing: bool)
where
    D: DrawTarget<Color = Rgb565>,
{
    let logo_x = (DISPLAY_WIDTH - word_width(LOGO_WORD, LOGO_BLOCK)) / 2;
    draw_block_word(ui, LOGO_WORD, Point::new(logo_x, LOGO_Y), LOGO_BLOCK);
    draw_stack(ui, Point::new(0, 296 - DECOR_H));

    let rows: [(&str, u8, Color); 2] = [
        ("LEVEL", opts.start_level, Color::Cyan),
        ("HEIGHT", opts.garbage_height, Color::Orange),
    ];
    for (i, (label, value, color)) in rows.iter().enumerate() {
        let mut v: String<8> = String::new();
        if editing && i == selected {
            let _ = write!(v, "< {value} >");
        } else {
            let _ = write!(v, "{value}");
        }
        draw_option_row(ui, item_rect(i), label, &v, *color, i == selected);
    }
    draw_menu_button(
        ui,
        item_rect(ITEM_BACK),
        "BACK",
        Color::Blue,
        selected == ITEM_BACK,
    );

    // Mode-dependent hint. Not lazy: it must swap when edit mode toggles,
    // and the renderer full-repaints this page on every state change anyway.
    let hint = if editing {
        "^v: change   ctr: done   back: cancel"
    } else {
        "back   ^v: nav   ctr: edit"
    };
    ui.draw(
        &HINT.rectangle().into_styled(
            embedded_graphics::primitives::PrimitiveStyleBuilder::new()
                .fill_color(crate::ui::display::TOKYO_BG)
                .build(),
        ),
    )
    .ok();
    ui.draw(&embedded_graphics::text::Text::with_alignment(
        hint,
        Point::new(DISPLAY_WIDTH / 2, 312),
        multi_mono_font::MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        embedded_graphics::text::Alignment::Center,
    ))
    .ok();
}
