/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Celeste 2's own title/save-slot menus. The pause menu is shared
//! verbatim with Celeste 1 (`crate::pico8::menu::render_pause_overlay`) —
//! same layout, same three items.

use crate::text_ext::PutField as _;
use supren_no_panic::no_panic;
use supren_render::text::PutText as _;

use heapless::String;

use super::Celeste2SaveSlots;
use crate::celeste::TITLE_ITEM_COUNT;
use crate::pico8::Pico8;
use crate::pico8::renderer::Pico8Screen;
use crate::plugin::SaveUiMode;

/// Same as `celeste::menu::render_title_menu` but positioned below
/// Celeste 2's credits (which end at y≈107). Celeste 1's credits are
/// higher, so its menu sits higher too.
///
/// Deliberately does *not* reset the palette before drawing: Celeste 2's
/// own title draw (`Celeste2Game::draw_title`) applies a `pal()` remap
/// while `titlescreen_flash` is counting down (the flash-then-fade-to-
/// black on pressing start) and leaves it in place when it returns. Not
/// resetting here lets this menu's text ride that same remap, so START/
/// LOAD/QUIT fade out with the logo instead of sitting there at full
/// brightness while everything else dims. Outside a flash, `draw()`
/// already reset the palette to identity at the top of the frame, so
/// this is a no-op then and colors draw as specified below either way.
#[no_panic]
pub fn render_title_menu_c2(screen: &mut Pico8Screen<'_>, selected: usize) {
    screen.camera(0, 0);
    const ITEMS: [&str; TITLE_ITEM_COUNT] = ["START", "LOAD", "QUIT"];
    for (i, label) in ITEMS.into_iter().enumerate() {
        let y = 101 + i as i32 * 9;
        let color = if i == selected { 7 } else { 6 };
        let prefix = if i == selected { "> " } else { "  " };
        let mut line: String<12> = String::new();
        line.field(prefix).field(label);
        screen.print(&line, 64 - (line.len() as i32) * 2, y, color);
    }
}

/// Save/load slot picker for Celeste 2 — same layout as Celeste 1's but
/// shows level number and berry count instead of room/fruit.
#[no_panic]
pub fn render_save_slots_c2(
    screen: &mut Pico8Screen<'_>,
    mode: SaveUiMode,
    saves: &Celeste2SaveSlots,
    selected: usize,
) {
    let c2_slots = super::save::SAVE_SLOTS;
    screen.rectfill(0, 0, 127, 127, 0);

    let title = match mode {
        SaveUiMode::Save => "SAVE GAME",
        SaveUiMode::Load => "LOAD GAME",
    };
    screen.print(title, 64 - (title.len() as i32) * 2, 6, 7);

    for (i, slot) in saves.slots.iter().take(c2_slots).enumerate() {
        let y = 26 + i as i32 * 26;
        if i == selected {
            screen.rectfill(4, y - 2, 123, y + 17, 1);
        }
        let text_color = if i == selected { 7 } else { 6 };
        let mut line: String<28> = String::new();
        match *slot {
            Some(cp) => {
                line.put("LV ")
                    .field(cp.level_number())
                    .put(" - ")
                    .field(cp.berry_count())
                    .put(" BERRY");
                screen.print(&line, 6, y, text_color);
                line.clear();
                line.field(cp.death_count)
                    .put(" DEATHS - ")
                    .field(cp.minutes)
                    .put(":")
                    .put_u32_zero_padded((cp.seconds) as u32, 2);
                screen.print(&line, 6, y + 9, text_color);
            }
            None => {
                line.put("SLOT ").field(i + 1).put(" - EMPTY");
                screen.print(&line, 6, y, text_color);
            }
        }
    }

    screen.print("BACK  ^V:NAV  O:OK", 4, 118, 5);
}
