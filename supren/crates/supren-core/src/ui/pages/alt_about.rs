/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Alt-UI version of `about` — see `alt_common`'s module doc for the
//! shared mechanics this delegates to. `about` itself has no body
//! content today, just a title, so this needs no item list at all —
//! background + title only.

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;

use crate::ui::display::RawPixelBytes;
use crate::ui::pages::alt_common;

pub fn render<D>(display: &mut D, glyph_cache: &mut alt_common::AltGlyphCache) -> (i32, i32)
where
    D: DrawTarget<Color = Rgb565> + RawPixelBytes,
{
    alt_common::render_static(display, glyph_cache, "ABOUT")
}

/// Real strip/DMA-window entry point (rendering overhaul's literal
/// Phase 5) — see `alt_common::render_static_strip`'s doc comment.
pub fn render_strip<D>(
    display: &mut D,
    glyph_cache: &mut alt_common::AltGlyphCache,
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
{
    alt_common::render_static_strip(display, glyph_cache, "ABOUT", window_y0, window_height)
}
