/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use supren_no_panic::no_panic;
use supren_render::text::PutText as _;
use supren_render::text::draw_text;

pub use crate::minesweeper::options::{
    ITEM_BACK, ITEM_COLS, ITEM_COUNT, ITEM_MINES, ITEM_PRESET, ITEM_ROWS,
};
use crate::{Color, MinesweeperOptions, MinesweeperPreset};
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use embedded_graphics::text::Alignment;
use heapless::String;
use multi_mono_font::MultiMonoTextStyle;

use crate::ui::display::ACCENT_TITLE;
use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TOKYO_BG, TOKYO_COMMENT};
use crate::ui::game_theme::{draw_menu_button, draw_option_row, draw_title_text, fill};

const HINT: Rectangle = Rectangle::new(Point::new(0, 302), Size::new(240, 14));

#[no_panic]
fn item_rect(i: usize) -> Rectangle {
    Rectangle::new(Point::new(20, 48 + i as i32 * 44), Size::new(200, 30))
}

/// Minesweeper options page — preset selector and custom board settings.
#[no_panic]
pub fn render<D>(target: &mut D, opts: &MinesweeperOptions, selected: usize, editing: bool)
where
    D: DrawTarget<Color = Rgb565>,
{
    draw_title_text(target, "OPTIONS", 28, ACCENT_TITLE);

    let is_custom = opts.preset == MinesweeperPreset::Custom;

    let wrap = |label: &str, this: usize, editable: bool| -> String<24> {
        let mut s: String<24> = String::new();
        if editing && selected == this && editable {
            s.put("< ").put(label).put(" >");
        } else {
            let _ = s.push_str(label);
        }
        s
    };

    // PRESET row — always editable.
    draw_option_row(
        target,
        item_rect(ITEM_PRESET),
        "PRESET",
        &wrap(opts.preset.label(), ITEM_PRESET, true),
        Color::Cyan,
        selected == ITEM_PRESET,
    );

    // COLS/ROWS/MINES — only editable in Custom mode; shown dim otherwise.
    let custom_color = if is_custom { Color::Green } else { Color::Blue };

    let mut cols_label: String<8> = String::new();
    cols_label.put_u32(u32::from(if is_custom {
        opts.custom_cols
    } else {
        opts.cols()
    }));
    draw_option_row(
        target,
        item_rect(ITEM_COLS),
        "WIDTH",
        &wrap(&cols_label, ITEM_COLS, is_custom),
        custom_color,
        selected == ITEM_COLS,
    );

    let mut rows_label: String<8> = String::new();
    rows_label.put_u32(u32::from(if is_custom {
        opts.custom_rows
    } else {
        opts.rows()
    }));
    draw_option_row(
        target,
        item_rect(ITEM_ROWS),
        "HEIGHT",
        &wrap(&rows_label, ITEM_ROWS, is_custom),
        custom_color,
        selected == ITEM_ROWS,
    );

    // Show density percentage with the resulting mine count.
    let mut mines_label: String<16> = String::new();
    mines_label
        .put_u32(u32::from(opts.mine_pct()))
        .put("% (")
        .put_u32(u32::from(opts.mines()))
        .put(")");
    draw_option_row(
        target,
        item_rect(ITEM_MINES),
        "DENSITY",
        &wrap(&mines_label, ITEM_MINES, is_custom),
        custom_color,
        selected == ITEM_MINES,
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
