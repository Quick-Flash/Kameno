/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! UI colour themes (the `theme` global setting). Colours are native RGB444,
//! one hex digit per channel; see docs/ui-redesign/README.md.

use core::sync::atomic::{AtomicU8, Ordering};

use supren_no_panic::no_panic;
use supren_render::Rgb444;

use crate::settings::UiTheme;

pub struct Theme {
    /// Draw the nebula artwork behind pages instead of a flat `canvas`.
    pub artwork: bool,
    /// Page background and full-frame clear.
    pub canvas: Rgb444,
    /// Panels drawn over the canvas.
    pub surface: Rgb444,
    pub text: Rgb444,
    /// Labels and secondary text.
    pub muted: Rgb444,
    /// Meter tracks and dividers.
    pub line: Rgb444,
    /// Page titles and the selected row's fill.
    pub accent: Rgb444,
    /// Raised areas inside cards: plots, the field being edited.
    pub select: Rgb444,
    /// Text on an `accent` fill.
    pub on_accent: Rgb444,
    /// Status colours: fine, needs attention, wrong.
    pub good: Rgb444,
    pub warn: Rgb444,
    pub bad: Rgb444,
    /// Corner radius of cards, in pixels.
    pub radius: i32,
}

#[no_panic]
const fn rgb(hex: u16) -> Rgb444 {
    Rgb444::from_raw(hex)
}

/// The original look: nebula artwork, white text, darkened selection bars.
const NEBULA: Theme = Theme {
    artwork: true,
    canvas: rgb(0x000),
    surface: rgb(0x111),
    text: rgb(0xFFF),
    muted: rgb(0xBBB),
    line: rgb(0x444),
    accent: rgb(0xFFF),
    select: rgb(0x222),
    on_accent: rgb(0x000),
    good: rgb(0x9C6),
    warn: rgb(0xEA6),
    bad: rgb(0xF78),
    radius: 4,
};

const TOKYO: Theme = Theme {
    artwork: false,
    canvas: rgb(0x001),
    surface: rgb(0x113),
    text: rgb(0xBBE),
    muted: rgb(0x78A),
    line: rgb(0x335),
    accent: rgb(0x69E),
    select: rgb(0x224),
    on_accent: rgb(0x001),
    good: rgb(0x8B5),
    warn: rgb(0xD95),
    bad: rgb(0xE67),
    radius: 5,
};

const PAPER: Theme = Theme {
    artwork: false,
    canvas: rgb(0xEDC),
    surface: rgb(0xFFE),
    text: rgb(0x322),
    muted: rgb(0x654),
    line: rgb(0xDCB),
    accent: rgb(0x36B),
    select: rgb(0xDCB),
    on_accent: rgb(0xFFF),
    good: rgb(0x362),
    warn: rgb(0x850),
    bad: rgb(0xB22),
    radius: 4,
};

const OLED: Theme = Theme {
    artwork: false,
    canvas: rgb(0x000),
    surface: rgb(0x111),
    text: rgb(0xEEE),
    muted: rgb(0x999),
    line: rgb(0x333),
    accent: rgb(0x0CA),
    select: rgb(0x222),
    on_accent: rgb(0x000),
    good: rgb(0x4D6),
    warn: rgb(0xFB2),
    bad: rgb(0xF56),
    radius: 0,
};

static CURRENT: AtomicU8 = AtomicU8::new(UiTheme::Nebula as u8);

#[no_panic]
pub fn set_theme(theme: UiTheme) {
    CURRENT.store(theme as u8, Ordering::Relaxed);
}

/// The theme pages draw with right now.
#[no_panic]
pub fn theme() -> &'static Theme {
    match CURRENT.load(Ordering::Relaxed) {
        1 => &TOKYO,
        2 => &PAPER,
        3 => &OLED,
        _ => &NEBULA,
    }
}
