/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::fmt::Write;

use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyle, Rectangle};
use embedded_graphics::text::{Alignment, Text};
use embedded_graphics::{draw_target::DrawTarget, pixelcolor::Rgb565};
use heapless::String;
use lcd_async::raw_framebuf::RawFrameBuf;
use matrix_gui::prelude::*;
use multi_mono_font::MultiMonoTextStyle;

use crate::ui::calibration::{CalibrationStep, CalibrationWizard};
use crate::ui::display::{
    ACCENT_TITLE, BODY_FONT, DISPLAY_WIDTH, RawPixelBytes, TITLE_FONT, TOKYO_BG, TOKYO_FG,
    panel_bg_style,
};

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

/// Strip-mode entry point (rendering overhaul Phase 9): renders the
/// calibration page into a small window-sized buffer. Same RawFrameBuf
/// wrapping approach as `startup::render_strip` — see its doc comment.
pub fn render_strip<D>(
    display: &mut D,
    wizard: Option<&CalibrationWizard>,
    canvas_color: Rgb565,
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
{
    let width = display.width_px();
    let mut fbuf = RawFrameBuf::<Rgb565, _>::new(
        display.as_mut_rgb565_bytes(),
        width,
        window_height as usize,
    );
    render_strip_inner(&mut fbuf, wizard, canvas_color, window_y0, window_height);
}

/// Inner helper — draws into a `DrawTarget` whose Y=0 represents screen
/// row `window_y0`. Region geometry from the `matrix_gui` region macros
/// above is replicated as plain constants here so no `Ui`/widget is needed.
fn render_strip_inner<D>(
    display: &mut D,
    wizard: Option<&CalibrationWizard>,
    canvas_color: Rgb565,
    window_y0: i32,
    window_height: i32,
) where
    D: DrawTarget<Color = Rgb565>,
{
    // Region geometry from `free_form_region!` above:
    // TITLE = (0, 4, 240, 24)  — x=0, y=4, w=240, h=24
    // BODY  = (4, 40, 232, 270) — x=4, y=40, w=232, h=270
    const TITLE_Y: i32 = 4;
    const TITLE_H: i32 = 24;
    const BODY_X: i32 = 4;
    const BODY_Y: i32 = 40;
    const BODY_W: i32 = 232;
    const BODY_H: i32 = 270;

    // Fill the entire strip with canvas color.
    Rectangle::new(
        Point::new(0, 0),
        Size::new(DISPLAY_WIDTH as u32, window_height as u32),
    )
    .into_styled(PrimitiveStyle::with_fill(canvas_color))
    .draw(display)
    .ok();

    // Title: "CALIBRATE" centered at the midpoint of the TITLE region.
    let title_center_y = TITLE_Y + TITLE_H / 2 + 10; // baseline approx for FONT_10X20
    let title_style = MultiMonoTextStyle::new(TITLE_FONT, ACCENT_TITLE);
    Text::with_alignment(
        "CALIBRATE",
        Point::new(DISPLAY_WIDTH / 2, title_center_y - window_y0),
        title_style,
        Alignment::Center,
    )
    .draw(display)
    .ok();

    let Some(w) = wizard else {
        return;
    };

    // Body panel background.
    Rectangle::new(
        Point::new(BODY_X, BODY_Y - window_y0),
        Size::new(BODY_W as u32, BODY_H as u32),
    )
    .into_styled(PrimitiveStyle::with_fill(TOKYO_BG))
    .draw(display)
    .ok();

    // Body text.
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

    // Draw body text line by line (centered). BODY_FONT is FONT_6X10, 10px high.
    const LINE_HEIGHT: i32 = 10;
    let body_text_y = BODY_Y + 4; // 4px top padding
    let body_style = MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG);
    for (i, line) in body.split('\n').enumerate() {
        if line.is_empty() {
            continue;
        }
        let y = body_text_y + (i as i32) * LINE_HEIGHT + LINE_HEIGHT;
        Text::with_alignment(
            line,
            Point::new(DISPLAY_WIDTH / 2, y - window_y0),
            body_style,
            Alignment::Center,
        )
        .draw(display)
        .ok();
    }
}
