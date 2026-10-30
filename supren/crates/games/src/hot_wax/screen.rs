/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Hot Wax's own private PICO-8 screen — NOT the shared
//! `crate::pico8::renderer::Pico8Screen`. See `HOT_WAX_PORT_PLAN.md`'s
//! "why it must be private" note: Hot Wax reads back pixels it already
//! drew this frame (`draw_fire`'s `light_up`, `boom_fx`, `init_circles`'s
//! `pget`, the restart `memcpy` glitch), which the shared renderer's
//! fused-straight-into-scaled-RGB444 design cannot support, and that
//! renderer is shared by nine other, already pixel-tested games not
//! worth touching for this one game's needs.
//!
//! Instead: a private 128×128 4bpp [`IndexedFb`], byte-packed exactly
//! like real PICO-8 screen/gfx memory (low nibble = left pixel — see
//! [`IndexedFb`]'s own doc comment for how that was confirmed). The whole
//! native frame is rendered into it once per game frame; only the final
//! [`blit_to_rows`] needs to know about display scale, letterboxing, or
//! strips. Every drawing primitive here is a plain bounds-checked write
//! against the fixed 128×128 grid — no strip-clipping, which makes these
//! closer to the original Lua than the shared renderer's strip-optimized
//! primitives would have been anyway.
//!
//! This does not implement `crate::pico8::Pico8` — that trait's signature
//! is shaped for games that only need draw calls; Hot Wax also needs
//! `sget`/`pget`/`mset`/`fset`/`fillp`/`peek`/`poke`/`memcpy`/a separate
//! display-palette layer, none of which the shared trait declares (no
//! other game needs them). A bespoke inherent API costs nothing here
//! since Hot Wax's own hand-ported game code is the only caller.

use crate::pico8::data::{PALETTE_RGB444, PALETTE_RGB444_DARK};
use supren_no_panic::no_panic;
use supren_render::PixelRow;

/// Native PICO-8 canvas size — matches `crate::pico8::renderer::{NATIVE_W,
/// NATIVE_H}`, not re-exported from there since this module intentionally
/// doesn't depend on that one.
pub const W: i32 = 128;
pub const H: i32 = 128;
const ROW_BYTES: usize = (W / 2) as usize;
const FB_BYTES: usize = ROW_BYTES * H as usize;

// ── IndexedFb ────────────────────────────────────────────────────────

/// Private 128×128 4bpp framebuffer, packed exactly like real PICO-8
/// screen memory (`0x6000..0x8000`) and gfx memory: 64 bytes per row, low
/// nibble = the pixel at the lower (left) X coordinate. Confirmed against
/// the source rather than assumed — `hot_wax.p8:1913`'s lighting tables
/// build `LIGHT0[i] = (i&0xf0) + LIT[i%16]` (replace the pixel selected by
/// the *low* nibble, `i%16`, keep the high nibble) and `LIGHT1[i] =
/// LIT[i\16]*16 + (i&0x0f)` (replace the *high*-nibble pixel, `i\16`,
/// keep the low one). Since `i%16` reads as "left pixel" in every other
/// PICO-8 packing convention in this crate, low-nibble-left is what makes
/// those two formulas make sense as a pair.
#[derive(Clone)]
pub struct IndexedFb {
    px: [u8; FB_BYTES],
}

impl IndexedFb {
    #[no_panic]
    pub const fn new() -> Self {
        Self { px: [0; FB_BYTES] }
    }

    /// Caller supplies aligned, writable, exclusively owned storage.
    #[no_panic]
    pub(super) unsafe fn init(destination: *mut Self) {
        // SAFETY: IndexedFb contains only u8 pixels; all-zero bytes are valid.
        unsafe { destination.write_bytes(0, 1) };
    }

    /// `pget(x, y)` — raw index, ignoring camera. 0 out of bounds, matching
    /// real PICO-8.
    #[inline]
    #[no_panic]
    pub fn get(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= W || y >= H {
            return 0;
        }
        let byte = self.px[y as usize * ROW_BYTES + x as usize / 2];
        if x & 1 == 0 { byte & 0x0f } else { byte >> 4 }
    }

    /// `pset(x, y, v)`-level write — raw index, no palette lookup (callers
    /// apply the draw palette before calling this). No-op out of bounds.
    #[inline]
    #[no_panic]
    pub fn set(&mut self, x: i32, y: i32, v: u8) {
        if x < 0 || y < 0 || x >= W || y >= H {
            return;
        }
        let idx = y as usize * ROW_BYTES + x as usize / 2;
        let v = v & 0x0f;
        if x & 1 == 0 {
            self.px[idx] = (self.px[idx] & 0xf0) | v;
        } else {
            self.px[idx] = (self.px[idx] & 0x0f) | (v << 4);
        }
    }

    /// `peek(0x6000 + addr)`.
    #[no_panic]
    pub fn peek(&self, addr: usize) -> u8 {
        self.px.get(addr).copied().unwrap_or(0)
    }

    /// `poke(0x6000 + addr, val)`.
    #[no_panic]
    pub fn poke(&mut self, addr: usize, val: u8) {
        if let Some(b) = self.px.get_mut(addr) {
            *b = val;
        }
    }

    /// `memcpy(0x6000 + dest, 0x6000 + src, len)` — the restart glitch
    /// copies within this same buffer, so this uses `copy_within`
    /// (memmove semantics) rather than assuming non-overlap. Addresses
    /// and length are clamped to the buffer, matching PICO-8's own
    /// silent-clamp-at-memory-edges behavior rather than panicking.
    #[no_panic]
    pub fn memcpy(&mut self, dest: usize, src: usize, len: usize) {
        let src_end = src.saturating_add(len).min(FB_BYTES);
        let dest_end = dest.saturating_add(len).min(FB_BYTES);
        let len = len
            .min(src_end.saturating_sub(src))
            .min(dest_end.saturating_sub(dest));
        if len == 0 || src >= FB_BYTES || dest >= FB_BYTES {
            return;
        }
        self.px.copy_within(src..src + len, dest);
    }

    /// `cls(c)` — clear the whole canvas to color `c`&0xf, packed into
    /// both nibbles of every byte. Ignores camera/clip, like real PICO-8.
    #[no_panic]
    pub fn cls(&mut self, c: u8) {
        let c = c & 0x0f;
        self.px.fill(c | (c << 4));
    }

    /// Overlay non-transparent indexed pixels from another native frame.
    /// Used for cached map layers that sit below current-frame UI drawing.
    #[no_panic]
    pub fn overlay_transparent(&mut self, src: &Self, transparent: u8) {
        let transparent = transparent & 0x0f;
        for (dst, &src) in self.px.iter_mut().zip(src.px.iter()) {
            let lo = src & 0x0f;
            let hi = src >> 4;
            let mut value = *dst;
            if lo != transparent {
                value = (value & 0xf0) | lo;
            }
            if hi != transparent {
                value = (value & 0x0f) | (hi << 4);
            }
            *dst = value;
        }
    }
}

impl Default for IndexedFb {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

/// `sget(x, y)` reads the (static, never mutated at runtime) sprite
/// sheet — same packing as [`IndexedFb`], different backing storage.
#[inline]
#[no_panic]
pub fn sget(gfx: &[u8; 8192], x: i32, y: i32) -> u8 {
    if x < 0 || y < 0 || x >= W || y >= H {
        return 0;
    }
    let byte = gfx[y as usize * ROW_BYTES + x as usize / 2];
    if x & 1 == 0 { byte & 0x0f } else { byte >> 4 }
}

// ── MapRam / SpriteFlagsRam ─────────────────────────────────────────

/// Mutable map memory, rows 0–31 — Hot Wax's live board (`bset`/`bget`)
/// and connected-group ids (`gset`/`gget`) both live here as ordinary map
/// cells, not in a Lua table (see the port plan's "board storage" note).
/// Seeded from [`super::data::MAP_ROM`] at session start.
#[derive(Clone)]
pub struct MapRam {
    cells: [u8; 128 * 32],
}

impl MapRam {
    #[no_panic]
    pub fn from_rom(rom: &[u8; 4096]) -> Self {
        Self { cells: *rom }
    }

    /// Caller supplies aligned, writable, exclusively owned storage.
    #[no_panic]
    pub(super) unsafe fn init(destination: *mut Self, rom: &[u8; 4096]) {
        // SAFETY: cells is entire map; copy initializes every byte in place.
        unsafe {
            core::ptr::addr_of_mut!((*destination).cells)
                .cast::<u8>()
                .copy_from_nonoverlapping(rom.as_ptr(), rom.len());
        }
    }

    #[inline]
    #[no_panic]
    pub fn mget(&self, x: i32, y: i32) -> i32 {
        if x < 0 || y < 0 || x >= 128 || y >= 32 {
            return 0;
        }
        self.cells[y as usize * 128 + x as usize] as i32
    }

    #[inline]
    #[no_panic]
    pub fn mset(&mut self, x: i32, y: i32, v: i32) {
        if x < 0 || y < 0 || x >= 128 || y >= 32 {
            return;
        }
        self.cells[y as usize * 128 + x as usize] = v as u8;
    }

    /// `bget(x, y) = mget(x, y+12)` — the live board, `hot_wax.p8:1904`.
    #[inline]
    #[no_panic]
    pub fn bget(&self, x: i32, y: i32) -> i32 {
        self.mget(x, y + 12)
    }

    /// `bset(x, y, v) = mset(x, y+12, v)` — `hot_wax.p8:1907`.
    #[inline]
    #[no_panic]
    pub fn bset(&mut self, x: i32, y: i32, v: i32) {
        self.mset(x, y + 12, v);
    }

    /// `gget(x, y) = mget(x+16, y+12)` — connected-group ids,
    /// `hot_wax.p8:1931`.
    #[inline]
    #[no_panic]
    pub fn gget(&self, x: i32, y: i32) -> i32 {
        self.mget(x + 16, y + 12)
    }

    /// `gset(x, y, v) = mset(x+16, y+12, v)` — `hot_wax.p8:1935`.
    #[inline]
    #[no_panic]
    pub fn gset(&mut self, x: i32, y: i32, v: i32) {
        self.mset(x + 16, y + 12, v);
    }
}

/// Mutable sprite-flag memory (`fget`/`fset`), 256 bytes, one per sprite
/// id. Seeded from [`super::data::SPRITE_FLAGS`]; `init_pieces` mutates a
/// handful of entries at startup (`hot_wax.p8:2081`), so like `MapRam`
/// this is RAM seeded from ROM, not a read-only asset.
#[derive(Clone)]
pub struct SpriteFlagsRam {
    bytes: [u8; 256],
}

impl SpriteFlagsRam {
    #[no_panic]
    pub fn from_rom(rom: &[u8; 256]) -> Self {
        Self { bytes: *rom }
    }

    #[inline]
    #[no_panic]
    pub fn fget_raw(&self, tile: i32) -> u8 {
        usize::try_from(tile)
            .ok()
            .and_then(|tile| self.bytes.get(tile))
            .copied()
            .unwrap_or(0)
    }

    #[inline]
    #[no_panic]
    pub fn fget(&self, tile: i32, flag: i32) -> bool {
        self.fget_raw(tile) & (1 << flag) != 0
    }

    /// `fset(n, val)` two-argument form — replaces the whole flag byte
    /// (the only form `init_pieces` uses).
    #[inline]
    #[no_panic]
    pub fn fset(&mut self, tile: i32, val: u8) {
        if (0..256).contains(&tile) {
            self.bytes[tile as usize] = val;
        }
    }
}

// ── HotWaxState ──────────────────────────────────────────────────────

/// Persistent platform state — outlives any single draw pass, mirroring
/// `crate::pico8::renderer::Pico8State`'s split for the same reason
/// (`_update` can `pal()`/`camera()` and `_draw` must still see it later).
///
/// Two independent palette layers, matching real PICO-8:
/// - `draw_palette` remaps a color *as a primitive writes it* into the
///   framebuffer (`pal(c, v)`, no third argument).
/// - `disp_palette` remaps already-written framebuffer indices at
///   scanout (`pal(c, v, 1)`) — applied once, in `blit_to_rows`, not by
///   any drawing primitive.
#[derive(Clone)]
pub struct HotWaxState {
    draw_palette: [u8; 16],
    transparent: [bool; 16],
    disp_palette: [u8; 16],
    cam_x: i32,
    cam_y: i32,
    /// `fillp(pattern)`'s 4×4 dither pattern, top-left-to-bottom-right,
    /// MSB first (bit 15 = position (0,0)). `0` (the default) draws every
    /// pixel with the primary color.
    fillp: u16,
    /// The `0x.8` fractional bit some `fillp()` calls add: when set,
    /// pattern bit 1 means "leave this pixel untouched" instead of
    /// drawing the secondary color.
    fillp_transparent: bool,
    /// `color(c)` — default draw color for `?`-shorthand `print` calls
    /// with no explicit color argument (`hot_wax.p8:1411`). Ported call
    /// sites pass this value explicitly rather than modeling an optional
    /// `print` argument.
    pub default_color: i32,
    /// `NOPAL` (`hot_wax.p8:1518-1524`) — a genuine cart-wide global, not
    /// scoped to one function: `draw_ui`'s "NEXT PIECE" preview sets it
    /// around 4 offset `draw_fpiece` calls (a silhouette pass) before the
    /// real one, and `draw_stub`/`draw_fpiece` both check it to skip
    /// their own per-piece palette remapping while it's set.
    pub nopal: bool,
}

impl HotWaxState {
    #[no_panic]
    pub const fn new() -> Self {
        Self {
            draw_palette: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
            transparent: [
                true, false, false, false, false, false, false, false, false, false, false, false,
                false, false, false, false,
            ],
            disp_palette: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
            cam_x: 0,
            cam_y: 0,
            fillp: 0,
            fillp_transparent: false,
            default_color: 6,
            nopal: false,
        }
    }

    /// `pal(a, b)` — draw-palette remap.
    #[no_panic]
    pub fn pal(&mut self, a: i32, b: i32) {
        if (0..16).contains(&a) && (0..16).contains(&b) {
            self.draw_palette[a as usize] = b as u8;
        }
    }

    /// `pal(a, b, 1)` — display-palette remap, applied only at blit time.
    ///
    /// `b` accepts real PICO-8 hardware color values: 0–15 for the normal
    /// palette, or 128–143 for the "secret" dark palette bank that
    /// `poke(0x5f2e, 1)` unlocks (`hot_wax.p8:24-33`'s `PLT` table uses
    /// literals like `0x8c` = 140 = 128+12 for exactly this — its title
    /// fade is not a hypothetical user of this feature). Translated
    /// internally to 16–31, the same convention
    /// `crate::pico8::renderer::Pico8Screen::pal` already uses for the
    /// identical hardware feature.
    #[no_panic]
    pub fn pal_screen(&mut self, a: i32, b: i32) {
        if !(0..16).contains(&a) {
            return;
        }
        let translated = if b >= 128 { 16 + (b & 0xf) } else { b & 0xf };
        self.disp_palette[a as usize] = translated as u8;
    }

    /// `palt(color, transparent)`.
    #[no_panic]
    pub fn palt(&mut self, color: i32, transparent: bool) {
        if (0..16).contains(&color) {
            self.transparent[color as usize] = transparent;
        }
    }

    /// Bare `pal()` — resets both remap and transparency to identity.
    #[no_panic]
    pub fn pal_reset(&mut self) {
        for (i, color) in self.draw_palette.iter_mut().enumerate() {
            *color = i as u8;
        }
        self.palt_reset();
    }

    /// Bare `palt()` — resets *only* transparency to identity (color 0
    /// transparent, everything else opaque), unlike bare `pal()` which
    /// also resets the draw-palette remap. `draw_ui`'s TITLE/NEXT-PIECE
    /// branches call bare `palt()` specifically to undo the MAP BOARD
    /// section's `palt(0,false)`/`palt(14,true)` without touching
    /// whatever `pal()` remaps are active.
    #[no_panic]
    pub fn palt_reset(&mut self) {
        self.transparent = [
            true, false, false, false, false, false, false, false, false, false, false, false,
            false, false, false, false,
        ];
    }

    /// `camera(x, y)`.
    #[no_panic]
    pub fn camera(&mut self, x: i32, y: i32) {
        self.cam_x = x;
        self.cam_y = y;
    }

    /// `fillp(pattern)` — pass `None` for the bare `fillp()` reset.
    #[no_panic]
    pub fn fillp(&mut self, pattern: Option<u16>, transparent: bool) {
        self.fillp = pattern.unwrap_or(0);
        self.fillp_transparent = pattern.is_some() && transparent;
    }

    /// `color(c)`.
    #[no_panic]
    pub fn color(&mut self, c: i32) {
        self.default_color = c;
    }
}

impl Default for HotWaxState {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

// ── HotWaxScreen ─────────────────────────────────────────────────────

/// One drawing pass — bundles the framebuffer, persistent state, and this
/// game's static sprite sheet. Unlike `crate::pico8::renderer::Pico8Screen`
/// there is no `ScreenTarget`/ScreenTarget-per-strip split: every method
/// here writes straight into the (always fully present, 128×128) `fb`.
pub struct HotWaxScreen<'a> {
    pub fb: &'a mut IndexedFb,
    pub state: &'a mut HotWaxState,
    gfx: &'static [u8; 8192],
}

impl<'a> HotWaxScreen<'a> {
    #[no_panic]
    pub fn new(
        fb: &'a mut IndexedFb,
        state: &'a mut HotWaxState,
        gfx: &'static [u8; 8192],
    ) -> Self {
        Self { fb, state, gfx }
    }

    #[inline]
    #[no_panic]
    fn sheet_pixel(&self, x: i32, y: i32) -> u8 {
        sget(self.gfx, x, y)
    }

    /// Resolve a PICO-8 `col` argument (possibly carrying a secondary
    /// color in its high nibble, `col + secondary*16`) plus the current
    /// `fillp` dither pattern into the index to actually store at native
    /// position `(x, y)`, or `None` if this pixel should be skipped
    /// entirely (transparent dither, `fillp(.., transparent: true)`).
    /// `col` is passed through the *draw* palette first, matching real
    /// PICO-8 (both the primary and secondary color are draw-palette
    /// remapped independently).
    #[inline]
    #[no_panic]
    fn resolve_color(&self, x: i32, y: i32, col: i32) -> Option<u8> {
        if self.state.fillp == 0 {
            return Some(self.state.draw_palette[col as usize & 0x0f]);
        }
        let bit_row = (y & 3) as u32;
        let bit_col = (x & 3) as u32;
        let bit = 15 - bit_row * 4 - bit_col;
        let use_secondary = (self.state.fillp >> bit) & 1 != 0;
        if !use_secondary {
            return Some(self.state.draw_palette[col as usize & 0x0f]);
        }
        if self.state.fillp_transparent {
            return None;
        }
        Some(self.state.draw_palette[(col as usize >> 4) & 0x0f])
    }

    /// Plot one native-space pixel (camera-relative), applying palette +
    /// fillp. Used by every primitive below instead of touching `fb`
    /// directly, so dithering/transparency-skip logic lives in one place.
    #[inline]
    #[no_panic]
    fn set_pixel(&mut self, x: i32, y: i32, col: i32) {
        let x = x - self.state.cam_x;
        let y = y - self.state.cam_y;
        if let Some(idx) = self.resolve_color(x, y, col) {
            self.fb.set(x, y, idx);
        }
    }

    #[inline]
    #[no_panic]
    fn hline(&mut self, x0: i32, x1: i32, y: i32, col: i32) {
        let (x0, x1) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };

        // Fire and most filled primitives use solid color. Resolve camera and
        // palette once per span instead of once per pixel.
        if self.state.fillp == 0 {
            let y = y - self.state.cam_y;
            if !(0..H).contains(&y) {
                return;
            }
            let x0 = (x0 - self.state.cam_x).max(0);
            let x1 = (x1 - self.state.cam_x).min(W - 1);
            if x0 > x1 {
                return;
            }
            let color = self.state.draw_palette[col as usize & 0x0f];
            for x in x0..=x1 {
                self.fb.set(x, y, color);
            }
            return;
        }

        for x in x0..=x1 {
            // Camera offset applied once here; set_pixel would double-apply
            // it if these were pre-adjusted coordinates, so hline always
            // takes *world* space like every other primitive here.
            self.set_pixel(x, y, col);
        }
    }

    // ── spr / sspr ───────────────────────────────────────────────────

    /// `spr(sprite, x, y, cols, rows, flip_x, flip_y)` — mirrors
    /// `crate::pico8::Pico8::spr`'s signature (see that trait's own doc
    /// comment for why cols/rows/flip aren't bundled into a struct).
    #[allow(clippy::too_many_arguments)]
    #[no_panic]
    pub fn spr(
        &mut self,
        sprite: i32,
        x: i32,
        y: i32,
        cols: i32,
        rows: i32,
        flip_x: bool,
        flip_y: bool,
    ) {
        if sprite < 0 || cols <= 0 || rows <= 0 {
            return;
        }
        for row in 0..rows {
            for col in 0..cols {
                let cell_col = if flip_x { cols - 1 - col } else { col };
                let cell_row = if flip_y { rows - 1 - row } else { row };
                let cell_sprite = sprite + cell_col + cell_row * 16;
                self.spr_cell(cell_sprite, x + col * 8, y + row * 8, flip_x, flip_y);
            }
        }
    }

    #[no_panic]
    fn spr_cell(&mut self, sprite: i32, x: i32, y: i32, flip_x: bool, flip_y: bool) {
        if sprite < 0 {
            return;
        }
        let x = x - self.state.cam_x;
        let y = y - self.state.cam_y;
        let px_start = (-x).clamp(0, 8);
        let px_end = (W - x).clamp(0, 8);
        let py_start = (-y).clamp(0, 8);
        let py_end = (H - y).clamp(0, 8);
        if px_start >= px_end || py_start >= py_end {
            return;
        }
        let sx = (sprite % 16) * 8;
        let sy = (sprite / 16) * 8;
        for py in py_start..py_end {
            let src_y = if flip_y { 7 - py } else { py };
            for px in px_start..px_end {
                let src_x = if flip_x { 7 - px } else { px };
                let color = self.sheet_pixel(sx + src_x, sy + src_y);
                if self.state.transparent[color as usize & 0x0f] {
                    continue;
                }
                if let Some(idx) = self.resolve_color(x + px, y + py, color as i32) {
                    self.fb.set(x + px, y + py, idx);
                }
            }
        }
    }

    /// `sspr(sx, sy, sw, sh, dx, dy, dw, dh, flip_x, flip_y)`.
    #[allow(clippy::too_many_arguments)]
    #[no_panic]
    pub fn sspr(
        &mut self,
        sx: i32,
        sy: i32,
        sw: i32,
        sh: i32,
        dx: i32,
        dy: i32,
        dw: i32,
        dh: i32,
        flip_x: bool,
        flip_y: bool,
    ) {
        if sw <= 0 || sh <= 0 || dw <= 0 || dh <= 0 {
            return;
        }
        for py in 0..dh {
            let sample_y = py * sh / dh;
            let src_y = if flip_y { sh - 1 - sample_y } else { sample_y };
            for px in 0..dw {
                let sample_x = px * sw / dw;
                let src_x = if flip_x { sw - 1 - sample_x } else { sample_x };
                let color = self.sheet_pixel(sx + src_x, sy + src_y);
                if self.state.transparent[color as usize & 0x0f] {
                    continue;
                }
                self.set_pixel(dx + px, dy + py, color as i32);
            }
        }
    }

    // ── shapes ───────────────────────────────────────────────────────

    #[no_panic]
    pub fn rectfill(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, col: i32) {
        let (x0, x1) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        let (y0, y1) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
        for y in y0..=y1 {
            self.hline(x0, x1, y, col);
        }
    }

    #[no_panic]
    pub fn pset(&mut self, x: i32, y: i32, col: i32) {
        self.set_pixel(x, y, col);
    }

    /// `pget(x, y)` — raw framebuffer index, camera-relative, no palette
    /// applied on read (matches `pset`'s write-time-only remap).
    #[no_panic]
    pub fn pget(&self, x: i32, y: i32) -> u8 {
        self.fb.get(x - self.state.cam_x, y - self.state.cam_y)
    }

    #[no_panic]
    pub fn circfill(&mut self, cx: i32, cy: i32, r: i32, col: i32) {
        if r < 0 {
            return;
        }
        if r == 0 {
            self.set_pixel(cx, cy, col);
            return;
        }
        if r <= 3 {
            const HALF_WIDTHS: [[i32; 4]; 4] =
                [[0, 0, 0, 0], [1, 0, 0, 0], [2, 1, 0, 0], [3, 2, 2, 0]];
            let widths = HALF_WIDTHS[r as usize];
            for (row, &half_width) in widths[..=r as usize].iter().enumerate() {
                self.hline(cx - half_width, cx + half_width, cy - row as i32, col);
                if row != 0 {
                    self.hline(cx - half_width, cx + half_width, cy + row as i32, col);
                }
            }
            return;
        }
        // Same per-row midpoint fill as
        // `crate::pico8::renderer::Pico8Screen::circfill`'s general
        // branch — ported directly rather than special-casing r<=3 like
        // that strip-optimized version does, since there's no per-strip
        // repaint cost to amortize here.
        let radius_squared = r * r;
        let mut x = r;
        for y in 0..=r {
            while x * x + y * y > radius_squared {
                x -= 1;
            }
            self.hline(cx - x, cx + x, cy - y, col);
            if y != 0 {
                self.hline(cx - x, cx + x, cy + y, col);
            }
        }
    }

    #[no_panic]
    pub fn circ(&mut self, cx: i32, cy: i32, r: i32, col: i32) {
        if r < 0 {
            return;
        }
        if r == 0 {
            self.set_pixel(cx, cy, col);
            return;
        }
        let mut x = r;
        let mut y = 0i32;
        let mut d = 1 - r;
        while x >= y {
            self.set_pixel(cx + x, cy + y, col);
            self.set_pixel(cx - x, cy + y, col);
            self.set_pixel(cx + x, cy - y, col);
            self.set_pixel(cx - x, cy - y, col);
            self.set_pixel(cx + y, cy + x, col);
            self.set_pixel(cx - y, cy + x, col);
            self.set_pixel(cx + y, cy - x, col);
            self.set_pixel(cx - y, cy - x, col);
            y += 1;
            if d <= 0 {
                d += 2 * y + 1;
            } else {
                x -= 1;
                d += 2 * (y - x) + 1;
            }
        }
    }

    #[no_panic]
    pub fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, col: i32) {
        let mut x0 = x0;
        let mut y0 = y0;
        let dx = (x1 - x0).abs();
        let dy = (y1 - y0).abs();
        if dx == 0 && dy == 0 {
            self.set_pixel(x0, y0, col);
            return;
        }
        let sx: i32 = if x0 < x1 { 1 } else { -1 };
        let sy: i32 = if y0 < y1 { 1 } else { -1 };
        let mut err = dx - dy;
        loop {
            self.set_pixel(x0, y0, col);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 > -dy {
                err -= dy;
                x0 += sx;
            }
            if e2 < dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    /// `print(text, x, y, col)` — same 4px-advance system font as
    /// `crate::pico8::renderer::Pico8Screen::print`, reusing its font
    /// data (`crate::pico8::data`) since that's genuinely
    /// platform/system data, not per-game — see that module's doc
    /// comment.
    #[no_panic]
    pub fn print(&mut self, text: &str, x: i32, y: i32, col: i32) {
        self.print_bytes(text.as_bytes(), x, y, col);
    }

    /// Byte-oriented `print`, for strings containing raw P8SCII control
    /// icons (`hot_wax.p8`'s title-screen button legend uses 0x83/0x8b/
    /// 0x8e/0x91/0x94/0x97 — up/left/O/right/down/X) that can't be
    /// spelled as a Rust `&str` (they're single P8SCII bytes ≥0x80, not
    /// valid standalone UTF-8). Unlike [`Self::print`], this does *not*
    /// mask to 7 bits: `pico8::data`'s font sheet is 85px tall (10 glyph
    /// rows), covering byte values up to `0x9f`, specifically so these
    /// icon glyphs are present at their real P8SCII code points —
    /// masking them to `&0x7f` would draw the wrong glyph instead of the
    /// intended icon. `font_row`'s own bounds check already blanks
    /// anything past row 9, so plain ASCII (`<0x80`) is unaffected.
    #[no_panic]
    pub fn print_bytes(&mut self, bytes: &[u8], x: i32, y: i32, col: i32) {
        let mut cx = x;
        let mut cy = y;
        for &ch in bytes {
            if ch == b'\n' {
                cx = x;
                cy += 6;
                continue;
            }
            let font_y = (ch / 16) as usize * 8;
            if font_y + 8 <= crate::pico8::data::FONT_H {
                for py in 0..8 {
                    let mut row = crate::pico8::data::font_row(ch, py);
                    while row != 0 {
                        let px = row.trailing_zeros() as i32;
                        self.set_pixel(cx + px, cy + py as i32, col);
                        row &= row - 1;
                    }
                }
            }
            cx += 4;
        }
    }

    // ── palette / camera / fillp passthroughs ─────────────────────────
    // Thin wrappers so call sites read like the original (`screen.pal(..)`
    // rather than `screen.state.pal(..)`), matching every other port's
    // `p.pal(...)`-style call sites in this crate.

    #[no_panic]
    pub fn pal(&mut self, a: i32, b: i32) {
        self.state.pal(a, b);
    }
    #[no_panic]
    pub fn pal_screen(&mut self, a: i32, b: i32) {
        self.state.pal_screen(a, b);
    }
    #[no_panic]
    pub fn palt(&mut self, color: i32, transparent: bool) {
        self.state.palt(color, transparent);
    }
    #[no_panic]
    pub fn pal_reset(&mut self) {
        self.state.pal_reset();
    }
    #[no_panic]
    pub fn palt_reset(&mut self) {
        self.state.palt_reset();
    }
    #[no_panic]
    pub fn camera(&mut self, x: i32, y: i32) {
        self.state.camera(x, y);
    }
    #[no_panic]
    pub fn fillp(&mut self, pattern: Option<u16>, transparent: bool) {
        self.state.fillp(pattern, transparent);
    }
    #[cfg(test)]
    #[no_panic]
    pub(crate) fn transparent_for_test(&self, color: i32) -> bool {
        self.state.transparent[color as usize & 0x0f]
    }
    #[no_panic]
    pub fn color(&mut self, c: i32) {
        self.state.color(c);
    }
    #[no_panic]
    pub fn cls(&mut self, c: i32) {
        self.fb.cls(c as u8);
    }
    #[no_panic]
    pub fn sget(&self, x: i32, y: i32) -> u8 {
        self.sheet_pixel(x, y)
    }
    /// `NOPAL` — see `HotWaxState::nopal`'s own doc comment.
    #[no_panic]
    pub fn nopal(&self) -> bool {
        self.state.nopal
    }
    #[no_panic]
    pub fn set_nopal(&mut self, v: bool) {
        self.state.nopal = v;
    }
}

// ── blit_to_rows ───────────────────────────────────────────────────

/// Blit the finished indexed frame into one display strip, applying the
/// display palette (`pal(c, v, 1)`) and PICO-8's RGB444 table, scaled and
/// letterboxed the same way every other PICO-8 game on this platform is
/// (`crate::pico8::renderer::fit_geometry`) — reused unchanged; only the
/// *source* of pixels differs from the shared renderer's live draw calls.
///
/// `favor_right_edge` shifts which columns get cropped rather than how
/// many: the physical display is narrower than the native 128px canvas
/// at `fit_geometry`'s 2x scale, so `2*crop_x` columns are always lost —
/// normally split evenly off both edges. Hot Wax's TITLE/GAMEOVER
/// screens pack UI (the difficulty bracket, score digits) right up
/// against the canvas's right edge, while gameplay's board sits toward
/// the left/center, so `HotWaxLive::draw_raw` passes `true` outside of
/// active play to move the *whole* crop to the left edge instead,
/// trading a bit more of the (less missed there) left margin for a
/// fully visible right edge.
#[no_panic]
pub fn blit_to_rows(
    fb: &IndexedFb,
    state: &HotWaxState,
    mut buf: crate::plugin::StripBuf<'_>,
    favor_right_edge: bool,
) {
    let geo = crate::pico8::renderer::fit_geometry(buf.display_w, buf.display_h);
    buf.letterbox(geo.origin_x, geo.origin_y, geo.scaled_w, geo.scaled_h);

    let scale = geo.scale.max(1);
    let origin_y_local = geo.origin_y - buf.window_y0;
    let (left_crop, right_crop) = if favor_right_edge {
        (2 * geo.crop_x, 0)
    } else {
        (geo.crop_x, geo.crop_x)
    };
    let display_colors = supren_render::Palette16::new(core::array::from_fn(|idx| {
        let disp_idx = state.disp_palette_lookup(idx as u8);

        if disp_idx < 16 {
            PALETTE_RGB444.get(disp_idx as usize & 0xf)
        } else {
            PALETTE_RGB444_DARK.get(disp_idx as usize & 0xf)
        }
    }));
    let dst_x = geo.origin_x.max(0) as usize;
    // Rows repeated by the upscale copy the row above instead of decoding
    // the framebuffer again.
    let mut previous: Option<(i32, &PixelRow)> = None;
    for (row_y, row) in buf.rows.iter_mut().enumerate() {
        let native = row_y as i32 - origin_y_local;
        if native < 0 {
            continue;
        }
        let y = native / scale;
        if y >= H {
            break;
        }
        match previous {
            Some((previous_y, above)) if previous_y == y => *row = *above,
            _ => {
                for (index, x) in (left_crop..W - right_crop).enumerate() {
                    let column = dst_x + index * scale as usize;
                    supren_render::raw_pixels::fill_row(
                        row,
                        column,
                        column + scale as usize,
                        display_colors.get(fb.get(x, y) as usize).to_be_bytes(),
                    );
                }
            }
        }
        previous = Some((y, row));
    }
}

impl HotWaxState {
    #[inline]
    #[no_panic]
    fn disp_palette_lookup(&self, idx: u8) -> u8 {
        // `idx` (a raw framebuffer index) is always 0-15 — only the
        // *stored* remap target can reach 16-31 (the dark bank).
        self.disp_palette[idx as usize & 0x0f]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indexed_fb_low_nibble_is_left_pixel() {
        let mut fb = IndexedFb::new();
        fb.set(0, 0, 5);
        fb.set(1, 0, 9);
        assert_eq!(fb.get(0, 0), 5);
        assert_eq!(fb.get(1, 0), 9);
        assert_eq!(fb.peek(0), 5 | (9 << 4));
    }

    #[test]
    fn indexed_fb_out_of_bounds_reads_zero_and_writes_are_noop() {
        let mut fb = IndexedFb::new();
        assert_eq!(fb.get(-1, 0), 0);
        assert_eq!(fb.get(200, 0), 0);
        fb.set(-1, 0, 7);
        fb.set(200, 0, 7);
        // Nothing adjacent got corrupted by a bad index computation.
        assert_eq!(fb.get(0, 0), 0);
    }

    #[test]
    fn indexed_fb_memcpy_handles_overlap_like_memmove() {
        let mut fb = IndexedFb::new();
        for x in 0..8 {
            fb.set(x, 0, x as u8);
        }
        // `dest`/`src`/`len` are raw BYTE addresses (2 packed pixels per
        // byte), matching real PICO-8's memcpy — not pixel indices. Row 0's
        // first 4 bytes, pixel pairs (0,1)(2,3)(4,5)(6,7), copy to bytes
        // 1..5 with memmove semantics (each source byte read before any
        // overlapping destination write clobbers it).
        fb.memcpy(1, 0, 4);
        let row: [u8; 8] = core::array::from_fn(|x| fb.get(x as i32, 0));
        // byte0 (pixels 0,1) untouched; bytes1..4 each become the
        // *original* byte one to their left: byte1<-orig byte0 (0,1),
        // byte2<-orig byte1 (2,3), byte3<-orig byte2 (4,5), byte4<-orig
        // byte3 (6,7) — decoded back to pixels 0..7.
        assert_eq!(row, [0, 1, 0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn indexed_fb_cls_fills_every_pixel() {
        let mut fb = IndexedFb::new();
        fb.cls(3);
        assert_eq!(fb.get(0, 0), 3);
        assert_eq!(fb.get(127, 127), 3);
    }

    #[test]
    fn sget_reads_low_nibble_left() {
        let mut gfx = [0u8; 8192];
        gfx[0] = 0x5 | (0x9 << 4); // x=0 -> 5, x=1 -> 9
        assert_eq!(sget(&gfx, 0, 0), 5);
        assert_eq!(sget(&gfx, 1, 0), 9);
        assert_eq!(sget(&gfx, -1, 0), 0);
    }

    #[test]
    fn map_ram_round_trips_and_seeds_from_rom() {
        let mut rom = [0u8; 4096];
        rom[12 * 128 + 3] = 42; // board row 0 (bget offset +12), col 3
        let mut m = MapRam::from_rom(&rom);
        assert_eq!(m.mget(3, 12), 42);
        m.mset(3, 12, 7);
        assert_eq!(m.mget(3, 12), 7);
        assert_eq!(m.mget(-1, 0), 0);
        assert_eq!(m.mget(0, 99), 0);
    }

    #[test]
    fn bget_gget_are_offset_views_of_the_same_map() {
        let mut m = MapRam::from_rom(&[0u8; 4096]);
        m.bset(3, 0, 7); // board (3,0) -> mset(3,12,7)
        assert_eq!(m.mget(3, 12), 7);
        assert_eq!(m.bget(3, 0), 7);

        m.gset(3, 0, 5); // group (3,0) -> mset(19,12,5)
        assert_eq!(m.mget(19, 12), 5);
        assert_eq!(m.gget(3, 0), 5);

        // bget/gget at the same (x,y) are disjoint map columns.
        assert_eq!(m.bget(3, 0), 7);
    }

    #[test]
    fn sprite_flags_fget_fset() {
        let mut rom = [0u8; 256];
        rom[10] = 0b0000_0110;
        let mut f = SpriteFlagsRam::from_rom(&rom);
        assert!(!f.fget(10, 0));
        assert!(f.fget(10, 1));
        assert!(f.fget(10, 2));
        f.fset(10, 0xff);
        assert!(f.fget(10, 0));
    }

    /// Sprite 0: solid color 7 (both nibbles), 8×8 at sheet origin —
    /// 4 packed bytes per row (8px / 2px-per-byte) across 8 rows, not 32
    /// contiguous bytes (the sheet's row stride is 64 bytes, so a
    /// contiguous fill would only cover half of row 0). `#![no_std]` (no
    /// `alloc`) rules out building this at runtime and leaking it — a
    /// `const fn` into a `static` gets the same `&'static` lifetime
    /// `HotWaxScreen::new` needs, for free.
    const fn build_spr0_gfx() -> [u8; 8192] {
        let mut gfx = [0u8; 8192];
        let mut row = 0;
        while row < 8 {
            let mut b = 0;
            while b < 4 {
                gfx[row * 64 + b] = 0x77;
                b += 1;
            }
            row += 1;
        }
        gfx
    }
    static SPR0_GFX: [u8; 8192] = build_spr0_gfx();
    static ZERO_GFX: [u8; 8192] = [0u8; 8192];

    #[test]
    fn spr_draws_opaque_pixels_and_skips_transparent() {
        let mut fb = IndexedFb::new();
        let mut state = HotWaxState::new();
        let mut screen = HotWaxScreen::new(&mut fb, &mut state, &SPR0_GFX);
        screen.spr(0, 10, 10, 1, 1, false, false);
        assert_eq!(screen.fb.get(10, 10), 7);
        assert_eq!(screen.fb.get(17, 17), 7);
        // Sprite 1 (all zero => transparent by default) must not draw.
        screen.spr(1, 40, 40, 1, 1, false, false);
        assert_eq!(screen.fb.get(40, 40), 0);
    }

    #[test]
    fn pal_remaps_before_write_pal_reset_restores_identity() {
        let mut fb = IndexedFb::new();
        let mut state = HotWaxState::new();
        let mut screen = HotWaxScreen::new(&mut fb, &mut state, &ZERO_GFX);
        screen.pal(1, 9);
        screen.pset(5, 5, 1);
        assert_eq!(screen.fb.get(5, 5), 9);
        screen.pal_reset();
        screen.pset(6, 6, 1);
        assert_eq!(screen.fb.get(6, 6), 1);
    }

    #[test]
    fn camera_offsets_drawing() {
        let mut fb = IndexedFb::new();
        let mut state = HotWaxState::new();
        let mut screen = HotWaxScreen::new(&mut fb, &mut state, &ZERO_GFX);
        screen.camera(5, 0);
        screen.pset(10, 10, 4);
        assert_eq!(screen.fb.get(5, 10), 4);
    }

    #[test]
    fn pget_reads_back_raw_index_ignoring_draw_palette() {
        let mut fb = IndexedFb::new();
        let mut state = HotWaxState::new();
        let mut screen = HotWaxScreen::new(&mut fb, &mut state, &ZERO_GFX);
        screen.pal(2, 8);
        screen.pset(1, 1, 2);
        // pset wrote the *remapped* index (8) into the buffer; pget reads
        // that raw value straight back, with no further palette lookup.
        assert_eq!(screen.pget(1, 1), 8);
    }

    #[test]
    fn pal_screen_translates_hardware_dark_bank_literals() {
        let mut state = HotWaxState::new();
        // 0x8c = 140 = 128 + 12 -> dark bank entry 12 -> internal 16+12.
        state.pal_screen(3, 0x8c);
        assert_eq!(state.disp_palette_lookup(3), 16 + 12);
        // Plain 0-15 values pass straight through untranslated.
        state.pal_screen(3, 7);
        assert_eq!(state.disp_palette_lookup(3), 7);
    }

    #[test]
    fn fillp_0xaaaa_stripes_by_column_not_checkerboard() {
        let mut fb = IndexedFb::new();
        let mut state = HotWaxState::new();
        let mut screen = HotWaxScreen::new(&mut fb, &mut state, &ZERO_GFX);
        // 0xaaaa = 1010 1010 1010 1010, read MSB-first row-major over the
        // 4x4 tile: every row reads "1010" identically, so this pattern
        // depends only on x (odd/even column), not y — a vertical stripe,
        // not a checkerboard. Confirmed against PICO-8's documented
        // fillp() bit order before writing this expectation.
        screen.fillp(Some(0xaaaa), false);
        // col = 1 | (2 << 4): primary=1, secondary=2.
        screen.rectfill(0, 0, 3, 3, 1 | (2 << 4));
        assert_eq!(screen.fb.get(0, 0), 2);
        assert_eq!(screen.fb.get(1, 0), 1);
        assert_eq!(screen.fb.get(0, 1), 2);
        assert_eq!(screen.fb.get(1, 1), 1);
    }

    #[test]
    fn fillp_transparent_bit_skips_secondary_pixels() {
        let mut fb = IndexedFb::new();
        let mut state = HotWaxState::new();
        fb.set(0, 0, 9); // pre-existing pixel that a transparent dither must not overwrite
        let mut screen = HotWaxScreen::new(&mut fb, &mut state, &ZERO_GFX);
        screen.fillp(Some(0xaaaa), true);
        screen.rectfill(0, 0, 1, 0, 1);
        assert_eq!(screen.fb.get(0, 0), 9); // secondary slot: left untouched
        assert_eq!(screen.fb.get(1, 0), 1); // primary slot: drawn
    }

    #[test]
    fn memcpy_and_peek_poke_round_trip() {
        let mut fb = IndexedFb::new();
        fb.poke(100, 0xAB);
        assert_eq!(fb.peek(100), 0xAB);
        fb.poke(8192, 0xFF); // out of bounds, must not panic
        assert_eq!(fb.peek(8192), 0);
    }

    fn rightmost_column_is_visible(favor_right_edge: bool) -> bool {
        let mut fb = IndexedFb::new();
        // Color 5 marks only the native canvas's rightmost column (127);
        // everything else stays 0. A display narrower than the 128px
        // canvas at 2x scale always drops some columns -- this checks
        // which side they're dropped from.
        for y in 0..(H as i32) {
            fb.set(127, y, 5);
        }
        let state = HotWaxState::new();
        let mut rows = [[[0u8; 3]; (240) / 2]; 256];
        let buf = crate::plugin::StripBuf {
            rows: &mut rows,
            window_y0: 0,
            display_w: 240,
            display_h: 256,
            back_idx: 0,
        };
        blit_to_rows(&fb, &state, buf, favor_right_edge);
        let target = PALETTE_RGB444.get(5).to_be_bytes();
        crate::plugin::test_rows::pixels(&rows)
            .any(|pixel| u16::from_be_bytes(pixel) == u16::from_be_bytes(target))
    }

    #[test]
    fn blit_crops_the_right_edge_by_default() {
        assert!(!rightmost_column_is_visible(false));
    }

    #[test]
    fn blit_favor_right_edge_keeps_the_rightmost_column_visible() {
        assert!(rightmost_column_is_visible(true));
    }
}
