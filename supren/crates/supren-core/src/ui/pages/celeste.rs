/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Celeste Classic gameplay page — the game draws straight into the
//! 240×320 display's own framebuffer at 2× scale, with black borders drawn
//! around it here.
//!
//! 128×128 doesn't map cleanly onto a 240×320 panel: 1× wastes most of the
//! screen, and 2× (256×256) is 16px too wide to fit at all. Rather than a
//! non-integer scale (uneven pixel widths) or a non-uniform stretch (visibly
//! distorts jump arcs and hitboxes in a precision platformer), we keep clean
//! 2× nearest-neighbor scaling and crop 4 native px off the left and right
//! edges (~3% each side — collision still simulates the full 128 columns,
//! only the display is narrower) so the scaled width lands exactly on 240.
//! The full 128 rows stay visible, letterboxed top and bottom.
//!
//! There's no separate 128×128 pixel buffer or blit pass: `supren_games`'s
//! `Pico8Screen` writes final RGB565 bytes directly into a
//! [`supren_games::celeste::renderer::ScreenTarget`] built by
//! [`game_screen_target`] here, wrapping a sub-region of the display's own
//! framebuffer bytes ([`RawPixelBytes`]).

use crate::ui::pages::game_theme::fill;
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use lcd_async::raw_framebuf::{RawBufferBackendMut, RawFrameBuf};
use matrix_gui::prelude::*;
use supren_games::celeste::renderer::ScreenTarget;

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

/// Draws the black borders around the 2×-scaled game area.
///
/// The borders are static, so this should only be called once per back
/// buffer after switching into this page (redrawing every frame would waste
/// CPU on a real-time page that already redraws its game area every single
/// tick — see the caller in `renderer.rs`, which shrinks the dirty-row range
/// to just `OY..OY + SCALED_H` once borders no longer need to be
/// (re)transmitted).
pub fn render_borders<D>(ui: &mut Ui<'_, D, Rgb565>)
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

/// Builds a [`ScreenTarget`] that draws the 2×-scaled, cropped Celeste view
/// straight into `raw`'s RGB565 bytes, positioned at `(OX, OY)`.
pub(crate) fn game_screen_target<D: RawPixelBytes>(raw: &mut D) -> ScreenTarget<'_> {
    let stride_px = raw.width_px();
    ScreenTarget {
        buf: raw.as_mut_rgb565_bytes(),
        stride_px,
        origin_x: OX,
        origin_y: OY,
        scale: SCALE,
        crop_x: CROP_X,
    }
}

/// Bridges from the generic `embedded_graphics::DrawTarget` that `renderer.rs`
/// draws everything else through, to the raw RGB565 bytes Celeste's
/// `Pico8Screen` writes into directly. `render()`'s `D` is always a
/// `RawFrameBuf` in practice (the two real call sites in `display.rs` build
/// nothing else) — this trait just makes that capability nameable without
/// requiring `render()` to give up its generic `DrawTarget` bound.
pub trait RawPixelBytes {
    fn as_mut_rgb565_bytes(&mut self) -> &mut [u8];
    fn width_px(&self) -> usize;
}

impl<BUF: RawBufferBackendMut> RawPixelBytes for RawFrameBuf<Rgb565, BUF> {
    fn as_mut_rgb565_bytes(&mut self) -> &mut [u8] {
        self.as_mut_bytes()
    }

    fn width_px(&self) -> usize {
        self.width()
    }
}
