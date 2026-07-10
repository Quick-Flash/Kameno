/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Arduventure gameplay page — the game renders into its own 128×64
//! monochrome framebuffer, which is then blitted into the 240×320 RGB565
//! display at 2× nearest-neighbor scale with black borders.
//!
//! 128×2 = 256 > 240, so we crop 4 native px off each side (same approach
//! as Celeste) to land exactly on 240px wide. 64×2 = 128 vertically,
//! letterboxed top and bottom.

use crate::ui::pages::game_theme::fill;
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;

/// Native Arduboy framebuffer size.
const ARDU_W: i32 = 128;
const ARDU_H: i32 = 64;
/// Nearest-neighbor upscale factor.
const SCALE: i32 = 2;
/// Native px cropped off *each* side so scaled width = 240.
const CROP_X: i32 = 4;

const DISPLAY_W: i32 = 240;
const DISPLAY_H: i32 = 320;
const SCALED_W: i32 = (ARDU_W - 2 * CROP_X) * SCALE; // 240
pub(crate) const SCALED_H: i32 = ARDU_H * SCALE; // 128
const OX: i32 = (DISPLAY_W - SCALED_W) / 2; // 0
pub(crate) const OY: i32 = (DISPLAY_H - SCALED_H) / 2; // 96

/// Draws the black borders around the 2×-scaled game area.
/// Only needs to be called once per back buffer after entering this page.
pub fn render_borders<D>(ui: &mut matrix_gui::prelude::Ui<'_, D, Rgb565>)
where
    D: DrawTarget<Color = Rgb565>,
{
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
    // Left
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

/// Blit parameters for the Arduventure game screen.
pub struct ArduBlitParams {
    pub origin_x: i32,
    pub origin_y: i32,
    pub scale: i32,
    pub crop_x: i32,
}

/// Returns the blit parameters for positioning the game in the display.
pub fn blit_params() -> ArduBlitParams {
    ArduBlitParams {
        origin_x: OX - CROP_X * SCALE,
        origin_y: OY,
        scale: SCALE,
        crop_x: CROP_X,
    }
}

/// Row indices into the Arduventure pause menu.
pub const PAUSE_ITEM_RESUME: usize = 0;
pub const PAUSE_ITEM_RESTART: usize = 1;
pub const PAUSE_ITEM_QUIT: usize = 2;
pub const PAUSE_ITEM_COUNT: usize = 3;

