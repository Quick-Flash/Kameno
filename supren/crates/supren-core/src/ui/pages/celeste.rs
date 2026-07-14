/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Celeste Classic gameplay page — the game draws straight into the
//! 240×320 display's own framebuffer at 2× scale, with black borders drawn
//! around it here.
//!
//! 128×128 doesn't map cleanly onto a 240×320 panel: 1× wastes most of the
//! screen, and 2× (256×256) is 16px too wide to fit at all. Rather than a
//! non-integer scale (uneven pixel widths) or a non-uniform stretch (visibly
//! distorts jump arcs and hitboxes in a precision platformer), we keep clean
//! 2× nearest-neighbor scaling and crop 4 native px off the left and right
//! edges (~3% each side — collision still simulates the full 128 columns,
//! only the display is narrower) so the scaled width lands exactly on 240.
//! The full 128 rows stay visible, letterboxed top and bottom.
//!
//! There's no separate 128×128 pixel buffer or blit pass: `supren_games`'s
//! `Pico8Screen` writes final RGB565 bytes directly into a
//! [`supren_games::celeste::renderer::ScreenTarget`] built by
//! [`game_screen_target`] here, wrapping a sub-region of the display's own
//! framebuffer bytes ([`RawPixelBytes`]).

use crate::ui::pages::game_theme::fill;
use core::fmt::Write;
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use lcd_async::raw_framebuf::{RawBufferBackendMut, RawFrameBuf};
use matrix_gui::prelude::*;
use supren_games::Celeste2SaveSlots;
use supren_games::celeste::renderer::{Pico8Screen, ScreenTarget};
use supren_games::celeste::{CelesteSaveSlots, Pico8, SAVE_SLOTS};

/// Native PICO-8 framebuffer size.
const PICO8_W: i32 = 128;
const PICO8_H: i32 = 128;
/// Nearest-neighbor upscale factor.
const SCALE: i32 = 2;
/// Native px cropped off *each* of the left/right edges so `SCALED_W` lands
/// exactly on `DISPLAY_W` (128 - 2*4 = 120; 120*2 = 240).
const CROP_X: i32 = 4;

const DISPLAY_W: i32 = 240;
const DISPLAY_H: i32 = 320;
const SCALED_W: i32 = (PICO8_W - 2 * CROP_X) * SCALE;
pub(crate) const SCALED_H: i32 = PICO8_H * SCALE;
const OX: i32 = (DISPLAY_W - SCALED_W) / 2; // 0 — SCALED_W already fills the width
pub(crate) const OY: i32 = (DISPLAY_H - SCALED_H) / 2; // 32

/// Draws the black borders around the 2×-scaled game area.
///
/// The borders are static, so this should only be called once per back
/// buffer after switching into this page (redrawing every frame would waste
/// CPU on a real-time page that already redraws its game area every single
/// tick — see the caller in `renderer.rs`, which shrinks the dirty-row range
/// to just `OY..OY + SCALED_H` once borders no longer need to be
/// (re)transmitted).
pub fn render_borders<D>(ui: &mut Ui<'_, D, Rgb565>)
where
    D: DrawTarget<Color = Rgb565>,
{
    // Top
    ui.draw(
        &Rectangle::new(Point::zero(), Size::new(DISPLAY_W as u32, OY as u32))
            .into_styled(fill(Rgb565::BLACK)),
    )
    .ok();
    // Bottom
    ui.draw(
        &Rectangle::new(
            Point::new(0, OY + SCALED_H),
            Size::new(DISPLAY_W as u32, (DISPLAY_H - OY - SCALED_H) as u32),
        )
        .into_styled(fill(Rgb565::BLACK)),
    )
    .ok();
    // Left (zero-width at the current scale/crop, kept for robustness if
    // the constants above ever change)
    ui.draw(
        &Rectangle::new(Point::new(0, OY), Size::new(OX as u32, SCALED_H as u32))
            .into_styled(fill(Rgb565::BLACK)),
    )
    .ok();
    // Right
    ui.draw(
        &Rectangle::new(
            Point::new(OX + SCALED_W, OY),
            Size::new((DISPLAY_W - OX - SCALED_W) as u32, SCALED_H as u32),
        )
        .into_styled(fill(Rgb565::BLACK)),
    )
    .ok();
}

/// Builds a [`ScreenTarget`] that draws the 2×-scaled, cropped Celeste view
/// straight into `raw`'s RGB565 bytes, positioned at `(OX, OY)`.
pub(crate) fn game_screen_target<D: RawPixelBytes>(raw: &mut D) -> ScreenTarget<'_> {
    let stride_px = raw.width_px();
    ScreenTarget {
        buf: raw.as_mut_rgb565_bytes(),
        stride_px,
        origin_x: OX,
        origin_y: OY,
        scale: SCALE,
        crop_x: CROP_X,
    }
}

/// Bridges from the generic `embedded_graphics::DrawTarget` that `renderer.rs`
/// draws everything else through, to the raw RGB565 bytes Celeste's
/// `Pico8Screen` writes into directly. `render()`'s `D` is always a
/// `RawFrameBuf` in practice (the two real call sites in `display.rs` build
/// nothing else) — this trait just makes that capability nameable without
/// requiring `render()` to give up its generic `DrawTarget` bound.
pub trait RawPixelBytes {
    fn as_mut_rgb565_bytes(&mut self) -> &mut [u8];
    fn width_px(&self) -> usize;
}

impl<BUF: RawBufferBackendMut> RawPixelBytes for RawFrameBuf<Rgb565, BUF> {
    fn as_mut_rgb565_bytes(&mut self) -> &mut [u8] {
        self.as_mut_bytes()
    }

    fn width_px(&self) -> usize {
        self.width()
    }
}

/// Which save-slot flow the picker overlay (see `render_save_slots`) is
/// showing — reached from the pause menu (Save) or Celeste's own title
/// screen (Load, via `render_title_menu`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SaveUiMode {
    Save,
    Load,
}

/// Row indices into `render_title_menu`'s three items.
pub const TITLE_ITEM_START: usize = 0;
pub const TITLE_ITEM_LOAD: usize = 1;
pub const TITLE_ITEM_QUIT: usize = 2;
pub const TITLE_ITEM_COUNT: usize = 3;

/// Title-screen START/LOAD/QUIT menu, drawn over Celeste's own title
/// screen — not part of the faithful 1:1 port (original PICO-8 Celeste has
/// no save system, and starts on jump/dash rather than a menu), so it's
/// layered on from here rather than touching `CelesteGame`'s own
/// title-screen draw. Sits below the game's own credits text (see
/// `CelesteGame::draw`, printed at y=64/72) with a clear gap so nothing
/// overlaps. Picking START calls `CelesteGame::confirm_start`; LOAD opens
/// `render_save_slots`; QUIT leaves Celeste for the games list — the
/// title screen's own explicit way out, replacing a left-press shortcut.
pub fn render_title_menu(screen: &mut Pico8Screen<'_>, selected: usize) {
    const ITEMS: [&str; TITLE_ITEM_COUNT] = ["START", "LOAD", "QUIT"];
    for (i, label) in ITEMS.into_iter().enumerate() {
        let y = 87 + i as i32 * 10;
        let color = if i == selected { 7 } else { 6 };
        let prefix = if i == selected { "> " } else { "  " };
        let mut line: heapless::String<12> = heapless::String::new();
        let _ = write!(line, "{prefix}{label}");
        // Fixed-width prefix keeps the centered x stable across selection
        // changes — only the label text differs per row.
        screen.print(&line, 64 - (line.len() as i32) * 2, y, color);
    }
}

/// Same as [`render_title_menu`] but positioned below Celeste 2's credits
/// (which end at y≈107). Celeste 1's credits are higher, so its menu sits
/// higher too.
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
pub fn render_title_menu_c2(screen: &mut Pico8Screen<'_>, selected: usize) {
    screen.camera(0, 0);
    const ITEMS: [&str; TITLE_ITEM_COUNT] = ["START", "LOAD", "QUIT"];
    for (i, label) in ITEMS.into_iter().enumerate() {
        let y = 101 + i as i32 * 9;
        let color = if i == selected { 7 } else { 6 };
        let prefix = if i == selected { "> " } else { "  " };
        let mut line: heapless::String<12> = heapless::String::new();
        let _ = write!(line, "{prefix}{label}");
        screen.print(&line, 64 - (line.len() as i32) * 2, y, color);
    }
}

/// Row indices into `render_pause_overlay`'s three items.
pub const PAUSE_ITEM_RESUME: usize = 0;
pub const PAUSE_ITEM_SAVE: usize = 1;
pub const PAUSE_ITEM_QUIT: usize = 2;
pub const PAUSE_ITEM_COUNT: usize = 3;

/// Celeste's pause menu — a small bordered box over the still-visible
/// (frozen) game, in the game's own PICO-8 font/palette, rather than
/// `game_pause`'s generic full-screen Tokyo-themed widgets every other game
/// uses. The caller draws the current game frame first (see `renderer.rs`'s
/// raw draw pass) and this only paints the box on top — no full-canvas
/// clear — so the room stays visible around it.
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
        let mut line: heapless::String<12> = heapless::String::new();
        let _ = write!(line, "{prefix}{label}");
        screen.print(&line, 64 - (line.len() as i32) * 2, y, color);
    }
}

/// Draws the save/load slot picker in Celeste's own PICO-8 font and
/// palette — genuine pixel-font text via `Pico8Screen`, not the app's
/// regular menu widgets, since this is browsing in-game Celeste progress.
/// Positioned in the same scaled/cropped game area as gameplay (the caller
/// still owns drawing the borders around it, via `render_borders`).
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
        let mut line: heapless::String<28> = heapless::String::new();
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

/// Save/load slot picker for Celeste 2 — same layout as Celeste 1's but
/// shows level number and berry count instead of room/fruit.
pub fn render_save_slots_c2(
    screen: &mut Pico8Screen<'_>,
    mode: SaveUiMode,
    saves: &Celeste2SaveSlots,
    selected: usize,
) {
    let c2_slots = supren_games::celeste2::save::SAVE_SLOTS;
    screen.rectfill(0, 0, 127, 127, 0);

    let title = match mode {
        SaveUiMode::Save => "SAVE GAME",
        SaveUiMode::Load => "LOAD GAME",
    };
    screen.print(title, 64 - (title.len() as i32) * 2, 6, 7);

    for i in 0..c2_slots {
        let y = 26 + i as i32 * 26;
        if i == selected {
            screen.rectfill(4, y - 2, 123, y + 17, 1);
        }
        let text_color = if i == selected { 7 } else { 6 };
        let mut line: heapless::String<28> = heapless::String::new();
        match saves.slots[i] {
            Some(cp) => {
                let _ = write!(
                    line,
                    "LV {} - {} BERRY",
                    cp.level_number(),
                    cp.berry_count()
                );
                screen.print(&line, 6, y, text_color);
                line.clear();
                let _ = write!(
                    line,
                    "{} DEATHS - {}:{:02}",
                    cp.death_count, cp.minutes, cp.seconds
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
