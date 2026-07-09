/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Celeste Classic gameplay page — blits the 128×128 PICO-8 framebuffer
//! centered on the 240×320 display at 1× scale, with black borders.

use embedded_graphics::image::{Image, ImageRawBE};
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use embedded_graphics::{draw_target::DrawTarget};
use matrix_gui::prelude::*;
use supren_games::celeste::data::PALETTE_RGB565;
use crate::ui::pages::game_theme::fill;

const PICO8_W: i32 = 128;
const PICO8_H: i32 = 128;
const DISPLAY_W: i32 = 240;
const DISPLAY_H: i32 = 320;
const OX: i32 = (DISPLAY_W - PICO8_W) / 2; // 56
const OY: i32 = (DISPLAY_H - PICO8_H) / 2; // 96

/// Renders the Celeste framebuffer centered on the display with black borders.
pub fn render<D>(ui: &mut Ui<'_, D, Rgb565>, pixels: &[u8])
where
    D: DrawTarget<Color = Rgb565>,
{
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
            Point::new(0, OY + PICO8_H),
            Size::new(DISPLAY_W as u32, (DISPLAY_H - OY - PICO8_H) as u32),
        )
        .into_styled(fill(Rgb565::BLACK)),
    )
    .ok();
    // Left
    ui.draw(
        &Rectangle::new(Point::new(0, OY), Size::new(OX as u32, PICO8_H as u32))
            .into_styled(fill(Rgb565::BLACK)),
    )
    .ok();
    // Right
    ui.draw(
        &Rectangle::new(
            Point::new(OX + PICO8_W, OY),
            Size::new((DISPLAY_W - OX - PICO8_W) as u32, PICO8_H as u32),
        )
        .into_styled(fill(Rgb565::BLACK)),
    )
    .ok();

    // ── Blit the 128×128 framebuffer, one row at a time ─────────────────
    // Converting indexed pixels to big-endian RGB565 for ImageRawBE.
    for y in 0..PICO8_H as usize {
        let mut row_buf = [0u8; PICO8_W as usize * 2];
        let row_start = y * PICO8_W as usize;
        for x in 0..PICO8_W as usize {
            let c = pixels[row_start + x];
            let rgb = PALETTE_RGB565[c as usize & 15];
            row_buf[x * 2] = (rgb >> 8) as u8;
            row_buf[x * 2 + 1] = (rgb & 0xFF) as u8;
        }
        let raw = ImageRawBE::<Rgb565>::new(&row_buf, PICO8_W as u32);
        ui.draw(&Image::new(&raw, Point::new(OX, OY + y as i32)))
            .ok();
    }
}
