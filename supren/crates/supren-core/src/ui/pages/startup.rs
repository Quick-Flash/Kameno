/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::fmt::Write as _;

use embedded_graphics::image::{GetPixel, ImageRaw};
use embedded_graphics::pixelcolor::{BinaryColor, Rgb565};
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyle, Rectangle};
use embedded_graphics::text::{Alignment, Text};
use heapless::String;
use lcd_async::raw_framebuf::RawFrameBuf;
use multi_mono_font::MultiMonoTextStyle;

use crate::telemetry::SYSTEM_TELEMETRY;
use crate::ui::display::{BODY_FONT, DISPLAY_HEIGHT, DISPLAY_WIDTH, RawPixelBytes, TOKYO_FG};

/// A custom drawable that draws a 1-bit `ImageRaw<BinaryColor>` source asset
/// onto an `Rgb565` target, painting `On` pixels in `color` and skipping `Off`
/// pixels (so the target shows through — i.e. "transparent").
///
/// Lets the existing 1-bit `.raw` assets keep working as placeholders on the
/// new color display until they're replaced with native `Rgb565` artwork.
pub struct TransparentImage<'a> {
    raw: &'a ImageRaw<'a, BinaryColor>,
    pos: Point,
    color: Rgb565,
}

impl<'a> TransparentImage<'a> {
    pub fn new(raw: &'a ImageRaw<BinaryColor>, pos: Point, color: Rgb565) -> Self {
        Self { raw, pos, color }
    }
}

impl<'a> Drawable for TransparentImage<'a> {
    type Color = Rgb565;
    type Output = ();

    fn draw<D>(&self, target: &mut D) -> Result<Self::Output, D::Error>
    where
        D: DrawTarget<Color = Self::Color>,
    {
        let size = self.raw.size();

        for y in 0..size.height as i32 {
            for x in 0..size.width as i32 {
                let p = Point::new(x, y);

                if self.raw.pixel(p) == Some(BinaryColor::On) {
                    Pixel(p + self.pos, self.color).draw(target)?;
                }
            }
        }

        Ok(())
    }
}

const QUETZAL_HEIGHT: i32 = 98;

/// Strip-mode entry point (rendering overhaul Phase 9): renders the
/// startup animation into a small window-sized buffer instead of a
/// full-screen framebuffer. `display` is a `StripBuffer` whose row 0
/// represents *screen* row `window_y0`. All existing `embedded_graphics`
/// draw calls are reused by wrapping the raw bytes in a `RawFrameBuf`
/// (which implements `DrawTarget`) and offsetting Y by `-window_y0`;
/// the `DrawTarget` clips anything outside the strip's bounds.
///
/// Unlike the full-frame path, this has no ping-pong dirty tracking —
/// every strip is fully repainted each frame (background fill + images
/// + text), which is correct because the strip buffers are ephemeral.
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
    let width = display.width_px();
    let mut fbuf =
        RawFrameBuf::<Rgb565, _>::new(display.as_mut_rgb565_bytes(), width, window_height as usize);
    render_strip_inner(
        &mut fbuf,
        current_instant_us,
        startup_instant_us,
        animation_time_ms,
        canvas_color,
        window_y0,
        window_height,
    );
}

/// Inner helper that draws the startup animation into a `DrawTarget`
/// whose coordinate space is `[0, window_height)`, representing screen
/// rows `[window_y0, window_y0 + window_height)`. All Y values from
/// the full-frame path are shifted by `-window_y0` before drawing;
/// the target's own bounds clip anything outside the strip.
fn render_strip_inner<D>(
    display: &mut D,
    current_instant_us: u64,
    startup_instant_us: u64,
    animation_time_ms: u16,
    canvas_color: Rgb565,
    window_y0: i32,
    window_height: i32,
) where
    D: DrawTarget<Color = Rgb565>,
{
    const SUPREN_WIDTH: u32 = 94;
    const SUPREN_HEIGHT: u32 = 86;
    const QUETZAL_WIDTH: u32 = 124;
    const START_Y: i32 = 164;
    const END_Y: i32 = -98;
    const SUPREN_Y: i32 = (DISPLAY_HEIGHT - SUPREN_HEIGHT as i32) / 2;

    let animation_us = animation_time_ms as u32 * 1000;
    let elapsed_us = current_instant_us.saturating_sub(startup_instant_us) as u32;
    let animation_time_us = elapsed_us.min(animation_us);

    let total_movement = START_Y - END_Y;
    let movement = (total_movement * animation_time_us as i32) / animation_us as i32;
    let current_y = START_Y - movement;

    // Fill the entire strip with the canvas color.
    Rectangle::new(
        Point::new(0, 0),
        Size::new(DISPLAY_WIDTH as u32, window_height as u32),
    )
    .into_styled(PrimitiveStyle::with_fill(canvas_color))
    .draw(display)
    .ok();

    // SUPREN logo — draw only if the quetzal has risen past it.
    if current_y <= SUPREN_Y - 10 {
        let raw_supren: ImageRaw<BinaryColor> = ImageRaw::new(
            include_bytes!("../../../../../../assets/Supren-v2.raw"),
            SUPREN_WIDTH,
        );

        let supren = TransparentImage::new(
            &raw_supren,
            Point::new(
                (DISPLAY_WIDTH - SUPREN_WIDTH as i32) / 2,
                SUPREN_Y - window_y0,
            ),
            TOKYO_FG,
        );
        supren.draw(display).ok();
    }

    // Clear the top portion of the quetzal bounding box (gradual reveal).
    Rectangle::new(
        Point::new(0, current_y - window_y0),
        Size::new(DISPLAY_WIDTH as u32, (QUETZAL_HEIGHT - 33) as u32),
    )
    .into_styled(PrimitiveStyle::with_fill(canvas_color))
    .draw(display)
    .ok();

    // Quetzal image.
    let raw_quetzal: ImageRaw<BinaryColor> = ImageRaw::new(
        include_bytes!("../../../../../../assets/quetzalcoatlus-v2.raw"),
        QUETZAL_WIDTH,
    );

    let quetzal = TransparentImage::new(
        &raw_quetzal,
        Point::new(
            (DISPLAY_WIDTH - QUETZAL_WIDTH as i32) / 2,
            current_y - window_y0,
        ),
        TOKYO_FG,
    );
    quetzal.draw(display).ok();

    // Crash/panic info.
    let crash_count = SYSTEM_TELEMETRY.crash_count();
    if crash_count > 0 {
        let crash_info = SYSTEM_TELEMETRY.crash_info();
        let mut msg: String<48> = String::new();
        if crash_count & 0x8000_0000 != 0 {
            let _ = write!(
                msg,
                "HARDFAULT x{} PC{:08x} LR{:08x}",
                crash_count & 0x7fff_ffff,
                crash_info,
                crash_count & 0x7fff_ffff
            );
        } else {
            let line = crash_info & 0xFFFF;
            let file_hash = crash_info >> 16;
            let _ = write!(msg, "PANIC x{} h{:04x} L{}", crash_count, file_hash, line);
        }

        let style = MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG);
        Text::with_alignment(
            &msg,
            Point::new(DISPLAY_WIDTH / 2, DISPLAY_HEIGHT - 4 - window_y0),
            style,
            Alignment::Center,
        )
        .draw(display)
        .ok();
    }

    // Stack HWM.
    let stack_hwm = SYSTEM_TELEMETRY.stack_hwm();
    let mut stack_msg: String<32> = String::new();
    let _ = write!(stack_msg, "STACK {}B", stack_hwm);

    let style = MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG);
    Text::with_alignment(
        &stack_msg,
        Point::new(DISPLAY_WIDTH / 2, DISPLAY_HEIGHT - 14 - window_y0),
        style,
        Alignment::Center,
    )
    .draw(display)
    .ok();
}
