/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! TIC-80 platform abstraction — the game logic calls these drawing /
//! data / input / palette methods instead of touching hardware
//! directly. A concrete implementation (writing straight into an
//! RGB444 destination) is plugged in by the caller. Modeled directly on
//! `crate::pico8::Pico8` — same "just what the game actually calls"
//! philosophy, adapted to TIC-80's (different) real API shapes.
//!
//! Deliberately excluded, with reasons (see the port plan's Fidelity
//! Rules / Architecture Mapping):
//! - `camera()`: `balmung.lua` never calls the TIC-80 builtin — it does
//!   its own manual camera-offset subtraction in `sprc`/`spr45c`
//!   wrapper functions (`x-camera.x, y-camera.y`) before ever reaching
//!   `spr`/`map`. So screen coordinates passed to this trait's `spr`/
//!   `map` are already final — no camera state belongs here.
//! - `map()`'s animated-tile remap callback: baked directly into the
//!   concrete implementation (using `set_frame`'s counter) rather than
//!   a generic closure parameter — the remap logic itself
//!   (`animtiles`-based cycling) is small and fully static.
//! - `pmem` (persistent/save memory): save data is its own struct
//!   (`BalmungSaveData`, phase 8), not a platform-rendering primitive.
//! - `textri` (textured triangle): stubbed as a no-op default — used
//!   exactly twice in the source, both for one cosmetic vignette
//!   effect; safe to land in a later polish pass.

/// The set of TIC-80 platform calls the game logic needs.
use supren_no_panic::no_panic;
pub trait Tic80 {
    // ── Rendering ───────────────────────────────────────────────────────

    /// Draw a `w`×`h` grid of contiguous 8×8 sprites starting at `id`
    /// (id, id+1, ... per row; each row `+16`). `colorkey` is the single
    /// palette index treated as transparent, or `-1` for none (every
    /// index opaque). `scale` is an integer nearest-neighbor upscale.
    /// `flip`: 0=none, 1=horizontal, 2=vertical, 3=both. `rotate`: 0-3,
    /// quarter turns clockwise, applied after flip — mirrors TIC-80's
    /// own `spr()` signature exactly (1:1 port, see `Pico8::spr`'s doc
    /// comment for why bundling args into a struct isn't done here).
    #[allow(clippy::too_many_arguments)]
    fn spr(
        &mut self,
        id: i32,
        x: i32,
        y: i32,
        colorkey: i32,
        scale: i32,
        flip: i32,
        rotate: i32,
        w: i32,
        h: i32,
    );

    /// Draw a `w`×`h`-tile region of the map starting at map cell
    /// `(x, y)`, to screen position `(sx, sy)`, `scale`× upscaled.
    /// `colorkey` as in `spr`. Animated tiles (see `data::ANIM_TILES`)
    /// cycle using the frame counter set by `set_frame`. Mirrors
    /// TIC-80's own `map()` signature (minus the `remap` callback —
    /// see the module doc comment).
    #[allow(clippy::too_many_arguments)]
    fn map(&mut self, x: i32, y: i32, w: i32, h: i32, sx: i32, sy: i32, colorkey: i32, scale: i32);

    /// Advances the frame counter `map`'s animated-tile cycling reads.
    /// Call once per frame before drawing (matches `balmung.lua`'s
    /// global `t`, incremented once per `TIC()` call).
    fn set_frame(&mut self, frame: u64);

    /// Native screen-space Y rows rendered by current strip target.
    #[no_panic]
    fn visible_y_range(&self) -> (i32, i32) {
        (0, super::renderer::VISIBLE_H)
    }

    /// Clear the whole screen to `color`.
    fn cls(&mut self, color: i32);

    /// Set a single pixel.
    fn pix(&mut self, x: i32, y: i32, color: i32);

    /// Draw a filled rectangle, `(x, y)` top-left, `w`×`h` size.
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: i32);

    /// Draw a rectangle outline, `(x, y)` top-left, `w`×`h` size.
    fn rectb(&mut self, x: i32, y: i32, w: i32, h: i32, color: i32);

    /// Draw a filled circle, `(x, y)` center, `r` radius.
    fn circ(&mut self, x: i32, y: i32, r: i32, color: i32);

    /// Draw a circle outline, `(x, y)` center, `r` radius.
    fn circb(&mut self, x: i32, y: i32, r: i32, color: i32);

    /// Draw a line (Bresenham).
    fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: i32);

    /// Draw a textured triangle. No-op stub — see the module doc
    /// comment for why this is deferred rather than implemented now.
    #[allow(clippy::too_many_arguments)]
    #[no_panic]
    fn textri(
        &mut self,
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
        x3: i32,
        y3: i32,
        u1: i32,
        v1: i32,
        u2: i32,
        v2: i32,
        u3: i32,
        v3: i32,
        use_map: bool,
        colorkey: i32,
    ) {
        let _ = (
            x1, y1, x2, y2, x3, y3, u1, v1, u2, v2, u3, v3, use_map, colorkey,
        );
    }

    /// Print `text` in the built-in font at `(x, y)` in `color`.
    /// `fixed`: fixed-width (8px/char) instead of proportional.
    /// `scale`: integer upscale. `small_font`: use the small variant.
    /// Returns the printed text's pixel width (used by callers to
    /// right-align or center text — e.g. `balmung.lua:3069`'s
    /// off-screen measuring call).
    #[allow(clippy::too_many_arguments)]
    fn print(
        &mut self,
        text: &str,
        x: i32,
        y: i32,
        color: i32,
        fixed: bool,
        scale: i32,
        small_font: bool,
    ) -> i32;

    // ── Data ────────────────────────────────────────────────────────────

    /// Map get: the tile (sprite-bank-0 id) at map cell `(x, y)`.
    fn mget(&self, x: i32, y: i32) -> i32;

    /// Map set: overwrite the tile at map cell `(x, y)`. The map is
    /// mutable at runtime (grass cutting, gate opening, despawn tile
    /// restore) — unlike Celeste's presumably-static map, so this is a
    /// real primitive here, not just a data accessor.
    fn mset(&mut self, x: i32, y: i32, tile: u8);

    // ── Palette ─────────────────────────────────────────────────────────

    /// Read a byte of palette memory. `addr` is the real TIC-80 address
    /// (`0x3fc0..0x3fc0+48`, 3 bytes/color × 16 colors) — scoped to just
    /// that range (the only memory this game's `peek`/`poke` calls ever
    /// touch, both only for `PaletteAdjust`/`Grayscale`'s day-night and
    /// curse effects). Out-of-range addresses return 0.
    fn peek(&self, addr: i32) -> u8;

    /// Write a byte of palette memory — see `peek`.
    fn poke(&mut self, addr: i32, val: u8);

    // ── Input ───────────────────────────────────────────────────────────

    /// Whether button `b` is currently held. TIC-80 indices: 0=up,
    /// 1=down, 2=left, 3=right, 4=A, 5=B, 6=X (unused by this game),
    /// 7=Y.
    fn btn(&self, b: i32) -> bool;

    /// Whether button `b` was *just* pressed this frame (rising edge).
    fn btnp(&self, b: i32) -> bool;

    // ── Audio (stubs — no backend, see every other game in this project) ──

    #[no_panic]
    fn music(&mut self, track: i32) {
        let _ = track;
    }

    #[no_panic]
    fn sfx(&mut self, id: i32) {
        let _ = id;
    }
}
