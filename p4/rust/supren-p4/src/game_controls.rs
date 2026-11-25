/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::sync::atomic::{AtomicU8, Ordering};

use embedded_graphics::mono_font::{MonoTextStyle, ascii::FONT_10X20};
use embedded_graphics::pixelcolor::{Rgb565, RgbColor};
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use embedded_graphics::text::{Alignment, Text};
use platform_idf::board::{FrameBuffer, TouchPoint};

static PRESSED: AtomicU8 = AtomicU8::new(0);

pub enum Menu {
    Controls,
    Photos,
    /// The game library.
    Games,
}

const fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

const CONTROLS: Rectangle = rect(838, 12, 174, 55);
const PHOTOS: Rectangle = rect(12, 32, 168, 55);
const GAMES: Rectangle = rect(12, 100, 168, 55);

// Active-high bits in Game Boy order. All controls occupy the side margins.
const BUTTONS: [(u8, &str, Rectangle); 9] = [
    // A single contact can roll B -> A+B -> A, with no inactive gap.
    (2, "B", rect(832, 272, 68, 128)),
    (3, "A+B", rect(900, 272, 50, 128)),
    (1, "A", rect(950, 272, 68, 128)),
    (4, "Select", rect(838, 516, 174, 61)),
    (8, "Start", rect(838, 445, 174, 61)),
    (16, "Right", rect(121, 296, 66, 82)),
    (32, "Left", rect(5, 296, 66, 82)),
    (64, "Up", rect(55, 220, 82, 76)),
    (128, "Down", rect(55, 378, 82, 76)),
];

fn point(touch: TouchPoint) -> Point {
    Point::new(i32::from(touch.x), i32::from(touch.y))
}

pub fn menu(touch: TouchPoint) -> Option<Menu> {
    let p = point(touch);
    if CONTROLS.contains(p) {
        Some(Menu::Controls)
    } else if PHOTOS.contains(p) {
        Some(Menu::Photos)
    } else if GAMES.contains(p) {
        Some(Menu::Games)
    } else {
        None
    }
}

pub fn update(touches: &[TouchPoint]) {
    let mut bits = 0;
    for &touch in touches {
        let p = point(touch);
        for (bit, _, area) in BUTTONS {
            if area.contains(p) {
                bits |= bit;
            }
        }
    }
    PRESSED.store(bits, Ordering::Relaxed);
}

pub fn pressed() -> u8 {
    PRESSED.load(Ordering::Relaxed)
}

fn button(fb: &mut FrameBuffer<'_>, area: Rectangle, text: &str, held: bool) {
    let color = if held { Rgb565::new(6, 35, 23) } else { Rgb565::new(4, 15, 19) };
    fb.fill_rect(area.top_left.x, area.top_left.y, area.size.width as i32, area.size.height as i32, color.into_storage());
    let font = MonoTextStyle::new(&FONT_10X20, Rgb565::WHITE);
    let _ = Text::with_alignment(text, area.center() + Point::new(0, 7), font, Alignment::Center).draw(fb);
}

pub fn draw(fb: &mut FrameBuffer<'_>, visible: bool) {
    button(fb, PHOTOS, "Photos", false);
    button(fb, GAMES, "Games", false);
    button(fb, CONTROLS, if visible { "Hide controls" } else { "Controls" }, false);
    if visible {
        let pressed = pressed();
        for (bit, text, area) in BUTTONS {
            button(fb, area, text, pressed & bit == bit);
        }
    }
}
