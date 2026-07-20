/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `render_via_commands`/`command_count_for` moved to `supren-render` in
//! the rendering overhaul's Phase 4, so `supren-games` can reach them
//! too without depending on `supren-core` (see `supren-render`'s
//! `pipeline.rs` module doc for the full reasoning, including the
//! `MAX_COMMANDS` sizing lessons from Phases 2-3). Re-exported here so
//! every existing `crate::ui::command_pipeline::*` reference in this
//! crate's alt-UI pages keeps working unchanged.

pub use supren_render::{command_count_for, render_via_commands, render_via_commands_windowed};

#[cfg(test)]
mod tests {
    use embedded_graphics::Drawable;
    use embedded_graphics::geometry::Point;
    use embedded_graphics::pixelcolor::Rgb565;
    use embedded_graphics::text::{Alignment, Text};
    use multi_mono_font::MultiMonoTextStyle;
    use multi_mono_font::ascii::FONT_10X20;

    use super::*;
    use crate::ui::display::RawPixelBytes;

    // Generous headroom for the measurement itself — this is a host-only
    // `Vec`, not a static, so there's no cost to over-sizing it here.
    const PROBE_CAPACITY: usize = 4096;

    #[test]
    fn about_title_command_count_is_known_and_bounded() {
        let style = MultiMonoTextStyle::new(&[&FONT_10X20], Rgb565::new(31, 63, 31));
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            Text::with_alignment("ABOUT", Point::new(120, 30), style, Alignment::Center)
                .draw(sink)
                .unwrap();
        });
        // Real measured count as of this writing (5 glyphs, FONT_10X20,
        // background-less/transparent so only ink pixels become
        // `DrawCommand::Pixel`s — see `MultiMonoFontDrawTarget::fill_contiguous`
        // in the `multi-mono-font` crate). Asserting an exact upper bound
        // here, not just "did it fit", so this test fails loudly (rather
        // than silently passing with room to spare) if the font/string
        // ever changes enough to need `about::MAX_COMMANDS` re-tuned.
        assert!(
            count <= 400,
            "ABOUT title produced {count} commands — re-measure and update \
             about::MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0, "must have drawn something");
    }

    #[test]
    fn render_via_commands_writes_into_an_existing_raw_byte_target() {
        struct FakeFramebuf {
            bytes: [u8; 4 * 4 * 2],
            width: usize,
        }
        impl RawPixelBytes for FakeFramebuf {
            fn as_mut_rgb565_bytes(&mut self) -> &mut [u8] {
                &mut self.bytes
            }
            fn width_px(&self) -> usize {
                self.width
            }
        }

        let mut fb = FakeFramebuf {
            bytes: [0u8; 4 * 4 * 2],
            width: 4,
        };
        render_via_commands::<_, 8>(&mut fb, 4, 4, |sink| {
            use embedded_graphics::prelude::*;
            use embedded_graphics::primitives::{PrimitiveStyle, Rectangle};
            Rectangle::new(Point::new(1, 1), Size::new(2, 2))
                .into_styled(PrimitiveStyle::with_fill(Rgb565::new(31, 0, 0)))
                .draw(sink)
                .unwrap();
        });
        let stride = 4 * 2;
        let off = stride + 2;
        let px = u16::from_be_bytes([fb.bytes[off], fb.bytes[off + 1]]);
        assert_eq!(
            px,
            (31u16) << 11,
            "the fill must have reached the raw bytes"
        );
    }
}
