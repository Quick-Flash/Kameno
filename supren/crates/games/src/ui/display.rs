/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Display constants used by game rendering — screen dimensions, fonts, and
//! the Tokyo Night color palette. These are the subset of `supren-core`'s
//! `ui::display` that game rendering code needs, defined here so games can
//! render themselves without a circular dependency on `supren-core`.

use multi_mono_font::ascii::{FONT_6X10, FONT_10X20};
use supren_no_panic::no_panic;
use supren_render::Rgb444;

pub type UiFont<'a> = multi_mono_font::MultiMonoFontList<'a>;

#[no_panic]
pub const fn rgb444(hex: u32) -> Rgb444 {
    Rgb444::from_rgb888(hex)
}

pub const DISPLAY_WIDTH: i32 = 240;
pub const DISPLAY_HEIGHT: i32 = 320;

pub const TITLE_FONT: UiFont<'static> = &[&FONT_10X20];
pub const BODY_FONT: UiFont<'static> = &[&FONT_6X10];

// Tokyo Night `bg_dark` palette.
pub const TOKYO_BG: Rgb444 = rgb444(0x16161E);
pub const TOKYO_FG: Rgb444 = rgb444(0xC0CAF5);
pub const TOKYO_COMMENT: Rgb444 = rgb444(0x565F89);
pub const ACCENT_TITLE: Rgb444 = rgb444(0x7AA2F7);
