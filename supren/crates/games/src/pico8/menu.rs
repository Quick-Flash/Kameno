/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A pause overlay shared by every PICO-8-style game that wants one drawn
//! through the `Pico8` trait (PICO-8 font/palette) rather than the app's
//! regular menu widgets — Celeste Classic and Celeste Classic 2 both use
//! this verbatim (same layout, same three items).

use crate::text_ext::PutField as _;
use supren_no_panic::no_panic;

use heapless::String;

use super::Pico8;
use super::renderer::Pico8Screen;

/// A small bordered pause box over the still-visible (frozen) game, in
/// PICO-8 font/palette. The caller draws the current game frame first and
/// this only paints the box on top — no full-canvas clear — so the room
/// stays visible around it.
#[no_panic]
pub fn render_pause_overlay(screen: &mut Pico8Screen<'_>, selected: usize) {
    const ITEMS: [&str; 3] = ["RESUME", "SAVE", "QUIT"];
    const X0: i32 = 20;
    const Y0: i32 = 38;
    const X1: i32 = 108;
    const Y1: i32 = 100;

    // Reset camera so the overlay draws at absolute screen coordinates
    // (scrolling levels leave a non-zero camera offset).
    screen.camera(0, 0);
    screen.pal_reset();
    screen.rectfill(X0, Y0, X1, Y1, 7); // white border
    screen.rectfill(X0 + 1, Y0 + 1, X1 - 1, Y1 - 1, 0); // black interior

    let title = "PAUSED";
    screen.print(title, 64 - (title.len() as i32) * 2, Y0 + 4, 7);

    for (i, label) in ITEMS.into_iter().enumerate() {
        let y = Y0 + 16 + i as i32 * 10;
        let color = if i == selected { 7 } else { 6 };
        let prefix = if i == selected { "> " } else { "  " };
        let mut line: String<12> = String::new();
        line.field(prefix).field(label);
        screen.print(&line, 64 - (line.len() as i32) * 2, y, color);
    }
}
