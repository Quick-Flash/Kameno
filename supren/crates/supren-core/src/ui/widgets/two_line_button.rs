/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use matrix_gui::prelude::*;

/// Height (in px) of the top line's layout cell. The bottom line gets
/// whatever remains of the button's height.
const TOP_LINE_HEIGHT: u32 = 26;

/// A button with two lines of centered text, e.g. a title and a subtitle.
///
/// Mirrors `matrix_gui::widgets::interact::Button`'s draw/redraw and
/// focus/interaction color handling exactly, but lays out two text lines
/// instead of one — so both lines redraw together and pick up the same
/// focused/pressed color inversion as a normal button.
pub struct TwoLineButton<'a, ID> {
    region: &'a Region<ID>,
    line1: &'a str,
    line2: &'a str,
}

impl<'a, ID: WidgetId> TwoLineButton<'a, ID> {
    pub const fn new(region: &'a Region<ID>, line1: &'a str, line2: &'a str) -> Self {
        TwoLineButton {
            region,
            line1,
            line2,
        }
    }
}

impl<DRAW: DrawTarget<Color = COL>, ID: WidgetId, COL: PixelColor> Widget<DRAW, COL>
    for TwoLineButton<'_, ID>
{
    fn draw(&mut self, ui: &mut Ui<DRAW, COL>) -> GuiResult<Response> {
        let mut interaction = ui.check_interact(self.region);
        let widget_id = self.region.id();
        let focused = ui.check_focused(widget_id);

        let prevstate = ui.get_widget_state(widget_id)?.status();
        let next_state = match interaction {
            Interaction::None => match focused {
                Focused::No => RenderStatus::Rendered,
                Focused::Yes => {
                    interaction = focused.into();
                    RenderStatus::Focused
                }
                Focused::Trigger => {
                    interaction = focused.into();
                    RenderStatus::Triggered
                }
                _ => RenderStatus::Rendered,
            },
            Interaction::Pressed(_) | Interaction::Drag(_) => RenderStatus::Pressed,
            Interaction::Release(pos) | Interaction::Clicked(pos) => {
                interaction = Interaction::Clicked(pos);
                RenderStatus::Released
            }
            _ => RenderStatus::Rendered,
        };

        if next_state == prevstate {
            return Ok(interaction.into());
        }
        ui.get_widget_state(widget_id)?.set_status(next_state);

        let area = self.region.rectangle();
        let font = ui.style().default_font;
        let mut text1 = matrix_utils::make_text(self.line1, font, ui.style().text_color);
        let mut text2 = matrix_utils::make_text(self.line2, font, ui.style().text_color);

        let border_width = ui.style().border_width as u32;
        let corner_radius = ui.style().corner_radius as u32;
        let rounded_rect = matrix_utils::make_rounded_rect(&area, corner_radius);

        ui.clear_area(&area)?;

        let rect_style = match interaction {
            Interaction::None => PrimitiveStyleBuilder::new()
                .stroke_color(ui.style().border_color)
                .stroke_width(border_width)
                .fill_color(ui.style().background_color)
                .build(),
            _ => {
                let inverted = ui.style().background_color;
                text1.character_style.text_color = inverted;
                text2.character_style.text_color = inverted;
                PrimitiveStyleBuilder::new()
                    .stroke_color(ui.style().background_color)
                    .stroke_width(border_width)
                    .fill_color(ui.style().border_color)
                    .build()
            }
        };

        ui.draw(&rounded_rect.into_styled(rect_style)).ok();

        let top_rect = Rectangle::new(area.top_left, Size::new(area.size.width, TOP_LINE_HEIGHT));
        let bottom_rect = Rectangle::new(
            Point::new(area.top_left.x, area.top_left.y + TOP_LINE_HEIGHT as i32),
            Size::new(
                area.size.width,
                area.size.height.saturating_sub(TOP_LINE_HEIGHT),
            ),
        );

        matrix_utils::text_align_translate(&mut text1, &top_rect, HorizontalAlign::Center);
        ui.draw(&text1).ok();

        if !self.line2.is_empty() {
            matrix_utils::text_align_translate(&mut text2, &bottom_rect, HorizontalAlign::Center);
            ui.draw(&text2).ok();
        }

        Ok(interaction.into())
    }
}
