/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use supren_no_panic::no_panic;

use smart_leds::RGB8;

#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub enum LedColor {
    Off,
    Red,
    Green,
    Blue,
    Yellow,
    Cyan,
    Magenta,
    White,
    Orange,
    Purple,
    Pink,
}

impl LedColor {
    #[no_panic]
    pub fn to_rgb8(self, brightness: u8) -> RGB8 {
        let (r, g, b) = match self {
            LedColor::Off => (0, 0, 0),
            LedColor::Red => (255, 0, 0),
            LedColor::Green => (0, 255, 0),
            LedColor::Blue => (0, 0, 255),
            LedColor::Yellow => (255, 255, 0),
            LedColor::Cyan => (0, 255, 255),
            LedColor::Magenta => (255, 0, 255),
            LedColor::White => (255, 255, 255),
            LedColor::Orange => (255, 165, 0),
            LedColor::Purple => (128, 0, 128),
            LedColor::Pink => (255, 192, 203),
        };

        // Apply brightness scaling
        RGB8::new(
            ((r as u16 * brightness as u16) / 255) as u8,
            ((g as u16 * brightness as u16) / 255) as u8,
            ((b as u16 * brightness as u16) / 255) as u8,
        )
    }
}
