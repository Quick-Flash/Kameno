/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! UI version of `about` — see `common`'s module doc for the
//! shared mechanics this delegates to. `about` itself has no body
//! content today, just a title, so this needs no item list at all —
//! background + title only.

use crate::ui::display::RawPixelBytes;
use crate::ui::pages::common;
use supren_no_panic::no_panic;

/// Real strip/DMA-window entry point (rendering overhaul's literal
/// Phase 5) — see `common::render_static_strip`'s doc comment.
#[no_panic]
pub fn render_strip<D>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
{
    common::render_static_strip(display, glyph_cache, "ABOUT", window_y0, window_height)
}

#[cfg(test)]
mod tests {
    use embedded_graphics::Drawable;
    use embedded_graphics::geometry::Point;
    use embedded_graphics::pixelcolor::Rgb565;
    use embedded_graphics::text::{Alignment, Text};
    use multi_mono_font::MultiMonoTextStyle;
    use multi_mono_font::ascii::FONT_10X20;
    use supren_render::command_count_for;

    const PROBE_CAPACITY: usize = 4096;

    #[test]
    fn about_title_command_count_is_known_and_bounded() {
        let style = MultiMonoTextStyle::new(&[&FONT_10X20], Rgb565::new(31, 63, 31));
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            Text::with_alignment("ABOUT", Point::new(120, 30), style, Alignment::Center)
                .draw(sink)
                .unwrap();
        });
        assert!(
            count <= 400,
            "ABOUT title produced {count} commands — re-measure and update \
             about::MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0, "must have drawn something");
    }
}
