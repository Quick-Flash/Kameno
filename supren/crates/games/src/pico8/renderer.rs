/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! PICO-8 platform implementation that draws straight into a caller-owned
//! packed RGB444 destination buffer — no intermediate indexed framebuffer.
//!
//! Earlier versions of this port drew into a private 128×128 indexed `u8`
//! buffer (16 KB) and converted the whole thing to RGB444 in a separate pass
//! each frame. That's gone: every drawing primitive here does the palette
//! lookup and writes packed RGB444 pixels directly into [`ScreenTarget::buf`],
//! which the caller can point at a live display framebuffer (or a
//! sub-region of one) instead of allocating dedicated storage.
//!
//! State is split in two because it has two different lifetimes:
//! - [`Pico8State`] (palette swaps, camera offset, button state) is tiny and
//!   must persist across calls — PICO-8's `_update` and `_draw` are separate
//!   callbacks, and a `pal()`/`camera()` call made during `_update` still
//!   needs to be in effect when `_draw` runs later. Callers keep one of
//!   these alive for the life of a game session.
//! - [`ScreenTarget`] (the destination bytes) only exists for the duration
//!   of an actual draw pass — `_update` never calls a drawing primitive (see
//!   [`Pico8Screen::state_only`]), so no destination buffer is needed then.
//!
//! Sprite sheet and map data are per-game, injected by the caller
//! ([`Pico8Screen::with_gfx`]/[`Pico8Screen::with_map`]) rather than baked
//! in here — this module has no knowledge of any one game's cart assets.
//! A missing `with_map()` before `map()`/`mget()`/`fget()` is a caller bug:
//! debug builds (host tests) panic on it rather than silently reading back
//! "empty" forever; firmware draws nothing and reads tile 0 instead of
//! aborting.

use super::Pico8;
use super::data;
use supren_no_panic::no_panic;
use supren_render::{PixelRow, fill_rect_rows};

/// Native PICO-8 framebuffer dimensions.
const W: usize = 128;
const H: usize = 128;
/// Sprite sheet row stride — PICO-8's sheet is always 128px wide, 4-bit
/// packed (2 pixels/byte), a fixed platform convention, not any one
/// game's own choice (each game's sheet differs in *height*/content,
/// injected via [`Pico8Screen::with_gfx`], never in this row width).
const GFX_ROW_BYTES: usize = W / 2;

/// Native PICO-8 canvas size — every game on this platform renders at
/// this resolution.
pub const NATIVE_W: i32 = W as i32;
pub const NATIVE_H: i32 = H as i32;
/// Nearest-neighbor upscale factor — an aesthetic choice (clean pixel
/// scaling; a non-integer stretch would visibly distort jump arcs and
/// hitboxes in a precision platformer), independent of the display.
const FIT_SCALE: i32 = 2;

/// Resolved geometry for fitting the native PICO-8 canvas into a
/// `display_w`×`display_h` panel: crops just enough native columns off
/// each side so `FIT_SCALE`× lands exactly on `display_w`, then centers
/// the (uncropped) height, letterboxing top/bottom. No display-resolution
/// fact is baked into this crate — `display_w`/`display_h` are always
/// caller-supplied plain numbers.
#[derive(Clone, Copy)]
pub struct FitGeometry {
    pub origin_x: i32,
    pub origin_y: i32,
    pub scale: i32,
    pub crop_x: i32,
    pub scaled_w: i32,
    pub scaled_h: i32,
}

#[no_panic]
#[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
pub fn fit_geometry(display_w: i32, display_h: i32) -> FitGeometry {
    let crop_x = ((NATIVE_W * FIT_SCALE - display_w) / (2 * FIT_SCALE)).max(0);
    let scaled_w = (NATIVE_W - 2 * crop_x) * FIT_SCALE;
    let scaled_h = NATIVE_H * FIT_SCALE;
    FitGeometry {
        origin_x: (display_w - scaled_w) / 2,
        origin_y: (display_h - scaled_h) / 2,
        scale: FIT_SCALE,
        crop_x,
        scaled_w,
        scaled_h,
    }
}

/// Prepare one display strip for a PICO-8 game: resolves the letterbox
/// geometry from the strip's display size, fills the black borders around
/// the viewport, and returns the [`ScreenTarget`] the game draws into —
/// its origin already translated into strip-local coordinates.
///
/// `native_h` is the logical canvas height to expose: `Some(NATIVE_H)` for
/// the usual 128-row canvas, or `None` to extend the canvas down to the
/// bottom edge of the display (Just One Boss draws into the letterbox).
///
/// This is every raw PICO-8 game's whole `draw_raw` body bar the call to
/// its own `draw`, which is why it lives here rather than being repeated
/// nine times.
#[no_panic]
#[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
pub fn strip_screen_target(
    buf: crate::plugin::StripBuf<'_>,
    native_h: Option<i32>,
) -> ScreenTarget<'_> {
    let geo = fit_geometry(buf.display_w, buf.display_h);
    let native_h = native_h.unwrap_or_else(|| (buf.display_h - geo.origin_y) / geo.scale);
    let mut buf = buf;
    buf.letterbox(geo.origin_x, geo.origin_y, geo.scaled_w, geo.scaled_h);
    ScreenTarget {
        buf: buf.rows,
        origin_x: geo.origin_x,
        origin_y: geo.origin_y - buf.window_y0,
        scale: geo.scale,
        crop_x: geo.crop_x,
        native_h,
    }
}

/// Persistent PICO-8 platform state — palette swaps, camera offset, and
/// button state all outlive any single `update()`/`draw()` call, so this is
/// owned by the caller (alongside the game itself) rather than by the
/// transient [`Pico8Screen`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Pico8AudioEvent {
    Music { track: i16, fade: i16, mask: i16 },
    Sfx(u8),
}

#[derive(Clone, Copy)]
pub struct Pico8State {
    /// Palette swap table: when drawing color `c`, actually store `palette[c]`.
    palette: [u8; 16],
    /// Sprite transparency table. PICO-8 defaults color 0 to transparent.
    transparent: [bool; 16],
    /// Camera offset (subtracted from all draw coordinates).
    cam_x: i32,
    cam_y: i32,
    /// Button state — bit `b` is set when button `b` is held.
    buttons: u8,
    audio_events: [Option<Pico8AudioEvent>; 8],
    audio_event_len: u8,
}

impl Pico8State {
    #[no_panic]
    pub const fn new() -> Self {
        Self {
            palette: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
            transparent: [
                true, false, false, false, false, false, false, false, false, false, false, false,
                false, false, false, false,
            ],
            cam_x: 0,
            cam_y: 0,
            buttons: 0,
            audio_events: [None; 8],
            audio_event_len: 0,
        }
    }

    /// Set the raw button bitmask directly (bits 0–5).
    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    pub fn set_buttons_raw(&mut self, raw: u8) {
        self.buttons = raw;
    }

    /// Set or clear a button. `b` is 0–5 (left/right/up/down/jump/dash).
    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    pub fn set_button(&mut self, b: i32, pressed: bool) {
        if (0..6).contains(&b) {
            if pressed {
                self.buttons |= 1 << b;
            } else {
                self.buttons &= !(1 << b);
            }
        }
    }

    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn push_audio_event(&mut self, event: Pico8AudioEvent) {
        let index = self.audio_event_len as usize;
        if index < self.audio_events.len() {
            self.audio_events[index] = Some(event);
            self.audio_event_len += 1;
        }
    }

    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    pub fn take_audio_event(&mut self) -> Option<Pico8AudioEvent> {
        if self.audio_event_len == 0 {
            return None;
        }
        let event = self.audio_events.first_mut().and_then(Option::take);
        self.audio_events.rotate_left(1);
        self.audio_event_len -= 1;
        event
    }
}

impl Default for Pico8State {
    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn default() -> Self {
        Self::new()
    }
}

/// Where and how [`Pico8Screen`] writes pixels for one draw pass.
///
/// `buf` is display rows of packed RGB444 pixels — a whole display
/// framebuffer, or one strip of one. Native PICO-8 coordinates
/// `(crop_x, 0)..(W - crop_x, H)` are nearest-neighbor upscaled by `scale`
/// and placed with top-left corner at `(origin_x, origin_y)` in `buf`.
///
/// A `scale` of 1 and `crop_x` of 0 draws native, unscaled, uncropped —
/// what the tests in this module use.
pub struct ScreenTarget<'a> {
    pub buf: &'a mut [PixelRow],
    pub origin_x: i32,
    pub origin_y: i32,
    pub scale: i32,
    pub crop_x: i32,
    /// Logical height of the virtual canvas in native pixels. Normally
    /// [`NATIVE_H`] (128), but can be set larger to draw into the display
    /// letterbox area (e.g. 144 on a 320-px-tall panel at scale 2).
    pub native_h: i32,
}

impl ScreenTarget<'_> {
    /// Compute the range of native PICO-8 Y rows that are visible in this
    /// strip buffer. Returns `(min_y, max_y)` — native rows in
    /// `min_y..max_y` can produce visible output. Rows outside this range
    /// will be clipped to nothing by `fill_run` and can be skipped entirely.
    #[inline]
    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn visible_native_y_range(&self) -> (i32, i32) {
        let buf_h = self.buf.len() as i32;
        // Native row y maps to display row: origin_y + y * scale
        // Visible when: origin_y + y * scale + scale > 0
        //           and: origin_y + y * scale < buf_h
        // => y > (-origin_y - scale) / scale  =>  y >= (-origin_y - scale + 1) / scale  (ceiling)
        // => y < (buf_h - origin_y) / scale
        let scale = self.scale.max(1);
        let min_y = if self.origin_y >= 0 {
            0
        } else {
            ((-self.origin_y) / scale).max(0)
        };
        let max_y = ((buf_h - self.origin_y + scale - 1) / scale).min(self.native_h);
        (min_y, max_y)
    }
}

/// A game's tile map + per-tile flags, injected via
/// [`Pico8Screen::with_map`] — see that method's own doc comment for why
/// this isn't baked into the platform the way it used to be.
#[derive(Clone, Copy)]
struct MapData {
    cells: &'static [u8],
    flags: &'static [u8],
    map_w: i32,
    map_h: i32,
}

impl MapData {
    /// `mget(x, y)` — the sprite index at map cell `(x, y)`. Out-of-bounds
    /// reads return 0, matching real PICO-8.
    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn tile_at(&self, x: i32, y: i32) -> i32 {
        if x < 0 || y < 0 || x >= self.map_w || y >= self.map_h {
            return 0;
        }
        self.cells
            .get(y as usize * self.map_w as usize + x as usize)
            .map_or(0, |&tile| tile as i32)
    }

    /// `fget(tile)`'s raw 8-bit flag byte. Out-of-range tiles return 0.
    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn flags_raw(&self, tile: i32) -> u8 {
        usize::try_from(tile)
            .ok()
            .and_then(|tile| self.flags.get(tile))
            .copied()
            .unwrap_or(0)
    }
}

/// RGB444 for draw color `color` after the palette swap. A palette entry
/// is normally 0-15 (the standard draw palette), but a *screen*-palette
/// darken effect (`pal(c0, c1+16, ..)`, see `PALETTE_RGB444_DARK`'s doc
/// comment) can point it at 16-31 — PICO-8's real secondary/hidden
/// colors, a genuinely different 16-color set, not further
/// standard-palette indices.
#[inline]
#[no_panic]
#[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
fn resolve_color(palette: &[u8; 16], color: u8) -> u16 {
    let idx = palette[color as usize & 15];
    if idx < 16 {
        data::PALETTE_RGB444.get(idx as usize & 15)
    } else {
        data::PALETTE_RGB444_DARK.get(idx as usize & 15)
    }
}

/// PICO-8 platform implementation for one `update()` or `draw()` call.
/// Binds a persistent [`Pico8State`] to an optional [`ScreenTarget`] — see
/// the module docs for why the target is optional.
pub struct Pico8Screen<'a> {
    state: &'a mut Pico8State,
    target: Option<ScreenTarget<'a>>,
    gfx_data: &'static [u8],
    low_nibble_left: bool,
    map_data: Option<MapData>,
}

impl<'a> Pico8Screen<'a> {
    /// For a physics-only tick (`update()` never calls a drawing
    /// primitive — only `draw()` does), so no destination buffer is
    /// needed. Any drawing primitive called against this is a silent
    /// no-op. Collision code that reads the map (`mget`/`fget`) still
    /// needs [`with_map`](Self::with_map) even here — physics doesn't
    /// draw, but it does read the map.
    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    pub fn state_only(state: &'a mut Pico8State) -> Self {
        Self {
            state,
            target: None,
            gfx_data: &[],
            low_nibble_left: false,
            map_data: None,
        }
    }

    /// For an actual draw pass (`draw()`), writing into `target`.
    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    pub fn with_target(state: &'a mut Pico8State, target: ScreenTarget<'a>) -> Self {
        Self {
            state,
            target: Some(target),
            gfx_data: &[],
            low_nibble_left: false,
            map_data: None,
        }
    }

    /// Configure this game's own sprite sheet — 128px wide, 4-bit packed,
    /// 8×8 sprites, 16 per row (see [`GFX_ROW_BYTES`]'s own doc comment).
    /// Every game on this platform has its own sheet; there's no default.
    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    pub fn with_gfx(mut self, gfx_data: &'static [u8]) -> Self {
        self.gfx_data = gfx_data;
        self
    }

    /// Configure raw PICO-8 PNG/cart packing: low nibble is left pixel.
    /// Text-cart `__gfx__` data and existing game assets use the renderer's
    /// high-nibble-left convention, so this stays opt-in.
    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    pub fn with_raw_cart_gfx(mut self) -> Self {
        self.low_nibble_left = true;
        self
    }

    /// Configure this game's own tile map + per-tile flag bytes for
    /// `map()`/`mget()`/`fget()` (`map_w`/`map_h` in *tiles*, not pixels).
    /// Only needed by games that actually call one of those three trait
    /// methods — most games on this platform draw their own tile loop
    /// directly instead (reading their own map data as plain functions),
    /// bypassing this entirely. Calling `map()`/`mget()`/`fget()` without
    /// configuring this first panics in debug builds rather than silently
    /// reading back an "empty" map forever — see this module's own doc
    /// comment for why.
    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    pub fn with_map(
        mut self,
        cells: &'static [u8],
        flags: &'static [u8],
        map_w: i32,
        map_h: i32,
    ) -> Self {
        self.map_data = Some(MapData {
            cells,
            flags,
            map_w,
            map_h,
        });
        self
    }

    #[inline]
    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn gfx_pixel(&self, x: usize, y: usize) -> u8 {
        let idx = y * GFX_ROW_BYTES + x / 2;
        if idx >= self.gfx_data.len() {
            return 0;
        }
        let byte = self.gfx_data[idx];
        if (x & 1 == 0) != self.low_nibble_left {
            byte >> 4
        } else {
            byte & 0x0f
        }
    }

    /// One 8×8 sprite-sheet cell — `spr()`'s own body before it grew
    /// `cols`/`rows` support, factored out so its multi-cell loop can call
    /// this once per cell without duplicating the clipping/run logic.
    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn spr_cell(&mut self, sprite: i32, x: i32, y: i32, flip_x: bool, flip_y: bool) {
        if sprite < 0 {
            return;
        }
        let sx = (sprite % 16) as usize * 8;
        let sy = (sprite / 16) as usize * 8;
        let dx = x - self.state.cam_x;
        let dy = y - self.state.cam_y;

        // Strip row clipping: skip the entire sprite if none of its
        // 8 native rows fall within the visible strip range.
        let (py_start, py_end) = if let Some(t) = self.target.as_ref() {
            let (vis_min, vis_max) = t.visible_native_y_range();
            if dy + 8 <= vis_min || dy >= vis_max {
                return;
            }
            ((vis_min - dy).max(0), (vis_max - dy).min(8))
        } else {
            (0, 8)
        };

        // Emit horizontal same-color runs. Tile-heavy scenes previously sent
        // every opaque sprite pixel through fill_run independently, repeating
        // clipping, palette lookup, RGB conversion, and destination math.
        for py in py_start..py_end {
            let src_y = if flip_y { 7 - py } else { py } as usize;
            let mut row = [0u8; 8];
            let row_start = (sy + src_y) * GFX_ROW_BYTES + sx / 2;
            let Some(packed_row) = self.gfx_data.get(row_start..row_start + 4) else {
                continue;
            };
            for (byte_x, &packed) in packed_row.iter().enumerate() {
                if self.low_nibble_left {
                    row[byte_x * 2] = packed & 0x0f;
                    row[byte_x * 2 + 1] = packed >> 4;
                } else {
                    row[byte_x * 2] = packed >> 4;
                    row[byte_x * 2 + 1] = packed & 0x0f;
                }
            }
            if flip_x {
                row.reverse();
            }
            let mut px = 0usize;
            while px < 8 {
                let color = row[px] & 15;
                if self.state.transparent[color as usize] {
                    px += 1;
                    continue;
                }

                let run_start = px;
                px += 1;
                while px < 8 && row[px] == color {
                    px += 1;
                }
                self.fill_run(dx + run_start as i32, dx + px as i32 - 1, dy + py, color);
            }
        }
    }

    /// Convenience passthrough — see [`Pico8State::set_buttons_raw`].
    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    pub fn set_buttons_raw(&mut self, raw: u8) {
        self.state.set_buttons_raw(raw);
    }

    /// Convenience passthrough — see [`Pico8State::set_button`].
    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    pub fn set_button(&mut self, b: i32, pressed: bool) {
        self.state.set_button(b, pressed);
    }

    // ── Internal drawing primitives ─────────────────────────────────────
    //
    // Both funnel through `fill_run`, which does the palette lookup once
    // per call and writes a scaled+cropped run of same-colored destination
    // pixels — a single-pixel "run" for `set_pixel`, or a wider one for
    // `hline`/`rectfill`'s rows.

    /// Fill native-space columns `x0..=x1` (caller-guaranteed `x0 <= x1`) at
    /// row `y`, scaled and cropped into the destination buffer. Out-of-range
    /// rows/columns are clipped; a no-op if there's no target.
    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn fill_run(&mut self, x0: i32, x1: i32, y: i32, color: u8) {
        let native_h = self.target.as_ref().map_or(H as i32, |t| t.native_h);
        if y < 0 || y >= native_h {
            return;
        }
        let Some(t) = self.target.as_mut() else {
            return;
        };
        // Fast strip-clip: skip rows entirely outside this strip.
        let dst_y0 = t.origin_y + y * t.scale;
        if dst_y0 + t.scale <= 0 || dst_y0 >= t.buf.len() as i32 {
            return;
        }
        let x0 = x0.max(t.crop_x);
        let x1 = x1.min(W as i32 - t.crop_x - 1);
        if x0 > x1 {
            return;
        }
        let rgb = resolve_color(&self.state.palette, color);
        let dst_x0 = t.origin_x + (x0 - t.crop_x) * t.scale;
        let dst_x1 = t.origin_x + (x1 + 1 - t.crop_x) * t.scale;
        fill_rect_rows(
            t.buf,
            dst_x0,
            dst_x1,
            dst_y0,
            dst_y0 + t.scale,
            rgb.to_be_bytes(),
        );
    }

    /// Plot a single native-space pixel, applying palette swap, scale, crop,
    /// and clipping.
    #[inline]
    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn set_pixel(&mut self, x: i32, y: i32, color: u8) {
        self.fill_run(x, x, y, color);
    }

    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn blend_pixel(&mut self, x: i32, y: i32, foreground: u8, background: u8, alpha: f32) {
        let native_h = self.target.as_ref().map_or(H as i32, |t| t.native_h);
        if y < 0 || y >= native_h {
            return;
        }
        let Some(t) = self.target.as_mut() else {
            return;
        };
        let x = x - self.state.cam_x;
        let y = y - self.state.cam_y;
        if x < t.crop_x || x >= W as i32 - t.crop_x {
            return;
        }
        let dst_y = t.origin_y + y * t.scale;
        let dst_x = t.origin_x + (x - t.crop_x) * t.scale;
        if dst_y + t.scale <= 0 || dst_y >= t.buf.len() as i32 {
            return;
        }
        let fg = resolve_color(&self.state.palette, foreground);
        let bg = resolve_color(&self.state.palette, background);
        let amount = (alpha.clamp(0.0, 1.0) * 256.0) as u32;
        let inv = 256 - amount;
        let blend = |shift: u32, mask: u32| -> u16 {
            ((((fg as u32 >> shift) & mask) * amount + (((bg as u32 >> shift) & mask) * inv)) / 256)
                as u16
        };
        let rgb = blend(8, 0xf) << 8 | (blend(4, 0xf) << 4) | blend(0, 0xf);
        fill_rect_rows(
            t.buf,
            dst_x,
            dst_x + t.scale,
            dst_y,
            dst_y + t.scale,
            rgb.to_be_bytes(),
        );
    }

    /// Draw a horizontal native-space line (inclusive on both ends), clipped.
    #[inline]
    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn hline(&mut self, mut x0: i32, mut x1: i32, y: i32, color: u8) {
        if x0 > x1 {
            core::mem::swap(&mut x0, &mut x1);
        }
        self.fill_run(x0, x1, y, color);
    }
}

impl Pico8Screen<'_> {
    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn draw_glyph_rows(&mut self, rows: &[u8; 8], x: i32, y: i32, color: u8) {
        for (py, &row) in rows.iter().enumerate() {
            let mut px = 0;
            while px < 8 {
                while px < 8 && row & (1 << px) == 0 {
                    px += 1;
                }
                if px == 8 {
                    break;
                }
                let start = px;
                while px < 8 && row & (1 << px) != 0 {
                    px += 1;
                }
                self.fill_run(x + start, x + px - 1, y + py as i32, color);
            }
        }
    }
}

impl Pico8 for Pico8Screen<'_> {
    // ── Rendering ───────────────────────────────────────────────────────

    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn spr(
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
        // Real PICO-8's `spr(n, x, y, w, h)`: `w`×`h` is a block of
        // *sprite-sheet cells* (each still 8×8), addressed as `n + col +
        // row*16` — flipping mirrors the whole `w`×`h` block, so the cell
        // grid order reverses along with each cell's own pixels, not just
        // each cell drawn in its original slot. `cols`/`rows` used to be
        // silently ignored here ("always 1×1 on this platform" — true
        // until fissure_blade became the first game on this shared
        // renderer to actually pass anything but 1×1).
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
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn sspr(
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
        let dx = dx - self.state.cam_x;
        let dy = dy - self.state.cam_y;

        // Strip row clipping: skip whole rows outside the visible strip,
        // same as `spr`'s own clip (see its doc comment) — this used to
        // be a single "does this sprite touch the visible range at all"
        // early-return, relying on `set_pixel`/`fill_run`'s own per-pixel
        // check to skip the rest; pre-clipping the row range instead
        // avoids paying that per-pixel cost for every row that's
        // entirely off-strip.
        let (py_start, py_end) = if let Some(t) = self.target.as_ref() {
            let (vis_min, vis_max) = t.visible_native_y_range();
            if dy + dh <= vis_min || dy >= vis_max {
                return;
            }
            ((vis_min - dy).max(0), (vis_max - dy).min(dh))
        } else {
            (0, dh)
        };

        // Nearest-neighbor sampling: when dw==sw/dh==sh (the overwhelmingly
        // common unstretched case), `px * sw / dw == px` exactly, so this
        // is identical to the old 1:1-only loop it replaced. Emits
        // horizontal same-color runs (merging both same-source-pixel
        // destination columns from upscaling, and adjacent source pixels
        // that just happen to share a color) through a single `fill_run`
        // instead of sending every destination pixel through `set_pixel`
        // independently — same technique already applied to `spr` (see
        // its own doc comment), now extended to the general-scale case
        // `outline_sprite`/`draw_map` rely on for every sprite drawn.
        for py in py_start..py_end {
            let sample_y = if dh == sh { py } else { py * sh / dh };
            let src_y = if flip_y { sh - 1 - sample_y } else { sample_y };
            // Unstretched (`dw == sw`) is the common case and needs no
            // division per pixel (`px * sw / dw == px`).
            let sample_src_x = |px: i32| -> i32 {
                let sample_x = if dw == sw { px } else { px * sw / dw };
                if flip_x { sw - 1 - sample_x } else { sample_x }
            };
            let mut px = 0;
            while px < dw {
                let color = self.gfx_pixel((sx + sample_src_x(px)) as usize, (sy + src_y) as usize);
                let run_start = px;
                px += 1;
                while px < dw
                    && self.gfx_pixel((sx + sample_src_x(px)) as usize, (sy + src_y) as usize)
                        == color
                {
                    px += 1;
                }
                if !self.state.transparent[color as usize] {
                    self.fill_run(dx + run_start, dx + px - 1, dy + py, color);
                }
            }
        }
    }

    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn rectfill(&mut self, mut x0: i32, mut y0: i32, mut x1: i32, mut y1: i32, col: i32) {
        if x0 > x1 {
            core::mem::swap(&mut x0, &mut x1);
        }
        if y0 > y1 {
            core::mem::swap(&mut y0, &mut y1);
        }
        let native_h = self.target.as_ref().map_or(H as i32, |t| t.native_h);
        let cx0 = (x0 - self.state.cam_x).max(0).min(W as i32 - 1);
        let cy0 = (y0 - self.state.cam_y).max(0).min(native_h - 1);
        let cx1 = (x1 - self.state.cam_x).max(0).min(W as i32 - 1);
        let cy1 = (y1 - self.state.cam_y).max(0).min(native_h - 1);
        // Clip row range to visible strip.
        let (vis_min, vis_max) = if let Some(t) = self.target.as_ref() {
            t.visible_native_y_range()
        } else {
            (0, H as i32)
        };
        let cy0 = cy0.max(vis_min);
        let cy1 = cy1.min(vis_max - 1);
        let c = col as u8;
        for y in cy0..=cy1 {
            self.fill_run(cx0, cx1, y, c);
        }
    }

    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn pset_blended(&mut self, x: i32, y: i32, foreground: i32, background: i32, alpha: f32) {
        self.blend_pixel(x, y, foreground as u8, background as u8, alpha);
    }

    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn circfill(&mut self, cx: i32, cy: i32, r: i32, col: i32) {
        let cx = cx - self.state.cam_x;
        let cy = cy - self.state.cam_y;
        let c = col as u8;

        // Strip clipping: skip if bounding box is entirely outside strip.
        if let Some(t) = self.target.as_ref() {
            let (vis_min, vis_max) = t.visible_native_y_range();
            if cy - r > vis_max || cy + r < vis_min {
                return;
            }
        }

        if r <= 1 {
            self.hline(cx - 1, cx + 1, cy, c);
            self.set_pixel(cx, cy - 1, c);
            self.set_pixel(cx, cy + 1, c);
        } else if r <= 2 {
            self.hline(cx - 2, cx + 2, cy - 1, c);
            self.hline(cx - 2, cx + 2, cy, c);
            self.hline(cx - 2, cx + 2, cy + 1, c);
            self.hline(cx - 1, cx + 1, cy - 2, c);
            self.hline(cx - 1, cx + 1, cy + 2, c);
        } else if r <= 3 {
            self.hline(cx - 3, cx + 3, cy - 1, c);
            self.hline(cx - 3, cx + 3, cy, c);
            self.hline(cx - 3, cx + 3, cy + 1, c);
            self.hline(cx - 1, cx + 1, cy - 3, c);
            self.hline(cx - 1, cx + 1, cy + 3, c);
            self.hline(cx - 2, cx + 2, cy - 2, c);
            self.hline(cx - 2, cx + 2, cy + 2, c);
        } else {
            // Emit each destination row once. Midpoint-fill variants emit
            // several progressively wider spans onto some rows; those
            // duplicate RGB444 writes dominate large cloud circles.
            let radius_squared = r * r;
            let mut x = r;
            for y in 0..=r {
                while x * x + y * y > radius_squared {
                    x -= 1;
                }
                self.hline(cx - x, cx + x, cy - y, c);
                if y != 0 {
                    self.hline(cx - x, cx + x, cy + y, c);
                }
            }
        }
    }

    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn ovalfill(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, col: i32) {
        let x0 = x0 - self.state.cam_x;
        let y0 = y0 - self.state.cam_y;
        let x1 = x1 - self.state.cam_x;
        let y1 = y1 - self.state.cam_y;
        let c = col as u8;
        let (xl, xr) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        let (yt, yb) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
        // Integer midpoint raster used by PICO-8's ovalfill. Continuous
        // ellipse sampling differs visibly for these tiny shadows.
        let xr = (xr - xl) / 2;
        let yr = (yb - yt) / 2;
        let xc = xl + xr;
        let yc = yt + yr;
        let asq = xr * xr;
        let bsq = yr * yr;
        let mut wx;
        let mut wy;
        let mut xa;
        let mut ya;
        let mut thresh;

        for y in (yc - yr)..=(yc + yr) {
            self.set_pixel(xc, y, c);
        }

        wx = 0;
        wy = yr;
        xa = 0;
        ya = asq * 2 * yr;
        thresh = asq / 4 - asq * yr;
        loop {
            thresh += xa + bsq;
            if thresh >= 0 {
                ya -= asq * 2;
                thresh -= ya;
                wy -= 1;
            }
            xa += bsq * 2;
            wx += 1;
            if xa >= ya {
                break;
            }
            self.hline(xc - wx, xc + wx, yc - wy, c);
            self.hline(xc - wx, xc + wx, yc + wy, c);
        }

        self.hline(xc - xr, xc + xr, yc, c);

        wx = xr;
        wy = 0;
        xa = bsq * 2 * xr;
        ya = 0;
        thresh = bsq / 4 - bsq * xr;
        loop {
            thresh += ya + asq;
            if thresh >= 0 {
                xa -= bsq * 2;
                thresh -= xa;
                wx -= 1;
            }
            ya += asq * 2;
            wy += 1;
            if ya > xa || (ya == 0 && xa == 0) {
                break;
            }
            self.hline(xc - wx, xc + wx, yc - wy, c);
            self.hline(xc - wx, xc + wx, yc + wy, c);
        }
    }

    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn circ(&mut self, cx: i32, cy: i32, r: i32, col: i32) {
        let cx = cx - self.state.cam_x;
        let cy = cy - self.state.cam_y;
        let c = col as u8;
        if r < 0 {
            return;
        }
        if r == 0 {
            self.set_pixel(cx, cy, c);
            return;
        }
        let mut x = r;
        let mut y = 0i32;
        let mut d = 1 - r;
        while x >= y {
            self.set_pixel(cx + x, cy + y, c);
            self.set_pixel(cx - x, cy + y, c);
            self.set_pixel(cx + x, cy - y, c);
            self.set_pixel(cx - x, cy - y, c);
            self.set_pixel(cx + y, cy + x, c);
            self.set_pixel(cx - y, cy + x, c);
            self.set_pixel(cx + y, cy - x, c);
            self.set_pixel(cx - y, cy - x, c);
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
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, col: i32) {
        let mut x0 = x0 - self.state.cam_x;
        let mut y0 = y0 - self.state.cam_y;
        let x1 = x1 - self.state.cam_x;
        let y1 = y1 - self.state.cam_y;
        let c = col as u8;

        // Strip clipping: skip if both endpoints are outside strip range.
        // Full-height diagonals (Celeste's/BloodMoon's wipe transitions —
        // a straight line from native row 0 to 127) always overlap *some*
        // part of every strip, so this whole-line check alone can't skip
        // them; see the per-step clipping below for the part that does.
        let (vis_min, vis_max) = if let Some(t) = self.target.as_ref() {
            t.visible_native_y_range()
        } else {
            (0, H as i32)
        };
        let min_y = y0.min(y1);
        let max_y = y0.max(y1);
        if max_y < vis_min || min_y >= vis_max {
            return;
        }

        let dx = (x1 - x0).abs();
        let dy = (y1 - y0).abs();
        if dx == 0 && dy == 0 {
            self.set_pixel(x0, y0, c);
            return;
        }
        let sx: i32 = if x0 < x1 { 1 } else { -1 };
        let sy: i32 = if y0 < y1 { 1 } else { -1 };
        let mut err = dx - dy;

        loop {
            if y0 >= vis_min && y0 < vis_max {
                self.set_pixel(x0, y0, c);
            } else if (sy > 0 && y0 >= vis_max) || (sy < 0 && y0 < vis_min) {
                // `y0` moves monotonically in the `sy` direction every
                // step (never reverses), so once it's past the visible
                // range on the *far* side, it can never re-enter — the
                // rest of this line (e.g. a wipe diagonal spanning the
                // whole native height) can't produce anything visible in
                // the current strip. Skips both the draw *and* every
                // remaining step, not just the draw — the earlier
                // whole-line check only rules out lines that never touch
                // the range at all, not the part of one that already has
                // and is now past it.
                break;
            }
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

    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn print(&mut self, text: &str, x: i32, y: i32, col: i32) {
        let c = col as u8 & 15;
        let start_x = x - self.state.cam_x;
        let mut cx = start_x;
        let mut cy = y - self.state.cam_y;
        // Strip clipping: text is 8px tall; skip if entirely outside.
        // Approximate for multi-line text (based on the first line only) —
        // cheap to compute and multi-line print calls in this codebase are
        // always small on-screen text boxes, never split across a strip
        // boundary in practice.
        if let Some(t) = self.target.as_ref() {
            let (vis_min, vis_max) = t.visible_native_y_range();
            if cy + 8 <= vis_min || cy >= vis_max {
                return;
            }
        }
        for &ch in text.as_bytes() {
            // PICO-8's real `print()` treats `\n` as a line break (reset
            // x, advance y by one character row), not a printable glyph —
            // multi-line text (NPC dialogue, item pickup messages) all
            // uses literal `\n` in this codebase, so drawing it as a
            // garbage glyph lookup (as an earlier version here did, with
            // no `\n` handling at all) corrupted every multi-line string.
            if ch == b'\n' {
                cx = start_x;
                cy += 6;
                continue;
            }
            let ch = ch & 0x7F;
            let font_y = (ch / 16) as usize * 8;
            // Bounds-check font_y against font bitmap height
            if font_y + 8 <= data::FONT_H {
                for py in 0..8 {
                    let mut row = data::font_row(ch, py);
                    while row != 0 {
                        let px = row.trailing_zeros() as i32;
                        self.set_pixel(cx + px, cy + py as i32, c);
                        row &= row - 1;
                    }
                }
            }
            cx += 4;
        }
    }

    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn print_outlined(&mut self, text: &str, x: i32, y: i32, col: i32, outline_col: i32) {
        let start_x = x - self.state.cam_x;
        let fg = col as u8 & 15;
        let outline = outline_col as u8 & 15;
        let visible = self
            .target
            .as_ref()
            .map(ScreenTarget::visible_native_y_range);

        let mut cx = start_x;
        let mut cy = y - self.state.cam_y;
        for &ch in text.as_bytes() {
            if ch == b'\n' {
                cx = start_x;
                cy += 6;
                continue;
            }
            let ch = ch & 0x7f;
            if let Some((visible_y0, visible_y1)) = visible
                // Outline reaches one pixel beyond the 8px glyph body.
                // Keep glyph in pass when only that border intersects this
                // strip; fill_run clips individual pixels to target rows.
                && (cy + 9 <= visible_y0 || cy > visible_y1)
            {
                cx += 4;
                continue;
            }
            let font_y = (ch / 16) as usize * 8;
            if font_y + 8 > data::FONT_H {
                cx += 4;
                continue;
            }

            let glyph: [u8; 8] = core::array::from_fn(|py| data::font_row(ch, py));
            // PICO-8 outlines entire print string before drawing foreground.
            // Keep these passes separate: neighboring glyph outlines must not
            // paint over foreground pixels from earlier glyphs.
            for (py, &row) in glyph.iter().enumerate() {
                for px in 0..8 {
                    if row & (1 << px) != 0 {
                        for dy in -1..=1 {
                            for dx in -1..=1 {
                                self.set_pixel(cx + px + dx, cy + py as i32 + dy, outline);
                            }
                        }
                    }
                }
            }
            cx += 4;
        }

        cx = start_x;
        cy = y - self.state.cam_y;
        for &ch in text.as_bytes() {
            if ch == b'\n' {
                cx = start_x;
                cy += 6;
                continue;
            }
            let ch = ch & 0x7f;
            let font_y = (ch / 16) as usize * 8;
            if font_y + 8 <= data::FONT_H {
                let glyph = core::array::from_fn(|py| data::font_row(ch, py));
                self.draw_glyph_rows(&glyph, cx, cy, fg);
            }
            cx += 4;
        }
    }

    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn map(&mut self, mx: i32, my: i32, tx: i32, ty: i32, mw: i32, mh: i32, mask: i32) {
        let Some(m) = self.map_data else {
            debug_assert!(false, "map() called without with_map() configured");
            return;
        };
        // Compute which tile rows are visible in this strip so we can
        // skip entire rows of tiles whose 8-pixel height falls outside
        // the visible native-Y range.
        let (vis_min, vis_max) = if let Some(t) = self.target.as_ref() {
            t.visible_native_y_range()
        } else {
            (0, H as i32)
        };
        let cam_y = self.state.cam_y;
        for cy in 0..mh {
            // Tile row occupies native rows [ty + cy*8 - cam_y, ty + cy*8 + 8 - cam_y)
            let tile_y_top = ty + cy * 8 - cam_y;
            if tile_y_top + 8 <= vis_min || tile_y_top >= vis_max {
                continue;
            }
            for cx in 0..mw {
                let tile = m.tile_at(mx + cx, my + cy);
                if tile <= 0 {
                    continue;
                }
                let flags = m.flags_raw(tile);
                if mask == 0 || (flags as i32 & mask) != 0 {
                    self.spr(tile, tx + cx * 8, ty + cy * 8, 1, 1, false, false);
                }
            }
        }
    }

    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn visible_y_range(&self) -> (i32, i32) {
        self.target
            .as_ref()
            .map_or((0, H as i32), ScreenTarget::visible_native_y_range)
    }

    // ── Palette ─────────────────────────────────────────────────────────

    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn pal(&mut self, a: i32, b: i32) {
        // `a` (the color being drawn) is always a standard 0-15 index;
        // `b` (the remap target) can additionally be 16-31 to reach
        // PICO-8's secondary/hidden screen palette — see
        // `data::PALETTE_RGB444_DARK`'s doc comment.
        if (0..16).contains(&a) && (0..32).contains(&b) {
            self.state.palette[a as usize] = b as u8;
        }
    }

    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn palt(&mut self, color: i32, transparent: bool) {
        if (0..16).contains(&color) {
            self.state.transparent[color as usize] = transparent;
        }
    }

    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn pal_reset(&mut self) {
        for (i, color) in self.state.palette.iter_mut().enumerate() {
            *color = i as u8;
        }
        // Real PICO-8's bare `pal()` resets transparency to system defaults
        // too (only color 0 transparent), not just color remapping.
        self.state.transparent = [
            true, false, false, false, false, false, false, false, false, false, false, false,
            false, false, false, false,
        ];
    }

    // ── Camera ──────────────────────────────────────────────────────────

    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn camera(&mut self, x: i32, y: i32) {
        self.state.cam_x = x;
        self.state.cam_y = y;
    }

    // ── Data ────────────────────────────────────────────────────────────

    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn mget(&self, x: i32, y: i32) -> i32 {
        let Some(m) = self.map_data else {
            debug_assert!(false, "mget() called without with_map() configured");
            return 0;
        };
        m.tile_at(x, y)
    }

    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn fget(&self, tile: i32, flag: i32) -> bool {
        let Some(m) = self.map_data else {
            debug_assert!(false, "fget() called without with_map() configured");
            return false;
        };
        m.flags_raw(tile) & (1 << flag) != 0
    }

    // ── Input ───────────────────────────────────────────────────────────

    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn btn(&self, b: i32) -> bool {
        if (0..6).contains(&b) {
            self.state.buttons & (1 << b) != 0
        } else {
            false
        }
    }

    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn music(&mut self, track: i32, fade: i32, mask: i32) {
        self.state.push_audio_event(Pico8AudioEvent::Music {
            track: track as i16,
            fade: fade as i16,
            mask: mask as i16,
        });
    }

    #[no_panic]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".pico8_ramfunc"))]
    fn sfx(&mut self, id: i32) {
        if let Ok(id) = u8::try_from(id) {
            self.state.push_audio_event(Pico8AudioEvent::Sfx(id));
        }
    }
}

// ── Tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny synthetic sprite sheet (one row of sprites, 128×8px) used by
    /// every sprite-drawing test — deliberately *not* any real game's
    /// asset, since this module has no game-specific data of its own to
    /// depend on. Sprite 0 and sprite 2 are solid blocks of color 7;
    /// sprite 1 (and everything else) is color 0 (transparent by
    /// default). Two solid sprites, not one, because `map()`/`mget()`'s
    /// map tests need a *nonzero* tile id that's still visible — `map()`
    /// always treats tile id 0 as empty regardless of what sprite 0
    /// actually contains, so sprite 0 alone can't be used as that tile's
    /// sprite.
    const TEST_GFX: [u8; GFX_ROW_BYTES * 8] = {
        let mut data = [0u8; GFX_ROW_BYTES * 8];
        let mut row = 0;
        while row < 8 {
            // Sprite 0 (sx=0, sx/2=0 bytes into the row).
            data[row * GFX_ROW_BYTES] = 0x77;
            data[row * GFX_ROW_BYTES + 1] = 0x77;
            data[row * GFX_ROW_BYTES + 2] = 0x77;
            data[row * GFX_ROW_BYTES + 3] = 0x77;
            // Sprite 2 (sx=16, sx/2=8 bytes into the row).
            data[row * GFX_ROW_BYTES + 8] = 0x77;
            data[row * GFX_ROW_BYTES + 9] = 0x77;
            data[row * GFX_ROW_BYTES + 10] = 0x77;
            data[row * GFX_ROW_BYTES + 11] = 0x77;
            row += 1;
        }
        data
    };

    /// A tiny synthetic 2×2 tile map (tile 2 solid, tile 0 empty) used by
    /// the `map`/`mget`/`fget` tests.
    const TEST_MAP_CELLS: [u8; 4] = [2, 0, 0, 2];
    const TEST_MAP_FLAGS: [u8; 3] = [0, 0, 0b1]; // tile 2: bit 0 set, others clear

    const RAW_CART_GFX: [u8; GFX_ROW_BYTES * 8] = {
        let mut data = [0u8; GFX_ROW_BYTES * 8];
        let mut row = 0;
        while row < 8 {
            data[row * GFX_ROW_BYTES] = 0x12;
            row += 1;
        }
        data
    };

    /// Build a `Pico8State` + native (scale=1, crop=0) `ScreenTarget` over
    /// `buf`, and a `Pico8Screen` wrapping both — the test-friendly setup
    /// where native pixel `(x, y)` maps 1:1 to `supren_render::raw_pixels::read_color_bytes(&buf[y], x)`.
    fn native_screen<'a>(state: &'a mut Pico8State, buf: &'a mut [PixelRow]) -> Pico8Screen<'a> {
        Pico8Screen::with_target(
            state,
            ScreenTarget {
                buf,
                origin_x: 0,
                origin_y: 0,
                scale: 1,
                crop_x: 0,
                native_h: H as i32,
            },
        )
    }

    /// Read back the color index a native-space pixel was drawn with, by
    /// reverse-mapping its stored RGB444 bytes through the palette table.
    /// Panics if the stored bytes don't match any palette entry (drawing
    /// always goes through the palette, so this always succeeds in tests).
    fn pixel_color(buf: &[PixelRow], x: usize, y: usize) -> u8 {
        let rgb = u16::from_be_bytes(supren_render::raw_pixels::read_color_bytes(&buf[y], x));
        data::PALETTE_RGB444
            .iter()
            .position(|c| c == rgb)
            .unwrap_or_else(|| panic!("pixel ({x},{y}) = {rgb:#06x} not in palette")) as u8
    }

    #[test]
    fn new_screen_is_black() {
        let buf = [[[0u8; 3]; (240) / 2]; H];
        assert!(crate::plugin::test_rows::pixels(&buf).all(|px| px == [0, 0]));
        assert_eq!(data::PALETTE_RGB444.get(0), 0);
    }

    #[test]
    fn pal_swap_affects_drawing() {
        let mut state = Pico8State::new();
        let mut buf = [[[0u8; 3]; (240) / 2]; H];
        let mut s = native_screen(&mut state, &mut buf);
        s.pal(7, 8); // white → red
        s.rectfill(0, 0, 0, 0, 7);
        assert_eq!(pixel_color(&buf, 0, 0), 8); // stored as red
    }

    #[test]
    fn raw_cart_gfx_reads_low_nibble_as_left_pixel() {
        let mut state = Pico8State::new();
        let mut buf = [[[0u8; 3]; (240) / 2]; H];
        native_screen(&mut state, &mut buf)
            .with_gfx(&RAW_CART_GFX)
            .with_raw_cart_gfx()
            .spr(0, 0, 0, 1, 1, false, false);
        assert_eq!(pixel_color(&buf, 0, 0), 2);
        assert_eq!(pixel_color(&buf, 1, 0), 1);
    }

    #[test]
    fn rectfill_accepts_reversed_corners() {
        let mut state = Pico8State::new();
        let mut buf = [[[0u8; 3]; (240) / 2]; H];
        let mut s = native_screen(&mut state, &mut buf);
        s.rectfill(100, 20, 60, 10, 8);
        assert_eq!(pixel_color(&buf, 60, 10), 8);
        assert_eq!(pixel_color(&buf, 100, 20), 8);
    }

    #[test]
    fn pal_reset_restores_identity() {
        let mut state = Pico8State::new();
        let mut buf = [[[0u8; 3]; (240) / 2]; H];
        let mut s = native_screen(&mut state, &mut buf);
        s.pal(7, 8);
        s.pal_reset();
        s.rectfill(0, 0, 0, 0, 7);
        assert_eq!(pixel_color(&buf, 0, 0), 7);
    }

    #[test]
    fn camera_offsets_drawing() {
        let mut state = Pico8State::new();
        let mut buf = [[[0u8; 3]; (240) / 2]; H];
        let mut s = native_screen(&mut state, &mut buf);
        s.camera(10, 20);
        s.rectfill(10, 20, 10, 20, 5); // should land at pixel (0,0)
        assert_eq!(pixel_color(&buf, 0, 0), 5);
        assert_eq!(
            supren_render::raw_pixels::read_color_bytes(&buf[0], 1),
            [0, 0]
        ); // next pixel untouched
    }

    #[test]
    fn rectfill_clips() {
        let mut state = Pico8State::new();
        let mut buf = [[[0u8; 3]; (240) / 2]; H];
        let mut s = native_screen(&mut state, &mut buf);
        // Should not panic — just clips
        s.rectfill(-10, -10, 200, 200, 1);
        assert_eq!(pixel_color(&buf, 0, 0), 1);
        assert_eq!(pixel_color(&buf, W - 1, H - 1), 1);
    }

    #[test]
    fn spr_draws_with_transparency() {
        let mut state = Pico8State::new();
        let mut buf = [[[0u8; 3]; (240) / 2]; H];
        {
            let mut s = native_screen(&mut state, &mut buf).with_gfx(&TEST_GFX);
            s.rectfill(0, 0, 7, 7, 5); // fill background
            s.spr(1, 0, 0, 1, 1, false, false); // sprite 1: all-zero, i.e. transparent
        }
        // Sprite 1 is fully transparent in TEST_GFX, so the background fill
        // must remain untouched.
        assert_eq!(pixel_color(&buf, 0, 0), 5);
        {
            let mut s = native_screen(&mut state, &mut buf).with_gfx(&TEST_GFX);
            s.spr(0, 0, 0, 1, 1, false, false); // sprite 0: solid color 7
        }
        assert_eq!(pixel_color(&buf, 0, 0), 7);
    }

    #[test]
    fn line_horizontal() {
        let mut state = Pico8State::new();
        let mut buf = [[[0u8; 3]; (240) / 2]; H];
        let mut s = native_screen(&mut state, &mut buf);
        s.line(0, 0, 5, 0, 3);
        for x in 0..=5 {
            assert_eq!(pixel_color(&buf, x, 0), 3, "pixel at x={x}");
        }
        assert_eq!(
            supren_render::raw_pixels::read_color_bytes(&buf[0], 6),
            [0, 0]
        );
    }

    #[test]
    fn line_vertical() {
        let mut state = Pico8State::new();
        let mut buf = [[[0u8; 3]; (240) / 2]; H];
        let mut s = native_screen(&mut state, &mut buf);
        s.line(0, 0, 0, 5, 4);
        for y in 0..=5 {
            assert_eq!(pixel_color(&buf, 0, y), 4, "pixel at y={y}");
        }
        assert_eq!(
            supren_render::raw_pixels::read_color_bytes(&buf[6], 0),
            [0, 0]
        );
    }

    #[test]
    fn circfill_r1_pattern() {
        let mut state = Pico8State::new();
        let mut buf = [[[0u8; 3]; (240) / 2]; H];
        let mut s = native_screen(&mut state, &mut buf);
        s.circfill(4, 4, 1, 7);
        // Center
        assert_eq!(pixel_color(&buf, 4, 4), 7);
        // Cardinal neighbors
        assert_eq!(pixel_color(&buf, 3, 4), 7);
        assert_eq!(pixel_color(&buf, 5, 4), 7);
        assert_eq!(pixel_color(&buf, 4, 3), 7);
        assert_eq!(pixel_color(&buf, 4, 5), 7);
        // Diagonal should not be set
        assert_eq!(pixel_color(&buf, 3, 3), 0);
    }

    #[test]
    fn button_state() {
        let mut state = Pico8State::new();
        assert!(!Pico8Screen::state_only(&mut state).btn(4));
        state.set_button(4, true);
        assert!(Pico8Screen::state_only(&mut state).btn(4));
        state.set_button(4, false);
        assert!(!Pico8Screen::state_only(&mut state).btn(4));
    }

    #[test]
    fn print_basic() {
        let mut state = Pico8State::new();
        let mut buf = [[[0u8; 3]; (240) / 2]; H];
        let mut s = native_screen(&mut state, &mut buf);
        s.print("A", 0, 0, 7);
        // At least some pixels should be drawn for the letter 'A'
        let drawn = crate::plugin::test_rows::pixels(&buf)
            .filter(|px| *px != [0, 0])
            .count();
        assert!(drawn > 0, "Expected 'A' to draw some pixels");
    }

    #[test]
    fn print_newline_starts_a_new_line_instead_of_drawing_a_glyph() {
        let mut state = Pico8State::new();
        let mut buf = [[[0u8; 3]; (240) / 2]; H];
        let mut s = native_screen(&mut state, &mut buf);
        s.print("A\nB", 0, 0, 7);
        // 'A' starts at row 0, 'B' starts six pixels lower —
        // an earlier version had no `\n` handling at all, drawing a
        // garbage glyph for the byte instead and never advancing to a
        // second line, so every multi-line string (all NPC dialogue and
        // item pickup messages in PicoZelda) rendered corrupted.
        let row0_drawn = (0..8).any(|y| (0..16).any(|x| pixel_color(&buf, x, y) == 7));
        let row1_drawn = (6..14).any(|y| (0..16).any(|x| pixel_color(&buf, x, y) == 7));
        assert!(row0_drawn, "'A' should draw on the first line");
        assert!(
            row1_drawn,
            "'B' should draw on the second line, not overlap 'A'"
        );
    }

    #[test]
    fn outlined_lowercase_top_right_pixels_are_preserved() {
        let mut state = Pico8State::new();
        let mut buf = [[[0u8; 3]; (240) / 2]; H];
        let mut s = native_screen(&mut state, &mut buf);
        s.rectfill(0, 0, 127, 127, 7);
        s.print_outlined("hold z-heal", 4, 48, 7, 0);
        assert_eq!(data::font_row(b'd', 0) & 0x03, 0x03);

        // Top-right outline pixels for d, z, and l. These are easy to lose
        // when outline generation is clipped to a glyph cell.
        assert_eq!(pixel_color(&buf, 18, 47), 0);
        assert_eq!(pixel_color(&buf, 27, 47), 0);
        assert_eq!(pixel_color(&buf, 45, 47), 0);
    }

    #[test]
    fn map_draws_tiles_from_injected_map_data() {
        let mut state = Pico8State::new();
        let mut buf = [[[0u8; 3]; (240) / 2]; H];
        let mut s = native_screen(&mut state, &mut buf)
            .with_gfx(&TEST_GFX)
            .with_map(&TEST_MAP_CELLS, &TEST_MAP_FLAGS, 2, 2);
        // TEST_MAP_CELLS is [2,0 / 0,2] -- tile 2 (solid color-7 sprite) at
        // (0,0) and (1,1), tile 0 (empty) elsewhere.
        s.map(0, 0, 0, 0, 2, 2, 0);
        assert_eq!(pixel_color(&buf, 0, 0), 7, "tile (0,0) is sprite 2");
        assert_eq!(pixel_color(&buf, 8, 8), 7, "tile (1,1) is sprite 2");
        assert_eq!(pixel_color(&buf, 8, 0), 0, "tile (1,0) is empty");
    }

    #[test]
    fn mget_fget_read_injected_map_data() {
        let mut state = Pico8State::new();
        let s =
            Pico8Screen::state_only(&mut state).with_map(&TEST_MAP_CELLS, &TEST_MAP_FLAGS, 2, 2);
        assert_eq!(s.mget(0, 0), 2);
        assert_eq!(s.mget(1, 0), 0);
        assert_eq!(s.mget(5, 5), 0, "out of bounds reads 0");
        assert!(s.fget(2, 0), "tile 2 has flag 0 set");
        assert!(!s.fget(0, 0), "tile 0 has no flags set");
    }

    #[test]
    #[should_panic(expected = "with_map()")]
    fn mget_without_with_map_panics_instead_of_silently_reading_empty() {
        let mut state = Pico8State::new();
        let s = Pico8Screen::state_only(&mut state);
        let _ = s.mget(0, 0);
    }

    #[test]
    fn state_only_screen_never_panics_on_draw_calls() {
        // `update()` never calls a drawing primitive in practice, but the
        // no-target path must still be safe if it ever did.
        let mut state = Pico8State::new();
        let mut s = Pico8Screen::state_only(&mut state);
        s.rectfill(0, 0, 10, 10, 1);
        s.spr(0, 0, 0, 1, 1, false, false);
        s.line(0, 0, 5, 5, 1);
        s.circfill(4, 4, 3, 1);
        s.print("hi", 0, 0, 1);
    }

    #[test]
    fn sspr_matches_spr_for_same_region() {
        // sspr(0, 0, 8, 8, dx, dy) should produce the same result as spr(0, dx, dy, ...)
        let mut state1 = Pico8State::new();
        let mut buf1 = [[[0u8; 3]; (240) / 2]; H];
        native_screen(&mut state1, &mut buf1)
            .with_gfx(&TEST_GFX)
            .spr(0, 0, 0, 1, 1, false, false);

        let mut state2 = Pico8State::new();
        let mut buf2 = [[[0u8; 3]; (240) / 2]; H];
        native_screen(&mut state2, &mut buf2)
            .with_gfx(&TEST_GFX)
            .sspr(0, 0, 8, 8, 0, 0, 8, 8, false, false);

        assert_eq!(&buf1[..], &buf2[..]);
    }

    #[test]
    fn sspr_respects_camera() {
        let mut state = Pico8State::new();
        let mut buf = [[[0u8; 3]; (240) / 2]; H];
        let mut s = native_screen(&mut state, &mut buf).with_gfx(&TEST_GFX);
        s.camera(5, 5);
        s.sspr(0, 0, 8, 8, 5, 5, 8, 8, false, false); // should draw at native (0,0)

        let mut state2 = Pico8State::new();
        let mut buf2 = [[[0u8; 3]; (240) / 2]; H];
        native_screen(&mut state2, &mut buf2)
            .with_gfx(&TEST_GFX)
            .sspr(0, 0, 8, 8, 0, 0, 8, 8, false, false);

        assert_eq!(&buf[..], &buf2[..]);
    }

    #[test]
    fn sspr_stretches_source_into_a_larger_destination() {
        // An 8x8 source stretched to 16x16 must nearest-neighbor-sample:
        // each source pixel becomes a 2x2 block at the destination.
        let mut state = Pico8State::new();
        let mut buf = [[[0u8; 3]; (240) / 2]; H];
        let mut s = native_screen(&mut state, &mut buf).with_gfx(&TEST_GFX);
        s.sspr(0, 0, 8, 8, 0, 0, 16, 16, false, false);
        // sprite 0's top-left source pixel and its 2x2 destination block
        // must all match spr(0,...)'s single top-left pixel color.
        let mut state2 = Pico8State::new();
        let mut buf2 = [[[0u8; 3]; (240) / 2]; H];
        native_screen(&mut state2, &mut buf2)
            .with_gfx(&TEST_GFX)
            .spr(0, 0, 0, 1, 1, false, false);
        let px = |buf: &[PixelRow], x: usize, y: usize| {
            supren_render::raw_pixels::read_color_bytes(&buf[y], x)
        };
        assert_eq!(px(&buf, 0, 0), px(&buf2, 0, 0));
        assert_eq!(px(&buf, 1, 0), px(&buf2, 0, 0));
        assert_eq!(px(&buf, 0, 1), px(&buf2, 0, 0));
        assert_eq!(px(&buf, 1, 1), px(&buf2, 0, 0));
    }

    #[test]
    fn sspr_shrinks_source_into_a_smaller_destination() {
        // A downscale must not panic and must stay within bounds.
        let mut state = Pico8State::new();
        let mut buf = [[[0u8; 3]; (240) / 2]; H];
        native_screen(&mut state, &mut buf)
            .with_gfx(&TEST_GFX)
            .sspr(0, 0, 16, 16, 0, 0, 8, 8, false, false);
    }

    #[test]
    fn scaled_and_cropped_target_maps_pixels_correctly() {
        // scale=2, crop_x=1: native x in [1, W-2) maps to dest columns
        // starting at (x - 1) * 2; native (1, 0) should land at dest (0, 0)
        // and cover a 2x2 block.
        const DEST_H: usize = H * 2;
        let mut state = Pico8State::new();
        let mut buf = [[[0u8; 3]; (240) / 2]; DEST_H];
        let mut s = Pico8Screen::with_target(
            &mut state,
            ScreenTarget {
                buf: &mut buf,
                origin_x: 0,
                origin_y: 0,
                scale: 2,
                crop_x: 1,
                native_h: H as i32,
            },
        );
        s.rectfill(1, 0, 1, 0, 7); // native (1,0), the leftmost visible column
        let px = |x: usize, y: usize| {
            u16::from_be_bytes(supren_render::raw_pixels::read_color_bytes(&buf[y], x))
        };
        let white = data::PALETTE_RGB444.get(7);
        assert_eq!(px(0, 0), white);
        assert_eq!(px(1, 0), white);
        assert_eq!(px(0, 1), white);
        assert_eq!(px(1, 1), white);
        assert_eq!(px(2, 0), 0); // next block over untouched
    }
}
