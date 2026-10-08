/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::text_ext::PutField as _;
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

use crate::Color;
use crate::snake::options::SnakeOptions;
pub use crate::snake::options::{ITEM_BACK, ITEM_COUNT, ITEM_EDGES, ITEM_SIZE};
use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TOKYO_BG, TOKYO_COMMENT};
use crate::ui::game_theme::{DECOR_H, draw_menu_button, draw_option_row, fill};

use super::theme::{draw_snake, draw_snake_word, snake_word_width};

const HINT: Rectangle = Rectangle::new(Point::new(0, 302), Size::new(240, 14));

#[no_panic]
fn item_rect(i: usize) -> Rectangle {
    Rectangle::new(Point::new(20, 92 + i as i32 * 40), Size::new(200, 30))
}

/// Snake options page — click-to-edit `SIZE` (Small/Medium/Large), then back.
/// Mirrors the tetris options interaction; state owned by the renderer.
#[no_panic]
pub fn render<D>(target: &mut D, opts: &SnakeOptions, selected: usize, editing: bool)
where
    D: DrawTarget<Color = Rgb565>,
{
    const LOGO: &[u8] = b"OPTIONS";
    const LOGO_BLOCK: i32 = 7;
    let lx = (DISPLAY_WIDTH - snake_word_width(LOGO, LOGO_BLOCK)) / 2;
    draw_snake_word(target, LOGO, Point::new(lx, 14), LOGO_BLOCK);
    draw_snake(target, Point::new(0, 296 - DECOR_H));

    let edit_val = |mut out: String<12>, label: &str, editing_this: bool| -> String<12> {
        if editing_this {
            out.put("< ").field(label).put(" >");
        } else {
            let _ = core::fmt::Write::write_str(&mut out, label);
        }
        out
    };
    let size_val = edit_val(
        String::new(),
        opts.size.label(),
        editing && selected == ITEM_SIZE,
    );
    draw_option_row(
        target,
        item_rect(ITEM_SIZE),
        "SIZE",
        &size_val,
        Color::Cyan,
        selected == ITEM_SIZE,
    );
    let edge_val = edit_val(
        String::new(),
        opts.edge_label(),
        editing && selected == ITEM_EDGES,
    );
    draw_option_row(
        target,
        item_rect(ITEM_EDGES),
        "EDGES",
        &edge_val,
        Color::Orange,
        selected == ITEM_EDGES,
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
