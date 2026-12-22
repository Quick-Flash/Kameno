/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::sync::atomic::{AtomicU16, Ordering};

use frame_ui::Canvas;
use frame_ui::screens::gamepad;
use platform::board::TouchPoint;

pub use gamepad::{Menu, Show};

static PRESSED: AtomicU16 = AtomicU16::new(0);

pub fn menu(touch: TouchPoint) -> Option<Menu> {
    gamepad::menu(i32::from(touch.x), i32::from(touch.y))
}

pub fn update(touches: &[TouchPoint], shoulders: bool) {
    let bits = gamepad::pressed_with_shoulders(
        touches.iter().map(|p| (i32::from(p.x), i32::from(p.y))),
        shoulders,
    );
    PRESSED.store(bits, Ordering::Relaxed);
}

pub fn pressed() -> u8 {
    PRESSED.load(Ordering::Relaxed) as u8
}

pub fn pressed_with_shoulders() -> u16 {
    PRESSED.load(Ordering::Relaxed)
}

pub fn draw(canvas: &mut Canvas<'_>, show: Show, held: u16, shoulders: bool) {
    gamepad::draw_with_shoulders(canvas, show, held, shoulders);
}
