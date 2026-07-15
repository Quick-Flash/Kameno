/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Celeste's own title/pause/save-slot menus, drawn entirely through the
//! `Pico8` trait (PICO-8 font/palette) rather than the app's regular menu
//! widgets — these are Celeste's own screens, not shared framework pages.

use core::fmt::Write;

use heapless::String;

use super::renderer::Pico8Screen;
use super::{CelesteSaveSlots, PAUSE_ITEM_COUNT, Pico8, SAVE_SLOTS, TITLE_ITEM_COUNT};
use crate::plugin::SaveUiMode;

/// Title-screen START/LOAD/QUIT menu, drawn over Celeste's own title
/// screen — not part of the faithful 1:1 port (original PICO-8 Celeste has
/// no save system, and starts on jump/dash rather than a menu), so it's
/// layered on rather than touching `CelesteGame`'s own title-screen draw.
/// Sits below the game's own credits text (see `CelesteGame::draw`,
/// printed at y=64/72) with a clear gap so nothing overlaps. Picking
/// START calls `CelesteGame::confirm_start`; LOAD opens `render_save_slots`;
/// QUIT leaves Celeste for the games list — the title screen's own
/// explicit way out, replacing a left-press shortcut.
pub fn render_title_menu(screen: &mut Pico8Screen<'_>, selected: usize) {
    const ITEMS: [&str; TITLE_ITEM_COUNT] = ["START", "LOAD", "QUIT"];
    for (i, label) in ITEMS.into_iter().enumerate() {
        let y = 87 + i as i32 * 10;
        let color = if i == selected { 7 } else { 6 };
        let prefix = if i == selected { "> " } else { "  " };
        let mut line: String<12> = String::new();
        let _ = write!(line, "{prefix}{label}");
        // Fixed-width prefix keeps the centered x stable across selection
        // changes — only the label text differs per row.
        screen.print(&line, 64 - (line.len() as i32) * 2, y, color);
    }
}

/// Celeste's pause menu — a small bordered box over the still-visible
/// (frozen) game, in the game's own PICO-8 font/palette, rather than the
/// generic full-screen Tokyo-themed widgets every other game uses. Shared
/// verbatim by Celeste 2 (same layout, same three items). The caller draws
/// the current game frame first and this only paints the box on top — no
/// full-canvas clear — so the room stays visible around it.
pub fn render_pause_overlay(screen: &mut Pico8Screen<'_>, selected: usize) {
    const ITEMS: [&str; PAUSE_ITEM_COUNT] = ["RESUME", "SAVE", "QUIT"];
    const X0: i32 = 20;
    const Y0: i32 = 38;
    const X1: i32 = 108;
    const Y1: i32 = 100;

    // Reset camera so the overlay draws at absolute screen coordinates
    // (Celeste 2's scrolling levels leave a non-zero camera offset).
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
        let _ = write!(line, "{prefix}{label}");
        screen.print(&line, 64 - (line.len() as i32) * 2, y, color);
    }
}

/// Draws the save/load slot picker in Celeste's own PICO-8 font and
/// palette — genuine pixel-font text via `Pico8Screen`, not the app's
/// regular menu widgets, since this is browsing in-game Celeste progress.
/// Positioned in the same scaled/cropped game area as gameplay (the caller
/// still owns drawing the borders around it).
pub fn render_save_slots(
    screen: &mut Pico8Screen<'_>,
    mode: SaveUiMode,
    saves: &CelesteSaveSlots,
    selected: usize,
) {
    screen.rectfill(0, 0, 127, 127, 0); // black background

    let title = match mode {
        SaveUiMode::Save => "SAVE GAME",
        SaveUiMode::Load => "LOAD GAME",
    };
    // print() advances 4px/char; center within the 128px-wide native canvas.
    screen.print(title, 64 - (title.len() as i32) * 2, 6, 7);

    for i in 0..SAVE_SLOTS {
        let y = 26 + i as i32 * 26;
        if i == selected {
            screen.rectfill(4, y - 2, 123, y + 17, 1); // dark-blue highlight bar
        }
        let text_color = if i == selected { 7 } else { 6 };
        let mut line: String<28> = String::new();
        match saves.slots[i] {
            Some(cp) => {
                // Full words with a fixed separator (not squashed together
                // like "RM11 2FR") — easier to actually read on a tiny font.
                let _ = write!(
                    line,
                    "ROOM {} - {} FRUIT",
                    cp.room_number() + 1,
                    cp.fruit_count()
                );
                screen.print(&line, 6, y, text_color);
                line.clear();
                let _ = write!(
                    line,
                    "{} DEATHS - {}:{:02}",
                    cp.deaths, cp.minutes, cp.seconds
                );
                screen.print(&line, 6, y + 9, text_color);
            }
            None => {
                let _ = write!(line, "SLOT {} - EMPTY", i + 1);
                screen.print(&line, 6, y, text_color);
            }
        }
    }

    screen.print("BACK  ^V:NAV  O:OK", 4, 118, 5);
}
