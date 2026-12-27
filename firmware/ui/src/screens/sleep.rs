/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The last thing shown before the frame sleeps.

use crate::fonts::{BODY, TITLE};
use crate::widgets::theme;
use crate::{Canvas, Rect};

/// `game`: one is running, and ends.
pub fn draw(c: &mut Canvas<'_>, game: bool) {
    c.fill(theme::BG_BOTTOM);
    super::home::moon(c, (512, 170), 44, theme::ACCENT, theme::BG_BOTTOM);
    c.text_centered(&TITLE, Rect::new(0, 250, 1024, 60), theme::TEXT, "Going to sleep");
    c.text_centered(&BODY, Rect::new(0, 320, 1024, 44), theme::TEXT, "To wake it, tap the screen and wait a few seconds.");
    if game {
        c.text_centered(&BODY, Rect::new(0, 366, 1024, 44), theme::DANGER, "The game ends. Only what you saved in it is kept.");
    }
    c.text_centered(&BODY, Rect::new(0, 450, 1024, 44), theme::MUTED, "Tap now to stay awake.");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot() {
        let mut px = [0u16; 1024 * 600];
        draw(&mut Canvas::new(&mut px, 1024, 600), true);
        crate::snapshot::save("sleep", &px, 1024, 600);
    }
}
