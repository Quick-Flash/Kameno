/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Shared PICO-8 platform abstraction — the rendering primitives, math
//! helpers, system font, and standard palette every PICO-8-style game in
//! this crate (Celeste Classic, Celeste Classic 2, PicoZelda, Just One
//! Boss, Bram Blood Moon) is built on. Used to live inside `celeste/`
//! (as if celeste were a platform, not just one of five games using it) —
//! moved here so the five games' relationship to the platform is obvious
//! from the module layout rather than needing to be remembered.
//!
//! Each game's own cart data (sprite sheet, tilemap, save format, game
//! logic) stays in that game's own module — only the genuinely
//! game-agnostic platform pieces live here: the [`Pico8`] trait, the
//! [`renderer`] (`Pico8Screen`/`Pico8State`/`ScreenTarget`), [`math`]
//! (PICO-8's RNG/trig/scalar helpers), and [`data`] (the PICO-8 *system*
//! font and standard/secondary palettes — not any one game's cart
//! assets).
//!
//! The game logic calls these drawing / data / input / audio methods
//! instead of touching hardware directly. A concrete implementation
//! (software framebuffer, or direct-to-display) is plugged in by the
//! caller.

use supren_no_panic::no_panic;
pub mod data;
pub mod math;
pub mod menu;
pub mod renderer;

/// The set of PICO-8 platform calls a game's logic needs.
///
/// Every method here maps to one of the `CELESTE_P8_CALLBACK_TYPE`
/// values from the original ccleste C port (the first game built on this
/// platform) — the implementation decides *how* they become pixels /
/// sounds, the game just calls them during `update()`/`draw()`.
pub trait Pico8 {
    // ── Rendering ───────────────────────────────────────────────────────

    /// Draw an 8×8 sprite from the sprite sheet.
    /// `sprite`: index (0..255), laid out 16 per row in the 128×128 sheet.
    /// `cols`/`rows`: always 1 in Celeste Classic.
    // Mirrors PICO-8's own `spr()` signature exactly (1:1 port) — bundling
    // args into a struct would be a fine change on its own merits, but
    // would depart from that faithfulness for no functional gain here.
    #[allow(clippy::too_many_arguments)]
    fn spr(
        &mut self,
        sprite: i32,
        x: i32,
        y: i32,
        cols: i32,
        rows: i32,
        flip_x: bool,
        flip_y: bool,
    );

    /// Draw a filled rectangle (inclusive corners).
    fn rectfill(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, col: i32);

    /// Draw a filled circle.
    fn circfill(&mut self, cx: i32, cy: i32, r: i32, col: i32);

    /// Draw a filled ellipse defined by its bounding box. PICO-8's `ovalfill()`.
    #[no_panic]
    fn ovalfill(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, col: i32) {
        let _ = (x0, y0, x1, y1, col);
    }

    /// Draw an outlined circle. PICO-8's `circ()`. Default implementation
    /// uses Bresenham's midpoint algorithm via `pset` (which itself delegates
    /// to `rectfill(x,y,x,y,col)`), so any impl that provides `rectfill`
    /// gets a working `circ` for free; `Pico8Screen` overrides this with a
    /// faster cam-offset-aware version.
    #[no_panic]
    fn circ(&mut self, cx: i32, cy: i32, r: i32, col: i32) {
        if r < 0 {
            return;
        }
        if r == 0 {
            self.pset(cx, cy, col);
            return;
        }
        let mut x = r;
        let mut y = 0i32;
        let mut d = 1 - r;
        while x >= y {
            self.pset(cx + x, cy + y, col);
            self.pset(cx - x, cy + y, col);
            self.pset(cx + x, cy - y, col);
            self.pset(cx - x, cy - y, col);
            self.pset(cx + y, cy + x, col);
            self.pset(cx - y, cy + x, col);
            self.pset(cx + y, cy - x, col);
            self.pset(cx - y, cy - x, col);
            y += 1;
            if d <= 0 {
                d += 2 * y + 1;
            } else {
                x -= 1;
                d += 2 * (y - x) + 1;
            }
        }
    }

    /// Draw a single pixel.
    #[no_panic]
    fn pset(&mut self, x: i32, y: i32, col: i32) {
        self.rectfill(x, y, x, y, col);
    }

    /// Draw one pixel blended against a known underlying PICO-8 color.
    /// Default keeps compatibility with state-only renderers.
    #[no_panic]
    fn pset_blended(&mut self, x: i32, y: i32, foreground: i32, background: i32, _alpha: f32) {
        let _ = background;
        self.pset(x, y, foreground);
    }

    /// Draw a rectangle outline.
    #[no_panic]
    fn rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, col: i32) {
        self.rectfill(x0, y0, x1, y0, col);
        self.rectfill(x0, y1, x1, y1, col);
        self.rectfill(x0, y0, x0, y1, col);
        self.rectfill(x1, y0, x1, y1, col);
    }

    /// Set the clipping rectangle. All draws outside are discarded.
    #[no_panic]
    fn clip(&mut self, _x: i32, _y: i32, _w: i32, _h: i32) {}

    /// Reset the clipping rectangle to the full screen.
    #[no_panic]
    fn clip_reset(&mut self) {}

    /// Draw a sub-region of the sprite sheet to screen, optionally
    /// stretched. `sx,sy`: source pixel coords in sheet. `sw,sh`: source
    /// size. `dx,dy`: destination pixel coords on screen. `dw,dh`:
    /// destination size — pass `sw,sh` again for an unstretched 1:1 blit.
    /// `flip_x,flip_y`: mirror horizontally/vertically. Mirrors PICO-8's
    /// own `sspr()` signature exactly.
    #[allow(clippy::too_many_arguments)]
    #[no_panic]
    fn sspr(
        &mut self,
        _sx: i32,
        _sy: i32,
        _sw: i32,
        _sh: i32,
        _dx: i32,
        _dy: i32,
        _dw: i32,
        _dh: i32,
        _flip_x: bool,
        _flip_y: bool,
    ) {
    }

    /// Draw a line (Bresenham).
    fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, col: i32);

    /// Print a string in the PICO-8 font (4-px character advance).
    fn print(&mut self, text: &str, x: i32, y: i32, col: i32);

    /// Print text with an 8-neighbor outline. Default implementation keeps
    /// compatibility for renderers without a fused text path.
    #[no_panic]
    fn print_outlined(&mut self, text: &str, x: i32, y: i32, col: i32, outline_col: i32) {
        for dy in -1..=1 {
            for dx in -1..=1 {
                if dx != 0 || dy != 0 {
                    self.print(text, x + dx, y + dy, outline_col);
                }
            }
        }
        self.print(text, x, y, col);
    }

    /// Draw a region of the tile map.
    /// `mx,my`: map cell origin. `tx,ty`: screen pixel origin.
    /// `mw,mh`: region size in cells. `mask`: flag filter.
    /// Mirrors PICO-8's own `map()` signature exactly — see `spr()`.
    #[allow(clippy::too_many_arguments)]
    fn map(&mut self, mx: i32, my: i32, tx: i32, ty: i32, mw: i32, mh: i32, mask: i32);

    /// Native screen-space Y rows rendered by current target pass.
    #[no_panic]
    fn visible_y_range(&self) -> (i32, i32) {
        (0, 128)
    }

    // ── Palette ─────────────────────────────────────────────────────────

    /// Swap palette entry `a` to display as color `b`.
    fn pal(&mut self, a: i32, b: i32);

    /// Set sprite-sheet color transparency.
    #[no_panic]
    fn palt(&mut self, _color: i32, _transparent: bool) {}

    /// Reset the palette to the default 16 PICO-8 colors.
    fn pal_reset(&mut self);

    // ── Camera ──────────────────────────────────────────────────────────

    /// Set the camera offset (all subsequent draws are shifted by `-x, -y`).
    fn camera(&mut self, x: i32, y: i32);

    // ── Data ────────────────────────────────────────────────────────────

    /// Map get: return the sprite index at tile `(x, y)` in the map.
    fn mget(&self, x: i32, y: i32) -> i32;

    /// Flag get: return whether `flag` is set on `tile`.
    fn fget(&self, tile: i32, flag: i32) -> bool;

    // ── Input ───────────────────────────────────────────────────────────

    /// Return `true` if button `b` is currently held.
    /// 0=left, 1=right, 2=up, 3=down, 4=jump(O), 5=dash(X).
    fn btn(&self, b: i32) -> bool;

    // ── Audio (stubs for now) ───────────────────────────────────────────

    /// Start a music track. `track=-1` stops music. `fade` is in ms.
    fn music(&mut self, track: i32, fade: i32, mask: i32);

    /// Play a sound effect.
    fn sfx(&mut self, id: i32);
}

/// Button indices matching the PICO-8 convention.
pub mod buttons {
    pub const LEFT: i32 = 0;
    pub const RIGHT: i32 = 1;
    pub const UP: i32 = 2;
    pub const DOWN: i32 = 3;
    pub const JUMP: i32 = 4;
    pub const DASH: i32 = 5;
}
