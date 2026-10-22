/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyle, PrimitiveStyleBuilder};
use matrix_gui::prelude::*;
use multi_mono_font::ascii::FONT_6X10;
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

pub(crate) const BODY_FONT: UiFont<'static> = &[&FONT_6X10];

/// Supren's color theme — "Tokyo Night" (the `bg_dark`/Storm variant): a
/// near-black navy background, muted slate-blue chrome (borders), and a
/// single soft-lavender foreground for *all* body text. Unlike a per-region
/// rainbow, real Tokyo Night spends almost the whole screen on `bg`/`fg`/
/// `comment` and reserves its blues/greens/yellows for syntax highlights —
/// so here too, every region shares the same text color, and the palette's
/// blue is reserved solely for headers (`ACCENT_TITLE`) to mark them as
/// distinct without turning the screen into a grab-bag of hues. Color choice
/// is free at render time (only pixel/region count affects cost), so this
/// doesn't trade away any of the cost work above.
#[no_panic]
pub fn supren_style() -> Style<Rgb444> {
    Style {
        background_color: TOKYO_BG,
        border_color: TOKYO_COMMENT,
        text_color: TOKYO_FG,
        border_width: 1,
        default_font: BODY_FONT,
        default_padding: Size::new(2, 2),
        corner_radius: 6,
    }
}

/// Color for the full-frame canvas clear (`back_fbuf.clear(...)`) —
/// deliberately distinct from (and, for Tokyo Night, darker than)
/// `supren_style().background_color`. Widgets clear their own regions to the
/// style's background, so a matching canvas color would make every region
/// blend into one undifferentiated field; a darker canvas instead lets each
/// widget panel stand out against the backdrop. Paired with `supren_style()`
/// so a future theme picker swaps both together.
#[no_panic]
pub fn supren_canvas_color() -> Rgb444 {
    TOKYO_BG_CANVAS
}

// Tokyo Night `bg_dark` palette (https://github.com/enkia/tokyo-night-vscode-theme).
// Deliberately small: one background, one foreground, one muted "chrome"
// color for borders/de-emphasis, and a single accent reserved for headers —
// matching how the real theme actually distributes color (mostly bg/fg, with
// brighter hues used sparingly) rather than coloring every region distinctly.
pub(crate) const TOKYO_BG: Rgb444 = Rgb444::from_rgb888(0x16161E); // bg_dark — near-black navy
pub(crate) const TOKYO_FG: Rgb444 = Rgb444::from_rgb888(0xC0CAF5); // foreground — soft lavender-blue
pub(crate) const TOKYO_COMMENT: Rgb444 = Rgb444::from_rgb888(0x565F89); // comment — muted slate-blue chrome
const TOKYO_BLUE: Rgb444 = Rgb444::from_rgb888(0x7AA2F7); // sole accent — headers only

// Darker than `TOKYO_BG` on purpose: this is the *canvas* color (the
// full-frame clear), while `TOKYO_BG` is the color each widget clears its
// own region to. Keeping them distinct makes widget panels read as panels —
// separated from, and sitting on top of, the surrounding canvas — instead of
// blending into one undifferentiated field.
const TOKYO_BG_CANVAS: Rgb444 = Rgb444::from_rgb888(0x04050A); // near-black — global canvas backdrop

// All body text (names/values/counter/status) shares `supren_style`'s
// `text_color` — no per-region override — so the stats table reads as one
// unified block. Only headers get the accent, marking them as structurally
// different (a title) rather than just "a different color for variety".
pub(crate) const ACCENT_TITLE: Rgb444 = TOKYO_BLUE;

/// Fill style for painting the full region background before a `PlainText`
/// widget draws into it. `PlainText` only clears the area inset by
/// `padding_inner` — without this pre-fill, the outer strip shows canvas color
/// and the background boundary is flush with the text. Pre-filling first
/// extends the background to the region edge so `with_padding(N, 0)` becomes
/// genuine text-to-background margin.
#[no_panic]
pub fn panel_bg_style() -> PrimitiveStyle<Rgb444> {
    PrimitiveStyleBuilder::new().fill_color(TOKYO_BG).build()
}
