/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Celeste Classic gameplay page — blits the 128×128 PICO-8 framebuffer
//! onto the 240×320 display at 2× scale, with black borders.
//!
//! 128×128 doesn't map cleanly onto a 240×320 panel: 1× wastes most of the
//! screen, and 2× (256×256) is 16px too wide to fit at all. Rather than a
//! non-integer scale (uneven pixel widths) or a non-uniform stretch (visibly
//! distorts jump arcs and hitboxes in a precision platformer), we keep clean
//! 2× nearest-neighbor scaling and crop 4 native px off the left and right
//! edges (~3% each side — collision still simulates the full 128 columns,
//! only the display is narrower) so the scaled width lands exactly on 240.
//! The full 128 rows stay visible, letterboxed top and bottom.

use embedded_graphics::Drawable;
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::pixelcolor::raw::RawU16;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use matrix_gui::prelude::*;
use supren_games::celeste::data::PALETTE_RGB565;
use crate::ui::pages::game_theme::fill;

/// Native PICO-8 framebuffer size.
const PICO8_W: i32 = 128;
const PICO8_H: i32 = 128;
/// Nearest-neighbor upscale factor.
const SCALE: i32 = 2;
/// Native px cropped off *each* of the left/right edges so `SCALED_W` lands
/// exactly on `DISPLAY_W` (128 - 2*4 = 120; 120*2 = 240).
const CROP_X: i32 = 4;

const DISPLAY_W: i32 = 240;
const DISPLAY_H: i32 = 320;
const SCALED_W: i32 = (PICO8_W - 2 * CROP_X) * SCALE;
pub(crate) const SCALED_H: i32 = PICO8_H * SCALE;
const OX: i32 = (DISPLAY_W - SCALED_W) / 2; // 0 — SCALED_W already fills the width
pub(crate) const OY: i32 = (DISPLAY_H - SCALED_H) / 2; // 32

/// Renders the Celeste framebuffer at 2× scale, centered on the display with
/// black borders.
///
/// `draw_borders` should be `true` only on the first render after switching
/// into this page on a given back buffer. The borders are static, so
/// redrawing them every frame would waste CPU on a real-time page that
/// already redraws its game area every single tick; the caller is expected
/// to also shrink the dirty-row range to just the game area (`OY` ..
/// `OY + SCALED_H`) once borders no longer need to be (re)transmitted.
pub fn render<D>(ui: &mut Ui<'_, D, Rgb565>, pixels: &[u8], draw_borders: bool)
where
    D: DrawTarget<Color = Rgb565>,
{
    if draw_borders {
        // ── Black borders ───────────────────────────────────────────────────
        // Top
        ui.draw(
            &Rectangle::new(Point::zero(), Size::new(DISPLAY_W as u32, OY as u32))
                .into_styled(fill(Rgb565::BLACK)),
        )
        .ok();
        // Bottom
        ui.draw(
            &Rectangle::new(
                Point::new(0, OY + SCALED_H),
                Size::new(DISPLAY_W as u32, (DISPLAY_H - OY - SCALED_H) as u32),
            )
            .into_styled(fill(Rgb565::BLACK)),
        )
        .ok();
        // Left (zero-width at the current scale/crop, kept for robustness if
        // the constants above ever change)
        ui.draw(
            &Rectangle::new(Point::new(0, OY), Size::new(OX as u32, SCALED_H as u32))
                .into_styled(fill(Rgb565::BLACK)),
        )
        .ok();
        // Right
        ui.draw(
            &Rectangle::new(
                Point::new(OX + SCALED_W, OY),
                Size::new((DISPLAY_W - OX - SCALED_W) as u32, SCALED_H as u32),
            )
            .into_styled(fill(Rgb565::BLACK)),
        )
        .ok();
    }

    // ── Blit the framebuffer at 2× in one `fill_contiguous` call, mapping
    // palette indices straight to Rgb565. Avoids re-encoding each row into
    // big-endian bytes just to have `embedded_graphics::Image` re-decode them
    // pixel-by-pixel — one redundant encode/decode round trip per pixel.
    ui.draw(&Pico8Blit { pixels }).ok();
}

/// Blits the indexed PICO-8 framebuffer, nearest-neighbor upscaled by
/// `SCALE` and cropped by `CROP_X` on each side, via a single
/// `fill_contiguous` call instead of one `embedded_graphics::Image` draw per
/// row.
struct Pico8Blit<'a> {
    pixels: &'a [u8],
}

impl Drawable for Pico8Blit<'_> {
    type Color = Rgb565;
    type Output = ();

    fn draw<D>(&self, target: &mut D) -> Result<(), D::Error>
    where
        D: DrawTarget<Color = Rgb565>,
    {
        let area = Rectangle::new(Point::new(OX, OY), Size::new(SCALED_W as u32, SCALED_H as u32));
        let pixels = self.pixels;
        target.fill_contiguous(
            &area,
            (0..SCALED_H).flat_map(move |dy| {
                let sy = (dy / SCALE) as usize;
                let row = &pixels[sy * PICO8_W as usize..(sy + 1) * PICO8_W as usize];
                (0..SCALED_W).map(move |dx| {
                    let sx = CROP_X as usize + (dx / SCALE) as usize;
                    Rgb565::from(RawU16::new(PALETTE_RGB565[row[sx] as usize & 15]))
                })
            }),
        )
    }
}
