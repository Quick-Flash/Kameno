/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::fmt::Write as _;

use embedded_graphics::geometry::{Point, Size};
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::primitives::{PrimitiveStyleBuilder, Rectangle};
use embedded_graphics::text::{Alignment, Text};
use embedded_graphics::{draw_target::DrawTarget, prelude::*};
use heapless::String;
use matrix_gui::prelude::*;
use multi_mono_font::MultiMonoTextStyle;

use crate::settings::NUM_PROFILES;
use crate::ui::display::{
    ACCENT_TITLE, BODY_FONT, TITLE_FONT, TOKYO_BG, TOKYO_COMMENT, TOKYO_FG, panel_bg_style,
};

matrix_gui::free_form_region!(
    RegionId,
    (TITLE, 0, 4, 240, 24),
    (LIST, 0, 32, 240, 264),
    (HINT, 0, 302, 240, 14),
);

const ROW_H: i32 = 12;
const MAX_VISIBLE: usize = 22;
const LIST_TOP: i32 = 32;

/// Vertical span `(y0, y1)` covering the visible rows `view_a..=view_b` (given
/// in either order) within the `LIST` region. Lets the renderer transmit only
/// the rows that changed on a selection move rather than the whole screen.
pub fn row_band(view_a: usize, view_b: usize) -> (i32, i32) {
    let lo = view_a.min(view_b) as i32;
    let hi = view_a.max(view_b) as i32;
    (LIST_TOP + lo * ROW_H, LIST_TOP + (hi + 1) * ROW_H)
}

/// Renders a `[u8; 16]` profile name into `out`, trimming the trailing run
/// of `\0` padding and rendering any embedded `\0` ("blank" char, see
/// `adjust_text_char`) as a space rather than the font's missing-glyph `?`.
fn push_name(out: &mut String<24>, bytes: &[u8; 16]) {
    let Ok(s) = core::str::from_utf8(bytes) else {
        return;
    };
    for c in s.trim_end_matches('\0').chars() {
        let _ = out.push(if c == '\0' { ' ' } else { c });
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render<D>(
    ui: &mut Ui<'_, D, Rgb565>,
    selected: u8,
    scroll: u8,
    active: u8,
    active_name: &str,
    names: &[[u8; 16]; NUM_PROFILES],
    // `None` redraws every visible row; `Some((y0, y1))` redraws only the rows
    // overlapping that pixel band — the old + new selected row on a move.
    redraw_band: Option<(i32, i32)>,
) where
    D: DrawTarget<Color = Rgb565>,
{
    ui.lazy_draw(TITLE.id(), |ui| {
        ui.add(
            Label::new(TITLE, "SELECT PROFILE")
                .with_font(TITLE_FONT)
                .with_align(HorizontalAlign::Center)
                .with_color(ACCENT_TITLE),
        )
    });

    let sel_color = TOKYO_COMMENT;
    let act_color = ACCENT_TITLE;
    let normal_style = MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG);
    let inv_style = MultiMonoTextStyle::new(BODY_FONT, TOKYO_BG);

    ui.lazy_draw(LIST.id(), |ui| {
        if redraw_band.is_none() {
            ui.draw(&LIST.rectangle().into_styled(panel_bg_style()))
                .ok();
        }

        for view_row in 0..MAX_VISIBLE {
            let idx = scroll as usize + view_row;
            if idx >= NUM_PROFILES {
                break;
            }
            let row_top = LIST_TOP + view_row as i32 * ROW_H;
            if let Some((y0, y1)) = redraw_band {
                if row_top >= y1 || row_top + ROW_H <= y0 {
                    continue;
                }
                // Clear this row's background before repainting (the whole-LIST
                // fill above is skipped on a partial redraw).
                ui.draw(
                    &Rectangle::new(Point::new(0, row_top), Size::new(240, ROW_H as u32))
                        .into_styled(panel_bg_style()),
                )
                .ok();
            }
            let text_y = row_top + ROW_H - 2;

            let is_selected = idx as u8 == selected;
            let is_active = idx as u8 == active;

            if is_active && is_selected {
                ui.draw(
                    &Rectangle::new(Point::new(0, row_top), Size::new(240, ROW_H as u32))
                        .into_styled(PrimitiveStyleBuilder::new().fill_color(act_color).build()),
                )
                .ok();
            } else if is_selected {
                ui.draw(
                    &Rectangle::new(Point::new(0, row_top), Size::new(240, ROW_H as u32))
                        .into_styled(PrimitiveStyleBuilder::new().fill_color(sel_color).build()),
                )
                .ok();
            }

            let style = if is_selected { inv_style } else { normal_style };
            let marker = if is_active { "*" } else { " " };

            let mut line: String<24> = String::new();
            let _ = write!(line, "{}{:>2} ", marker, idx);
            if is_active {
                let _ = line.push_str(active_name);
            } else {
                push_name(&mut line, &names[idx]);
            }
            ui.draw(&Text::with_alignment(
                &line,
                Point::new(8, text_y),
                style,
                Alignment::Left,
            ))
            .ok();
        }
        Response::from_change(false)
    });

    ui.lazy_draw(HINT.id(), |ui| {
        ui.add(
            Label::new(HINT, "< back   ctr: select")
                .with_font(BODY_FONT)
                .with_color(TOKYO_COMMENT)
                .with_align(HorizontalAlign::Center),
        )
    });
}
