/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::fmt::Write as _;

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use heapless::String;
use matrix_gui::prelude::*;
use supren_games::{Color, MinesweeperOptions, MinesweeperPreset};

use crate::ui::display::ACCENT_TITLE;
use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TOKYO_BG, TOKYO_COMMENT};
use crate::ui::pages::game_theme::{draw_menu_button, draw_option_row, draw_title_text};

matrix_gui::free_form_region!(RegionId, (HINT, 0, 302, 240, 14),);

/// Rows, in order.
pub const ITEM_COUNT: usize = 5;
pub const ITEM_PRESET: usize = 0;
pub const ITEM_COLS: usize = 1;
pub const ITEM_ROWS: usize = 2;
pub const ITEM_MINES: usize = 3;
pub const ITEM_BACK: usize = 4;

fn item_rect(i: usize) -> Rectangle {
    Rectangle::new(Point::new(20, 48 + i as i32 * 44), Size::new(200, 30))
}

/// Minesweeper options page — preset selector and custom board settings.
pub fn render<D>(
    ui: &mut Ui<'_, D, Rgb565>,
    opts: &MinesweeperOptions,
    selected: usize,
    editing: bool,
) where
    D: DrawTarget<Color = Rgb565>,
{
    draw_title_text(ui, "OPTIONS", 28, ACCENT_TITLE);

    let is_custom = opts.preset == MinesweeperPreset::Custom;

    let wrap = |label: &str, this: usize, editable: bool| -> String<24> {
        let mut s: String<24> = String::new();
        if editing && selected == this && editable {
            let _ = write!(s, "< {label} >");
        } else {
            let _ = s.push_str(label);
        }
        s
    };

    // PRESET row — always editable.
    draw_option_row(
        ui,
        item_rect(ITEM_PRESET),
        "PRESET",
        &wrap(opts.preset.label(), ITEM_PRESET, true),
        Color::Cyan,
        selected == ITEM_PRESET,
    );

    // COLS/ROWS/MINES — only editable in Custom mode; shown dim otherwise.
    let custom_color = if is_custom { Color::Green } else { Color::Blue };

    let mut cols_label: String<8> = String::new();
    let _ = write!(
        cols_label,
        "{}",
        if is_custom {
            opts.custom_cols
        } else {
            opts.cols()
        }
    );
    draw_option_row(
        ui,
        item_rect(ITEM_COLS),
        "WIDTH",
        &wrap(&cols_label, ITEM_COLS, is_custom),
        custom_color,
        selected == ITEM_COLS,
    );

    let mut rows_label: String<8> = String::new();
    let _ = write!(
        rows_label,
        "{}",
        if is_custom {
            opts.custom_rows
        } else {
            opts.rows()
        }
    );
    draw_option_row(
        ui,
        item_rect(ITEM_ROWS),
        "HEIGHT",
        &wrap(&rows_label, ITEM_ROWS, is_custom),
        custom_color,
        selected == ITEM_ROWS,
    );

    // Show density percentage with the resulting mine count.
    let mut mines_label: String<16> = String::new();
    let _ = write!(mines_label, "{}% ({})", opts.mine_pct(), opts.mines());
    draw_option_row(
        ui,
        item_rect(ITEM_MINES),
        "DENSITY",
        &wrap(&mines_label, ITEM_MINES, is_custom),
        custom_color,
        selected == ITEM_MINES,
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
