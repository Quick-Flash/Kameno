/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::fmt::Write;

use embedded_graphics::prelude::*;
use embedded_graphics::{draw_target::DrawTarget, pixelcolor::Rgb565};
use heapless::String;
use matrix_gui::prelude::*;

use crate::ui::calibration::{CalibrationStep, CalibrationWizard};
use crate::ui::display::{ACCENT_TITLE, BODY_FONT, TITLE_FONT, panel_bg_style};

matrix_gui::free_form_region!(RegionId, (TITLE, 0, 4, 240, 24), (BODY, 4, 40, 232, 270),);

pub fn render<D>(ui: &mut Ui<'_, D, Rgb565>, wizard: Option<&CalibrationWizard>)
where
    D: DrawTarget<Color = Rgb565>,
{
    // Title is static — draw once per buffer.
    ui.lazy_draw(TITLE.id(), |ui| {
        ui.add(
            Label::new(TITLE, "CALIBRATE")
                .with_font(TITLE_FONT)
                .with_align(HorizontalAlign::Center)
                .with_color(ACCENT_TITLE),
        )
    });

    let Some(w) = wizard else {
        return;
    };

    let mut body: String<256> = String::new();

    if w.settling {
        let _ = writeln!(body, "DON'T PRESS");
        let _ = writeln!(body, "ANYTHING");
        let _ = writeln!(body);
        let _ = writeln!(body, "Learning");
        let _ = writeln!(body, "resting state");
    } else {
        let _ = writeln!(
            body,
            "Step {} / {}",
            w.step.index() + 1,
            CalibrationStep::TOTAL
        );
        let _ = writeln!(body);

        let (action, name) = w.step.prompt();
        let _ = writeln!(body, "{action}");
        let _ = writeln!(body, "{name}");
    }

    ui.draw(&BODY.rectangle().into_styled(panel_bg_style()))
        .ok();
    ui.add(
        PlainText::new(BODY, &body)
            .with_font(BODY_FONT)
            .with_align(HorizontalAlign::Center)
            .with_padding(4, 0),
    );
}
