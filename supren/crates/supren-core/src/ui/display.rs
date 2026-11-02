/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use supren_no_panic::no_panic;
use supren_render::Rgb444;

pub const DISPLAY_WIDTH: i32 = 240;
const _: () = assert!(DISPLAY_WIDTH as usize == supren_render::STRIP_WIDTH);
pub const DISPLAY_HEIGHT: i32 = 320;

/// Moved to `supren-render` in the rendering overhaul's Phase 4 so
/// `supren-games` can reach it too (see that crate's `raw_pixels.rs`
/// module doc for the full reasoning) — re-exported here so every
/// existing `crate::ui::display::RawPixelBytes` reference in this crate
/// keeps working unchanged.
pub use supren_render::RawPixelBytes;

/// Color for the full-frame canvas clear: the theme's canvas.
#[no_panic]
pub fn supren_canvas_color() -> Rgb444 {
    crate::ui::theme::theme().canvas
}
