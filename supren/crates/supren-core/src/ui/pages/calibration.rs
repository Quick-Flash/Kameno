/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::Point;
use heapless::String;
use supren_no_panic::no_panic;

use crate::io::Active;
use crate::ui::calibration::CalibrationWizard;
use crate::ui::display::{ACCENT_TITLE, DISPLAY_WIDTH, RawPixelBytes, TOKYO_BG, TOKYO_FG};
use crate::ui::pages::common::{
    self, FONT_LARGE_CHAR_W, FONT_LARGE_ID, FONT_SMALL_CHAR_W, FONT_SMALL_ID, GlyphCache,
};
use crate::ui::raster::fill_rect;
use crate::ui::text::PutText as _;
use embedded_graphics::text::Alignment;

/// Strip-mode entry point (rendering overhaul Phase 9): renders the
/// calibration page into a small window-sized buffer whose row 0 is screen
/// row `window_y0`. Region geometry from the `matrix_gui` region macros is
/// replicated as plain constants so no `Ui`/widget is needed.
#[no_panic]
pub fn render_strip<D>(
    display: &mut D,
    glyph_cache: &GlyphCache,
    wizard: Option<&CalibrationWizard>,
    canvas_color: Rgb565,
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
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
    fill_rect(display, canvas_color, 0, DISPLAY_WIDTH, 0, window_height);

    // Title: "CALIBRATE" centered at the midpoint of the TITLE region.
    let title_center_y = TITLE_Y + TITLE_H / 2 + 10; // baseline approx for FONT_10X20
    let title = "CALIBRATE";
    supren_render::draw_str_cached_direct(
        display,
        window_y0,
        window_height,
        glyph_cache,
        FONT_LARGE_ID,
        title,
        common::resolve_monospace_left_start(
            Point::new(DISPLAY_WIDTH / 2, title_center_y),
            title,
            FONT_LARGE_CHAR_W,
            Alignment::Center,
        ),
        FONT_LARGE_CHAR_W,
        ACCENT_TITLE,
    );

    let Some(w) = wizard else {
        return;
    };

    // Body panel background.
    let panel_y = BODY_Y - window_y0;
    fill_rect(
        display,
        TOKYO_BG,
        BODY_X,
        BODY_X + BODY_W,
        panel_y,
        panel_y + BODY_H,
    );

    // Body text.
    let mut body: String<256> = String::new();

    if w.settling {
        body.put(
            "SET DEFAULT SWITCHES
RELEASE INPUTS

Learning
resting state
",
        );
    } else {
        let (step, total) = w.progress();
        body.put("Step ")
            .put_u32(u32::from(step))
            .put(" / ")
            .put_u32(u32::from(total))
            .put(
                "

",
            );

        let (action, name) = w.step.prompt();
        body.put(action)
            .put(
                "
",
            )
            .put(name)
            .put(
                "
",
            );
        if let Some(count) = w.selected_switch_count() {
            body.put(
                "
COUNT ",
            )
            .put_u32(u32::from(count))
            .put(
                "
",
            );
        }
        if let Some(input) = w.last_detected() {
            let polarity = match input.active {
                Active::Low => "LOW",
                Active::High => "HIGH",
            };
            body.put(
                "
LAST PIN ",
            )
            .put_u32(u32::from(input.pin))
            .put(" ")
            .put(polarity)
            .put(
                "
",
            );
        }
        if w.can_restart() {
            body.put(
                "
HOLD START + BACK
TO RESTART
",
            );
        }
    }

    // Draw body text line by line (centered). BODY_FONT is FONT_6X10, 10px high.
    const LINE_HEIGHT: i32 = 10;
    let body_text_y = BODY_Y + 4; // 4px top padding
    for (i, line) in body.split('\n').enumerate() {
        if line.is_empty() {
            continue;
        }
        let y = body_text_y + (i as i32) * LINE_HEIGHT + LINE_HEIGHT;
        supren_render::draw_str_cached_direct(
            display,
            window_y0,
            window_height,
            glyph_cache,
            FONT_SMALL_ID,
            line,
            common::resolve_monospace_left_start(
                Point::new(DISPLAY_WIDTH / 2, y),
                line,
                FONT_SMALL_CHAR_W,
                Alignment::Center,
            ),
            FONT_SMALL_CHAR_W,
            TOKYO_FG,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::prelude::*;
    use embedded_graphics::primitives::{PrimitiveStyle, Rectangle};
    use embedded_graphics::text::Text;
    use lcd_async::raw_framebuf::RawFrameBuf;
    use multi_mono_font::MultiMonoTextStyle;
    use multi_mono_font::ascii::FONT_10X20;

    const STRIP: usize = 32;

    #[test]
    fn idle_page_matches_embedded_graphics_text_and_fills() {
        let mut cache = GlyphCache::new();
        common::warm_glyph_cache(&mut cache);
        let canvas = Rgb565::new(1, 2, 3);
        for window_y0 in (0..320).step_by(STRIP) {
            let mut expected = [0u8; DISPLAY_WIDTH as usize * STRIP * 2];
            {
                let mut target =
                    RawFrameBuf::<Rgb565, _>::new(&mut expected[..], DISPLAY_WIDTH as usize, STRIP);
                Rectangle::new(Point::zero(), Size::new(DISPLAY_WIDTH as u32, STRIP as u32))
                    .into_styled(PrimitiveStyle::with_fill(canvas))
                    .draw(&mut target)
                    .unwrap();
                Text::with_alignment(
                    "CALIBRATE",
                    Point::new(DISPLAY_WIDTH / 2, 26 - window_y0),
                    MultiMonoTextStyle::new(&[&FONT_10X20], ACCENT_TITLE),
                    Alignment::Center,
                )
                .draw(&mut target)
                .unwrap();
            }
            let mut actual = [0u8; DISPLAY_WIDTH as usize * STRIP * 2];
            render_strip(
                &mut RawFrameBuf::<Rgb565, _>::new(&mut actual[..], DISPLAY_WIDTH as usize, STRIP),
                &cache,
                None,
                canvas,
                window_y0,
                STRIP as i32,
            );
            assert!(expected == actual, "window {window_y0}");
        }
    }
}
