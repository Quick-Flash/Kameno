/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::text_ext::PutField as _;
use supren_no_panic::no_panic;
use supren_render::text::PutText as _;
use supren_render::text::draw_text;

use crate::Color;
use crate::tetris::options::TetrisOptions;
pub use crate::tetris::options::{ITEM_BACK, ITEM_COUNT, ITEM_HEIGHT, ITEM_LEVEL};
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use embedded_graphics::text::Alignment;
use heapless::String;
use multi_mono_font::MultiMonoTextStyle;

use super::theme::draw_stack;
use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TOKYO_BG, TOKYO_COMMENT};
use crate::ui::game_theme::{
    DECOR_H, draw_block_word, draw_menu_button, draw_option_row, fill, word_width,
};

const HINT: Rectangle = Rectangle::new(Point::new(0, 302), Size::new(240, 14));

const LOGO_WORD: &[u8] = b"OPTIONS";
const LOGO_BLOCK: i32 = 7;
const LOGO_Y: i32 = 16;

#[no_panic]
fn item_rect(i: usize) -> Rectangle {
    Rectangle::new(Point::new(20, 92 + i as i32 * 40), Size::new(200, 30))
}

/// Tetris options page — click-to-edit: center enters edit on the selected
/// row (value shows `< n >`), up/down or the encoder adjusts, center
/// confirms, left cancels. Pure display; state is owned by the renderer.
#[no_panic]
pub fn render<D>(target: &mut D, opts: &TetrisOptions, selected: usize, editing: bool)
where
    D: DrawTarget<Color = Rgb565>,
{
    let logo_x = (DISPLAY_WIDTH - word_width(LOGO_WORD, LOGO_BLOCK)) / 2;
    draw_block_word(target, LOGO_WORD, Point::new(logo_x, LOGO_Y), LOGO_BLOCK);
    draw_stack(target, Point::new(0, 296 - DECOR_H));

    let rows: [(&str, u8, Color); 2] = [
        ("LEVEL", opts.start_level, Color::Cyan),
        ("HEIGHT", opts.garbage_height, Color::Orange),
    ];
    for (i, (label, value, color)) in rows.iter().enumerate() {
        let mut v: String<8> = String::new();
        if editing && i == selected {
            v.put("< ").field(value).put(" >");
        } else {
            v.field(value);
        }
        draw_option_row(target, item_rect(i), label, &v, *color, i == selected);
    }
    draw_menu_button(
        target,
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
    HINT.into_styled(fill(TOKYO_BG)).draw(target).ok();
    draw_text(
        target,
        hint,
        Point::new(DISPLAY_WIDTH / 2, 312),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        Alignment::Center,
    );
}
