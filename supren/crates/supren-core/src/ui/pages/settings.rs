/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embedded_graphics::{draw_target::DrawTarget, pixelcolor::Rgb565};
use matrix_gui::prelude::*;

use crate::ui::display::{ACCENT_TITLE, TITLE_FONT};

matrix_gui::free_form_region!(RegionId, (BODY, 0, 0, 240, 320),);

pub fn render<D>(ui: &mut Ui<'_, D, Rgb565>)
where
    D: DrawTarget<Color = Rgb565>,
{
    ui.lazy_draw(BODY.id(), |ui| {
        ui.add(
            Label::new(BODY, "Settings")
                .with_font(TITLE_FONT)
                .with_align(HorizontalAlign::Center)
                .with_color(ACCENT_TITLE),
        )
    });
}
