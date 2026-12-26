/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::sync::atomic::{AtomicU16, Ordering};

use frame_ui::Canvas;
use frame_ui::screens::gamepad;
use platform::board::TouchPoint;

pub use gamepad::{Layout, Menu, Show};

static PRESSED: AtomicU16 = AtomicU16::new(0);

pub fn menu(touch: TouchPoint) -> Option<Menu> {
    gamepad::menu(i32::from(touch.x), i32::from(touch.y))
}

pub fn update(touches: &[TouchPoint], layout: Layout) {
    let bits = gamepad::pressed_with(
        touches.iter().map(|p| (i32::from(p.x), i32::from(p.y))),
        layout,
    );
    PRESSED.store(bits, Ordering::Relaxed);
}

pub fn pressed() -> u8 {
    PRESSED.load(Ordering::Relaxed) as u8
}

pub fn held() -> u16 {
    PRESSED.load(Ordering::Relaxed)
}

pub fn draw(canvas: &mut Canvas<'_>, show: Show, held: u16, layout: Layout) {
    gamepad::draw_with(canvas, show, held, layout);
}
