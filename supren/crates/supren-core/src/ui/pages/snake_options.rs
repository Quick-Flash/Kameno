/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use heapless::String;
use matrix_gui::prelude::*;
use supren_games::{Color, SnakeOptions};

use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TOKYO_BG, TOKYO_COMMENT};
use crate::ui::pages::game_theme::{DECOR_H, draw_menu_button, draw_option_row};
use crate::ui::pages::snake_theme::{draw_snake, draw_snake_word, snake_word_width};

matrix_gui::free_form_region!(RegionId, (HINT, 0, 302, 240, 14),);

/// Rows, in order — size, edge mode, then back.
pub const ITEM_COUNT: usize = 3;
pub const ITEM_SIZE: usize = 0;
pub const ITEM_EDGES: usize = 1;
pub const ITEM_BACK: usize = 2;

fn item_rect(i: usize) -> Rectangle {
    Rectangle::new(Point::new(20, 92 + i as i32 * 40), Size::new(200, 30))
}

/// Snake options page — click-to-edit `SIZE` (Small/Medium/Large), then back.
/// Mirrors the tetris options interaction; state owned by the renderer.
pub fn render<D>(ui: &mut Ui<'_, D, Rgb565>, opts: &SnakeOptions, selected: usize, editing: bool)
where
    D: DrawTarget<Color = Rgb565>,
{
    const LOGO: &[u8] = b"OPTIONS";
    const LOGO_BLOCK: i32 = 7;
    let lx = (DISPLAY_WIDTH - snake_word_width(LOGO, LOGO_BLOCK)) / 2;
    draw_snake_word(ui, LOGO, Point::new(lx, 14), LOGO_BLOCK);
    draw_snake(ui, Point::new(0, 296 - DECOR_H));

    let edit_val = |mut out: String<12>, label: &str, editing_this: bool| -> String<12> {
        if editing_this {
            let _ = core::fmt::Write::write_fmt(&mut out, format_args!("< {label} >"));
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
        ui,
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
        ui,
        item_rect(ITEM_EDGES),
        "EDGES",
        &edge_val,
        Color::Orange,
        selected == ITEM_EDGES,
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
        &HINT.rectangle().into_styled(
            embedded_graphics::primitives::PrimitiveStyleBuilder::new()
                .fill_color(TOKYO_BG)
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
