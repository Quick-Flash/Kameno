/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Display constants used by game rendering — screen dimensions, fonts, and
//! the Tokyo Night color palette. These are the subset of `supren-core`'s
//! `ui::display` that game rendering code needs, defined here so games can
//! render themselves without a circular dependency on `supren-core`.

use embedded_graphics::pixelcolor::Rgb565;
use multi_mono_font::ascii::{FONT_6X10, FONT_10X20};
use supren_no_panic::no_panic;

pub type UiFont<'a> = multi_mono_font::MultiMonoFontList<'a>;

#[no_panic]
pub const fn rgb565(hex: u32) -> Rgb565 {
    Rgb565::new(
        ((hex >> 19) & 0xFF) as u8,
        ((hex >> 10) & 0xFF) as u8,
        ((hex >> 3) & 0xFF) as u8,
    )
}

pub const DISPLAY_WIDTH: i32 = 240;
pub const DISPLAY_HEIGHT: i32 = 320;

pub const TITLE_FONT: UiFont<'static> = &[&FONT_10X20];
pub const BODY_FONT: UiFont<'static> = &[&FONT_6X10];

// Tokyo Night `bg_dark` palette.
pub const TOKYO_BG: Rgb565 = rgb565(0x16161E);
pub const TOKYO_FG: Rgb565 = rgb565(0xC0CAF5);
pub const TOKYO_COMMENT: Rgb565 = rgb565(0x565F89);
pub const ACCENT_TITLE: Rgb565 = rgb565(0x7AA2F7);
