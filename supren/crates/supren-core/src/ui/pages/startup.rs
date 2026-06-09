/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embedded_graphics::image::{GetPixel, ImageRaw};
use embedded_graphics::pixelcolor::{BinaryColor, Rgb565};
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyle, Rectangle};

use crate::ui::display::{DISPLAY_HEIGHT, DISPLAY_WIDTH, TOKYO_FG, supren_canvas_color};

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

/// Startup is a continuous animation drawn directly onto the framebuffer
/// (not matrix-gui widgets) — it clears and redraws its own moving parts each
/// frame across most of the screen, so it's always a full-frame update
/// regardless of dirty-region tracking.
pub fn render<D>(
    display: &mut D,
    current_instant_us: u64,
    startup_instant_us: u64,
    animation_time_ms: u16,
) where
    D: DrawTarget<Color = Rgb565>,
{
    const SUPREN_WIDTH: u32 = 94;
    const SUPREN_HEIGHT: u32 = 86;
    const START_Y: i32 = 164;
    const END_Y: i32 = -98;
    const SUPREN_Y: i32 = (DISPLAY_HEIGHT - SUPREN_HEIGHT as i32) / 2;

    let animation_us = animation_time_ms as u32 * 1000;
    let elapsed_us = current_instant_us.saturating_sub(startup_instant_us) as u32;
    let animation_time_us = elapsed_us.min(animation_us);

    let total_movement = START_Y - END_Y;
    let movement = (total_movement * animation_time_us as i32) / animation_us as i32;
    let current_y = START_Y - movement;

    if current_y <= SUPREN_Y - 10 {
        let raw_supren: ImageRaw<BinaryColor> = ImageRaw::new(
            include_bytes!("../../../../../../assets/Supren-v2.raw"),
            SUPREN_WIDTH,
        );

        let supren = TransparentImage::new(
            &raw_supren,
            Point::new((DISPLAY_WIDTH - SUPREN_WIDTH as i32) / 2, SUPREN_Y),
            TOKYO_FG,
        );
        supren.draw(display).ok();
    }

    const QUETZAL_WIDTH: u32 = 124;
    const QUETZAL_HEIGHT: u32 = 98;

    Rectangle::new(
        Point::new(0, current_y),
        Size::new(DISPLAY_WIDTH as u32, QUETZAL_HEIGHT - 33),
    )
    .into_styled(PrimitiveStyle::with_fill(supren_canvas_color()))
    .draw(display)
    .ok();

    let raw_quetzal: ImageRaw<BinaryColor> = ImageRaw::new(
        include_bytes!("../../../../../../assets/quetzalcoatlus-v2.raw"),
        QUETZAL_WIDTH,
    );

    let quetzal = TransparentImage::new(
        &raw_quetzal,
        Point::new((DISPLAY_WIDTH - QUETZAL_WIDTH as i32) / 2, current_y),
        TOKYO_FG,
    );
    quetzal.draw(display).ok();
}
