/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use heapless::String;
use supren_no_panic::no_panic;

use crate::io::Active;
use crate::ui::calibration::CalibrationWizard;
use crate::ui::display::RawPixelBytes;
use crate::ui::pages::common::{self, GlyphCache};
use crate::ui::pages::widgets::{self, Font, Window};
use crate::ui::text::PutText as _;
use crate::ui::theme::theme;

/// One strip of the calibration wizard: progress, the current prompt, and
/// what the wizard last detected.
#[no_panic]
pub fn render_strip<D>(
    display: &mut D,
    glyph_cache: &GlyphCache,
    wizard: Option<&CalibrationWizard>,
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
{
    let win = Window {
        y0: window_y0,
        height: window_height,
    };
    let t = theme();
    common::blit_background_rows_windowed(display, window_y0, window_height);
    widgets::header(display, glyph_cache, win, "Calibrate");
    let Some(w) = wizard else {
        return;
    };

    if w.settling {
        widgets::card(display, win, 9, 36, 222, 92);
        widgets::text(
            display,
            glyph_cache,
            win,
            Font::Small,
            (17, 42),
            "GETTING READY",
            t.muted,
        );
        widgets::text(
            display,
            glyph_cache,
            win,
            Font::Bold,
            (17, 58),
            "Set default switches",
            t.accent,
        );
        widgets::text(
            display,
            glyph_cache,
            win,
            Font::Body,
            (17, 78),
            "Release all inputs",
            t.text,
        );
        widgets::text(
            display,
            glyph_cache,
            win,
            Font::Small,
            (17, 104),
            "Learning resting state...",
            t.muted,
        );
        return;
    }

    // Progress.
    let (step, total) = w.progress();
    widgets::card(display, win, 9, 36, 222, 34);
    let mut progress: String<16> = String::new();
    progress
        .put("Step ")
        .put_u32(u32::from(step))
        .put(" of ")
        .put_u32(u32::from(total));
    widgets::text(
        display,
        glyph_cache,
        win,
        Font::Small,
        (17, 41),
        &progress,
        t.muted,
    );
    let pct = u32::from(step) * 100 / u32::from(total).max(1);
    widgets::meter(display, win, (17, 58), 206, 5, pct, t.accent);

    // Prompt: what to do, and to which input.
    let (action, name) = w.step.prompt();
    widgets::card(display, win, 9, 76, 222, 60);
    widgets::text(
        display,
        glyph_cache,
        win,
        Font::Small,
        (17, 82),
        action,
        t.muted,
    );
    widgets::text(
        display,
        glyph_cache,
        win,
        Font::Big,
        (17, 100),
        name,
        t.accent,
    );

    // What the wizard has seen so far.
    let mut rows: heapless::Vec<(&str, String<16>), 2> = heapless::Vec::new();
    if let Some(count) = w.selected_switch_count() {
        let mut v: String<16> = String::new();
        v.put_u32(u32::from(count));
        let _ = rows.push(("Count", v));
    }
    if let Some(input) = w.last_detected() {
        let mut v: String<16> = String::new();
        v.put("Pin ")
            .put_u32(u32::from(input.pin))
            .put(match input.active {
                Active::Low => " low",
                Active::High => " high",
            });
        let _ = rows.push(("Last pin", v));
    }
    if !rows.is_empty() {
        widgets::card(display, win, 9, 142, 222, rows.len() as i32 * 20 + 6);
        for (i, (label, value)) in rows.iter().enumerate() {
            let y = 147 + i as i32 * 20;
            widgets::text(
                display,
                glyph_cache,
                win,
                Font::Body,
                (17, y),
                label,
                t.muted,
            );
            widgets::text_right(
                display,
                glyph_cache,
                win,
                Font::Body,
                (223, y),
                value,
                t.text,
            );
        }
    }
    if w.can_restart() {
        widgets::footer(display, glyph_cache, win, "Hold Start+Back:", "restart");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SUPREN_UI_DUMP=/some/dir cargo test -p supren-core dump_calibration -- --ignored`
    #[test]
    #[ignore = "writes images; run by hand"]
    fn dump_calibration() {
        let mut cache = GlyphCache::new();
        common::warm_glyph_cache(&mut cache);
        let mut wizard = CalibrationWizard::new(0);
        widgets::dump_page("calibration-settling", |strip, y0| {
            render_strip(strip, &cache, Some(&wizard), y0, 32);
        });
        wizard.settling = false;
        widgets::dump_page("calibration", |strip, y0| {
            render_strip(strip, &cache, Some(&wizard), y0, 32);
        });
    }
}
