/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! 2048-only look: warm per-value tile colors (cool blues for the small tiles
//! warming to gold at 2048) and a matching text color, plus the rounded
//! numbered tile drawer. Distinct from tetris's beveled blocks and snake's
//! rounded cells.

use core::fmt::Write;

use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyle, Rectangle, RoundedRectangle};
use embedded_graphics::text::{Alignment, Text};
use embedded_graphics::{draw_target::DrawTarget, pixelcolor::Rgb565};
use heapless::String;
use matrix_gui::prelude::*;
use multi_mono_font::MultiMonoTextStyle;

use crate::ui::display::{BODY_FONT, TITLE_FONT, TOKYO_BG, TOKYO_FG};

/// Empty-cell color — a slot in the board.
pub(crate) const CELL_EMPTY: Rgb565 = rgb565!(0x1B2233);
/// Board background between/behind cells.
pub(crate) const BOARD_BG: Rgb565 = rgb565!(0x121826);

/// Fill color for a tile of the given value. Small values are cool, warming
/// through orange to gold at 2048+, so progress reads at a glance.
pub(crate) fn tile_color(value: u16) -> Rgb565 {
    match value {
        2 => rgb565!(0x3A4A6B),
        4 => rgb565!(0x3E6091),
        8 => rgb565!(0x2E86C1),
        16 => rgb565!(0x1FA8A0),
        32 => rgb565!(0x36B37E),
        64 => rgb565!(0x7DBE3C),
        128 => rgb565!(0xC9C13C),
        256 => rgb565!(0xE8A32C),
        512 => rgb565!(0xEE8422),
        1024 => rgb565!(0xEA5F2A),
        _ => rgb565!(0xF2C21B), // 2048 and beyond: gold
    }
}

/// Text color that reads on `tile_color(value)`.
pub(crate) fn text_color(value: u16) -> Rgb565 {
    if value <= 4 { TOKYO_FG } else { TOKYO_BG }
}

/// Height reserved for the bottom decoration on 2048's menus.
pub(crate) const DECOR_H: i32 = 24;

/// Draws a rounded tile with a centered `label` in the given colors.
fn draw_label_tile<D>(
    ui: &mut Ui<'_, D, Rgb565>,
    top_left: Point,
    size: u32,
    label: &str,
    fill: Rgb565,
    text: Rgb565,
    small: bool,
) where
    D: DrawTarget<Color = Rgb565>,
{
    let radius = (size / 6).max(2);
    ui.draw(
        &RoundedRectangle::with_equal_corners(
            Rectangle::new(top_left, Size::new(size, size)),
            Size::new(radius, radius),
        )
        .into_styled(PrimitiveStyle::with_fill(fill)),
    )
    .ok();
    if label.is_empty() {
        return;
    }
    let font = if small { BODY_FONT } else { TITLE_FONT };
    let baseline = top_left.y + (size as i32 + if small { 8 } else { 14 }) / 2;
    ui.draw(&Text::with_alignment(
        label,
        Point::new(top_left.x + size as i32 / 2, baseline),
        MultiMonoTextStyle::new(font, text),
        Alignment::Center,
    ))
    .ok();
}

/// The "2048" logo: the four digits each on their own colored tile.
pub(crate) fn draw_2048_title<D>(ui: &mut Ui<'_, D, Rgb565>, center_x: i32, top_y: i32, tile: i32)
where
    D: DrawTarget<Color = Rgb565>,
{
    const DIGITS: [(&str, u16); 4] = [("2", 2), ("0", 8), ("4", 64), ("8", 512)];
    let gap = (tile / 6).max(2);
    let total = 4 * tile + 3 * gap;
    let mut x = center_x - total / 2;
    for (label, cval) in DIGITS {
        draw_label_tile(
            ui,
            Point::new(x, top_y),
            tile as u32,
            label,
            tile_color(cval),
            text_color(cval),
            false,
        );
        x += tile + gap;
    }
}

/// A small row of ascending tiles for the bottom of 2048's menus.
pub(crate) fn draw_2048_decor<D>(ui: &mut Ui<'_, D, Rgb565>, top_left: Point)
where
    D: DrawTarget<Color = Rgb565>,
{
    const VALUES: [u16; 8] = [2, 4, 8, 16, 32, 64, 128, 256];
    let tile = DECOR_H;
    let gap = 2;
    let total = VALUES.len() as i32 * (tile + gap) - gap;
    let mut x = top_left.x + (240 - total) / 2;
    for v in VALUES {
        draw_label_tile(
            ui,
            Point::new(x, top_left.y),
            tile as u32,
            "",
            tile_color(v),
            text_color(v),
            true,
        );
        x += tile + gap;
    }
}

/// Draws one 2048 board tile: a rounded square in the value's color with the
/// number centered on it (4-digit values use the small font to fit).
pub(crate) fn draw_tile<D>(ui: &mut Ui<'_, D, Rgb565>, top_left: Point, size: u32, value: u16)
where
    D: DrawTarget<Color = Rgb565>,
{
    if value == 0 {
        draw_label_tile(ui, top_left, size, "", CELL_EMPTY, TOKYO_FG, false);
        return;
    }
    let mut txt: String<8> = String::new();
    let _ = write!(txt, "{value}");
    draw_label_tile(
        ui,
        top_left,
        size,
        &txt,
        tile_color(value),
        text_color(value),
        value >= 1024,
    );
}
