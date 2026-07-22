/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `RawPixelBytes` — moved here from `supren-core` (rendering overhaul
//! Phase 4) so that both `supren-core` (UI) and `supren-games` (the six
//! `DrawTarget` games) can drive [`crate::pipeline::render_via_commands`]
//! against the same concrete framebuffer type without either crate
//! depending on the other. `supren-core` re-exports this trait from its
//! own `ui::display` module so existing call sites there don't need to
//! change.
//!
//! Stays implementable for the foreign `RawFrameBuf` type (from
//! `lcd_async`) because the trait itself — not the type — is local to
//! this crate (Rust's orphan rule only requires one or the other).

use embedded_graphics::pixelcolor::Rgb565;
use lcd_async::raw_framebuf::{RawBufferBackendMut, RawFrameBuf};

/// Bridges from the generic `embedded_graphics::DrawTarget` most
/// rendering code draws through, to the raw RGB565 bytes a handful of
/// call sites need directly (background image blits, the command
/// pipeline's own strip rasterization, the raw-draw games'
/// `GamesHost::draw_raw`).
pub trait RawPixelBytes {
    fn as_mut_rgb565_bytes(&mut self) -> &mut [u8];
    fn width_px(&self) -> usize;

    /// Screen-space rows represented by this backing buffer. Full-frame
    /// targets return `None`; strip adapters override this so raw-byte
    /// renderers preserve screen Y instead of treating every strip as row 0.
    fn window_rows(&self) -> Option<(i32, i32)> {
        None
    }
}

impl<BUF: RawBufferBackendMut> RawPixelBytes for RawFrameBuf<Rgb565, BUF> {
    fn as_mut_rgb565_bytes(&mut self) -> &mut [u8] {
        self.as_mut_bytes()
    }

    fn width_px(&self) -> usize {
        self.width()
    }
}
