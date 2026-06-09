/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use matrix_gui::prelude::*;
use multi_mono_font::ascii::{FONT_6X10, FONT_10X20};

use crate::io::RadioIOState;

pub const DISPLAY_WIDTH: i32 = 240;
pub const DISPLAY_HEIGHT: i32 = 320;

pub(crate) const TITLE_FONT: UiFont<'static> = &[&FONT_10X20];
pub(crate) const BODY_FONT: UiFont<'static> = &[&FONT_6X10];

/// Supren's color theme — "Tokyo Night" (the `bg_dark`/Storm variant): a
/// near-black navy background, muted slate-blue chrome (borders), and a
/// single soft-lavender foreground for *all* body text. Unlike a per-region
/// rainbow, real Tokyo Night spends almost the whole screen on `bg`/`fg`/
/// `comment` and reserves its blues/greens/yellows for syntax highlights —
/// so here too, every region shares the same text color, and the palette's
/// blue is reserved solely for headers (`ACCENT_TITLE`) to mark them as
/// distinct without turning the screen into a grab-bag of hues. Color choice
/// is free at render time (only pixel/region count affects cost), so this
/// doesn't trade away any of the cost work above.
pub fn supren_style() -> Style<Rgb565> {
    Style {
        background_color: TOKYO_BG,
        border_color: TOKYO_COMMENT,
        text_color: TOKYO_FG,
        border_width: 1,
        default_font: BODY_FONT,
        default_padding: Size::new(2, 2),
        corner_radius: 6,
    }
}

/// Color for the full-frame canvas clear (`back_fbuf.clear(...)`) —
/// deliberately distinct from (and, for Tokyo Night, darker than)
/// `supren_style().background_color`. Widgets clear their own regions to the
/// style's background, so a matching canvas color would make every region
/// blend into one undifferentiated field; a darker canvas instead lets each
/// widget panel stand out against the backdrop. Paired with `supren_style()`
/// so a future theme picker swaps both together.
pub fn supren_canvas_color() -> Rgb565 {
    TOKYO_BG_CANVAS
}

// Tokyo Night `bg_dark` palette (https://github.com/enkia/tokyo-night-vscode-theme).
// Deliberately small: one background, one foreground, one muted "chrome"
// color for borders/de-emphasis, and a single accent reserved for headers —
// matching how the real theme actually distributes color (mostly bg/fg, with
// brighter hues used sparingly) rather than coloring every region distinctly.
pub(crate) const TOKYO_BG: Rgb565 = rgb565!(0x16161E); // bg_dark — near-black navy
pub(crate) const TOKYO_FG: Rgb565 = rgb565!(0xC0CAF5); // foreground — soft lavender-blue
const TOKYO_COMMENT: Rgb565 = rgb565!(0x565F89); // comment — muted slate-blue chrome
const TOKYO_BLUE: Rgb565 = rgb565!(0x7AA2F7); // sole accent — headers only

// Darker than `TOKYO_BG` on purpose: this is the *canvas* color (the
// full-frame clear), while `TOKYO_BG` is the color each widget clears its
// own region to. Keeping them distinct makes widget panels read as panels —
// separated from, and sitting on top of, the surrounding canvas — instead of
// blending into one undifferentiated field.
const TOKYO_BG_CANVAS: Rgb565 = rgb565!(0x04050A); // near-black — global canvas backdrop

// All body text (names/values/counter/status) shares `supren_style`'s
// `text_color` — no per-region override — so the stats table reads as one
// unified block. Only headers get the accent, marking them as structurally
// different (a title) rather than just "a different color for variety".
pub(crate) const ACCENT_TITLE: Rgb565 = TOKYO_BLUE;

// matrix-gui regions for every widget-rendered page, grouped by the
// `pages::*` module that owns them. One enum/array across all pages is a
// matrix-gui constraint, not a choice — every page shares the same
// `WidgetStates`/`RenderState` (only one page is ever on screen at a time,
// so there's no benefit to giving each its own dirty-tracking storage, and
// matrix-gui's `Ui`/`Region` machinery is keyed on a single ID type).
// Coordinates are sized for the 240x320 panel (DISPLAY_WIDTH x
// DISPLAY_HEIGHT); MENU_OVERLAY mirrors the geometry the menu overlay used to
// compute by hand (10px padding, 30px top offset, 5 items at 16px each plus a
// 20px header).
matrix_gui::free_form_region!(
    RegionId,
    // pages::main_menu
    (MAIN_MENU_TITLE, 0, 4, 240, 24),
    // Stats table split three ways by how often each part actually changes:
    // task/core *names* are compile-time-fixed (drawn once, never redrawn —
    // same as the static "Settings"/"About" labels); their numeric *values*
    // only change when fresh `CpuStats` arrive (~1 Hz, the cpu_monitor's
    // report interval); the frame *counter* changes every frame. Putting
    // names and values in side-by-side columns also fixes alignment for
    // free — each column is laid out independently, so variable-width names
    // can no longer push the numbers out of line.
    (MAIN_MENU_NAMES, 4, 30, 104, 246),
    (MAIN_MENU_VALUES, 104, 30, 132, 246),
    // Counter/status get the same frequency-split treatment as names/values:
    // the live frame count changes every frame and stays in its own tiny
    // region, while target-fps and button-state (which only change on input
    // or settings updates) live in MAIN_MENU_STATUS so they don't drag a
    // bigger redraw along for the ride each frame.
    (MAIN_MENU_COUNTER, 4, 276, 232, 14),
    (MAIN_MENU_STATUS, 4, 286, 232, 34),
    // pages::calibration
    (CALIBRATION_TITLE, 0, 4, 240, 24),
    (CALIBRATION_BODY, 4, 40, 232, 270),
    // pages::settings
    (SETTINGS_BODY, 0, 0, 240, 320),
    // pages::about
    (ABOUT_BODY, 0, 0, 240, 320),
    // shared overlay (drawn on top of whichever page is active)
    (MENU_OVERLAY, 10, 30, 220, 100),
);

/// Display update message
#[derive(Clone, Copy)]
pub struct DisplayData<const N2: usize, const N3: usize> {
    pub counter: u32,
    pub target_fps: u16,
    pub target_frame_us: u64,
    pub io_state: RadioIOState<N2, N3>,
}
