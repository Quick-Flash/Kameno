/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embedded_graphics::pixelcolor::Rgb565;
use supren_no_panic::no_panic;

use crate::ui::display::{DISPLAY_HEIGHT, DISPLAY_WIDTH, RawPixelBytes, TOKYO_FG};
use crate::ui::raster::{blit_mask, fill_rect};

const QUETZAL_HEIGHT: i32 = 98;
const SUPREN_WIDTH: usize = 94;
const SUPREN_HEIGHT: i32 = 86;
const QUETZAL_WIDTH: usize = 124;
const START_Y: i32 = 164;
const END_Y: i32 = -98;
const SUPREN_Y: i32 = (DISPLAY_HEIGHT - SUPREN_HEIGHT) / 2;

/// 1-bit artwork; set bits are drawn in `TOKYO_FG`, clear bits are transparent.
static SUPREN_LOGO: &[u8] = include_bytes!("../../../../../../assets/Supren-v2.raw");
static QUETZAL: &[u8] = include_bytes!("../../../../../../assets/quetzalcoatlus-v2.raw");

/// Strip-mode entry point (rendering overhaul Phase 9): renders the
/// startup animation into a small window-sized buffer instead of a
/// full-screen framebuffer. `display` is a `StripBuffer` whose row 0
/// represents *screen* row `window_y0`; every Y is shifted by `-window_y0`
/// and anything outside the buffer is clipped.
///
/// Unlike the full-frame path, this has no ping-pong dirty tracking —
/// every strip is fully repainted each frame (background fill + images),
/// which is correct because the strip buffers are ephemeral.
#[no_panic]
pub fn render_strip<D>(
    display: &mut D,
    current_instant_us: u64,
    startup_instant_us: u64,
    animation_time_ms: u16,
    canvas_color: Rgb565,
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
{
    // A 0 ms animation is already finished; `max(1)` also keeps the divide
    // below from ever seeing zero.
    let animation_us = (u32::from(animation_time_ms) * 1000).max(1);
    let elapsed_us = current_instant_us.saturating_sub(startup_instant_us) as u32;
    let animation_time_us = elapsed_us.min(animation_us);

    let total_movement = START_Y - END_Y;
    let movement = (total_movement * animation_time_us as i32) / animation_us as i32;
    let current_y = START_Y - movement;

    // Fill the entire strip with the canvas color.
    fill_rect(display, canvas_color, 0, DISPLAY_WIDTH, 0, window_height);

    // SUPREN logo — draw only if the quetzal has risen past it.
    if current_y <= SUPREN_Y - 10 {
        blit_mask(
            display,
            SUPREN_LOGO,
            SUPREN_WIDTH,
            (DISPLAY_WIDTH - SUPREN_WIDTH as i32) / 2,
            SUPREN_Y - window_y0,
            TOKYO_FG,
        );
    }

    // Clear the top portion of the quetzal bounding box (gradual reveal).
    let top = current_y - window_y0;
    fill_rect(
        display,
        canvas_color,
        0,
        DISPLAY_WIDTH,
        top,
        top + QUETZAL_HEIGHT - 33,
    );

    blit_mask(
        display,
        QUETZAL,
        QUETZAL_WIDTH,
        (DISPLAY_WIDTH - QUETZAL_WIDTH as i32) / 2,
        top,
        TOKYO_FG,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::image::{GetPixel, ImageRaw};
    use embedded_graphics::pixelcolor::BinaryColor;
    use embedded_graphics::prelude::*;
    use embedded_graphics::primitives::{PrimitiveStyle, Rectangle};
    use lcd_async::raw_framebuf::RawFrameBuf;

    const STRIP: usize = 32;

    /// The embedded-graphics drawing this page used before it was rewritten.
    fn reference(
        display: &mut RawFrameBuf<Rgb565, &mut [u8]>,
        current_y: i32,
        canvas_color: Rgb565,
        window_y0: i32,
    ) {
        let height = STRIP as u32;
        Rectangle::new(Point::new(0, 0), Size::new(DISPLAY_WIDTH as u32, height))
            .into_styled(PrimitiveStyle::with_fill(canvas_color))
            .draw(display)
            .unwrap();
        let image = |data: &'static [u8],
                     width: usize,
                     x: i32,
                     y: i32,
                     display: &mut RawFrameBuf<Rgb565, &mut [u8]>| {
            let raw: ImageRaw<BinaryColor> = ImageRaw::new(data, width as u32);
            for py in 0..raw.size().height as i32 {
                for px in 0..width as i32 {
                    if raw.pixel(Point::new(px, py)) == Some(BinaryColor::On) {
                        Pixel(Point::new(px + x, py + y), TOKYO_FG)
                            .draw(display)
                            .unwrap();
                    }
                }
            }
        };
        if current_y <= SUPREN_Y - 10 {
            image(
                SUPREN_LOGO,
                SUPREN_WIDTH,
                (DISPLAY_WIDTH - SUPREN_WIDTH as i32) / 2,
                SUPREN_Y - window_y0,
                display,
            );
        }
        Rectangle::new(
            Point::new(0, current_y - window_y0),
            Size::new(DISPLAY_WIDTH as u32, (QUETZAL_HEIGHT - 33) as u32),
        )
        .into_styled(PrimitiveStyle::with_fill(canvas_color))
        .draw(display)
        .unwrap();
        image(
            QUETZAL,
            QUETZAL_WIDTH,
            (DISPLAY_WIDTH - QUETZAL_WIDTH as i32) / 2,
            current_y - window_y0,
            display,
        );
    }

    #[test]
    fn matches_embedded_graphics_rendering_in_every_strip() {
        let canvas = Rgb565::new(2, 4, 6);
        for step in 0..=20 {
            let elapsed_us = step * 100_000;
            let movement = ((START_Y - END_Y) * elapsed_us) / 2_000_000;
            let current_y = START_Y - movement;
            for window_y0 in (0..DISPLAY_HEIGHT).step_by(STRIP) {
                let mut expected = [0u8; DISPLAY_WIDTH as usize * STRIP * 2];
                reference(
                    &mut RawFrameBuf::new(&mut expected[..], DISPLAY_WIDTH as usize, STRIP),
                    current_y,
                    canvas,
                    window_y0,
                );
                let mut actual = [0u8; DISPLAY_WIDTH as usize * STRIP * 2];
                render_strip(
                    &mut RawFrameBuf::<Rgb565, _>::new(
                        &mut actual[..],
                        DISPLAY_WIDTH as usize,
                        STRIP,
                    ),
                    elapsed_us as u64,
                    0,
                    2000,
                    canvas,
                    window_y0,
                    STRIP as i32,
                );
                assert!(expected == actual, "step {step} window {window_y0}");
            }
        }
    }

    #[test]
    fn zero_length_animation_is_finished_instead_of_dividing_by_zero() {
        let mut strip = [0u8; DISPLAY_WIDTH as usize * STRIP * 2];
        render_strip(
            &mut RawFrameBuf::<Rgb565, _>::new(&mut strip[..], DISPLAY_WIDTH as usize, STRIP),
            5,
            0,
            0,
            Rgb565::new(0, 0, 0),
            0,
            STRIP as i32,
        );
    }
}
