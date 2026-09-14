/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! TIC-80 platform implementation that draws straight into a
//! caller-owned RGB565 destination buffer — same "no intermediate
//! indexed framebuffer" design as `crate::pico8::renderer`, adapted for
//! TIC-80's per-sprite-block packing (see `data`'s module doc) and
//! mutable map.
//!
//! State is split the same way as Celeste's `Pico8State`/`ScreenTarget`
//! for the same reason: [`Tic80State`] (the mutable map, button edge
//! state, frame counter, working palette bytes) persists across the
//! whole session; [`ScreenTarget`] only exists for the duration of one
//! draw pass.

use libm::sqrtf;

use super::data;
use super::tic80::Tic80;

/// The display already matches this exactly (240px wide) — no
/// horizontal crop/scale needed, unlike Celeste's 128×128-into-240 fit.
pub const NATIVE_W: i32 = 240;

/// Extended vertical viewport: TIC-80's own native canvas is only 136px
/// tall, but the display is 320px tall (much taller, relative to width,
/// than TIC-80's own aspect ratio). Per the port plan's Architecture
/// Mapping (a user-approved deviation, not silent reinterpretation):
/// show more of the world vertically instead of letterboxing the full
/// ~184px of unused black bar top and bottom. The game-state-machine
/// phase (7) sizes its `map()` region call and rescales the camera
/// follow-offset constants (`camera::Y_OFFSET`/`Y_FOLLOW_NEAR`/`_FAR`)
/// and the spawn-streaming row margin (`game.rs::spawn_mobs`) to this
/// height instead of TIC-80's native 136.
///
/// **Deliberately smaller than a "fill the whole 320px" value**: total
/// per-frame render cost (`map()` alone touches roughly
/// `NATIVE_W/8 * VISIBLE_H/8` tiles × 64px every single frame, plus
/// every visible mob/effect sprite on top) scales directly with this
/// number — on-device testing at `VISIBLE_H=296` measured ~17fps,
/// unplayable. Dropping to 176 (still noticeably taller than the
/// letterboxed native 136, but a ~40% cut in pixels touched per frame)
/// combined with the `spr`/`plot` hot-path fixes below is the fix —
/// re-tune this number based on further on-device measurement, not
/// aesthetic preference alone.
pub const VISIBLE_H: i32 = 176;

/// Fixed 1× — both dimensions above are already final display pixels.
const FIT_SCALE: i32 = 1;

/// Resolved geometry for centering the extended `VISIBLE_H` viewport in
/// a `display_w`×`display_h` panel. No display-resolution fact is
/// baked into this crate — `display_w`/`display_h` are always
/// caller-supplied plain numbers, same convention as
/// `crate::pico8::renderer::fit_geometry`.
#[derive(Clone, Copy)]
pub struct FitGeometry {
    pub origin_x: i32,
    pub origin_y: i32,
    pub scale: i32,
}

pub fn fit_geometry(display_w: i32, display_h: i32) -> FitGeometry {
    FitGeometry {
        origin_x: (display_w - NATIVE_W * FIT_SCALE) / 2,
        origin_y: (display_h - VISIBLE_H * FIT_SCALE) / 2,
        scale: FIT_SCALE,
    }
}

/// Persistent TIC-80 platform state — the mutable map, button edge
/// state, frame counter (for `map()`'s animated-tile cycling), and
/// working palette bytes (`peek`/`poke`'s day-night/curse effects
/// mutate these; `data::PALETTE_RGB888` stays the untouched original).
pub struct Tic80State {
    map: [u8; data::MAP_W * data::MAP_H],
    buttons: u8,
    prev_buttons: u8,
    frame: u64,
    map_revision: u32,
    palette_bytes: [u8; 48],
    /// Cached RGB565 conversion of `palette_bytes`, refreshed only in
    /// `poke` (the only place `palette_bytes` ever changes) — was
    /// previously re-derived from `palette_bytes` on every single
    /// `plot()` call (a real, measured framerate cost once actual
    /// gameplay was on screen: `map()` alone touches on the order of
    /// 1000+ tiles × 64px every frame). See `poke`'s own doc comment.
    palette_rgb565: [u16; 16],
    palette_rgb565_be: [u16; 16],
}

pub(crate) fn rgb565_from_bytes(r: u8, g: u8, b: u8) -> u16 {
    ((r as u16 >> 3) << 11) | ((g as u16 >> 2) << 5) | (b as u16 >> 3)
}

impl Tic80State {
    pub unsafe fn init_in_place(destination: *mut Self) {
        unsafe {
            for (i, value) in data::MAP_DATA.iter().enumerate() {
                core::ptr::addr_of_mut!((*destination).map[i]).write(*value);
            }
            core::ptr::addr_of_mut!((*destination).buttons).write(0);
            core::ptr::addr_of_mut!((*destination).prev_buttons).write(0);
            core::ptr::addr_of_mut!((*destination).frame).write(0);
            core::ptr::addr_of_mut!((*destination).map_revision).write(0);
            for (i, &(r, g, b)) in data::PALETTE_RGB888.iter().enumerate() {
                core::ptr::addr_of_mut!((*destination).palette_bytes[i * 3]).write(r);
                core::ptr::addr_of_mut!((*destination).palette_bytes[i * 3 + 1]).write(g);
                core::ptr::addr_of_mut!((*destination).palette_bytes[i * 3 + 2]).write(b);
                let rgb = rgb565_from_bytes(r, g, b);
                core::ptr::addr_of_mut!((*destination).palette_rgb565[i]).write(rgb);
                core::ptr::addr_of_mut!((*destination).palette_rgb565_be[i]).write(rgb.to_be());
            }
        }
    }

    pub fn new() -> Self {
        let mut palette_bytes = [0u8; 48];
        let mut palette_rgb565 = [0u16; 16];
        let mut palette_rgb565_be = [0u16; 16];
        for (i, &(r, g, b)) in data::PALETTE_RGB888.iter().enumerate() {
            palette_bytes[i * 3] = r;
            palette_bytes[i * 3 + 1] = g;
            palette_bytes[i * 3 + 2] = b;
            palette_rgb565[i] = rgb565_from_bytes(r, g, b);
            palette_rgb565_be[i] = palette_rgb565[i].to_be();
        }
        Self {
            map: *data::MAP_DATA,
            buttons: 0,
            prev_buttons: 0,
            frame: 0,
            map_revision: 0,
            palette_bytes,
            palette_rgb565,
            palette_rgb565_be,
        }
    }

    /// Set the raw button bitmask for this frame. Call once per frame,
    /// before `handle_input`/game update logic reads `btn`/`btnp` — the
    /// previous call's bitmask becomes `btnp`'s "was it already held"
    /// reference.
    pub fn set_buttons_raw(&mut self, raw: u8) {
        self.prev_buttons = self.buttons;
        self.buttons = raw;
    }

    pub(crate) fn map_revision(&self) -> u32 {
        self.map_revision
    }

    pub(crate) fn palette_signature(&self) -> u32 {
        let mut hash = 0x811c9dc5u32;
        for &color in &self.palette_rgb565 {
            hash ^= color as u32;
            hash = hash.wrapping_mul(0x01000193);
        }
        hash
    }

    #[inline]
    fn color_rgb565(&self, idx: i32) -> u16 {
        self.palette_rgb565[(idx & 15) as usize]
    }
}

impl Default for Tic80State {
    fn default() -> Self {
        Self::new()
    }
}

/// Where and how [`Tic80Screen`] writes pixels for one draw pass — same
/// shape/semantics as `crate::pico8::renderer::ScreenTarget` (`crop_x` is
/// always 0 here since `NATIVE_W` already matches the display exactly,
/// kept only so the two renderers' blit math stays structurally
/// parallel).
pub struct ScreenTarget<'a> {
    pub buf: &'a mut [u8],
    pub stride_px: usize,
    pub origin_x: i32,
    pub origin_y: i32,
    pub scale: i32,
}

impl ScreenTarget<'_> {
    /// Range of native-space Y rows that can produce visible output in
    /// this strip buffer. Returns `(min_y, max_y)` — rows in
    /// `min_y..max_y` may land inside the buffer; rows outside can be
    /// skipped without any pixel-level bounds checks.
    #[inline]
    fn visible_y_range(&self) -> (i32, i32) {
        let buf_h = (self.buf.len() / (self.stride_px * 2).max(1)) as i32;
        let min_y = if self.origin_y >= 0 {
            0
        } else {
            ((-self.origin_y) / self.scale).max(0)
        };
        let max_y = ((buf_h - self.origin_y + self.scale - 1) / self.scale).min(VISIBLE_H);
        (min_y, max_y)
    }
}

/// TIC-80 platform implementation for one `update()` or `draw()` call.
/// Binds a persistent [`Tic80State`] to an optional [`ScreenTarget`] —
/// see the module doc comment for why the target is optional.
pub struct Tic80Screen<'a> {
    state: &'a mut Tic80State,
    target: Option<ScreenTarget<'a>>,
}

impl<'a> Tic80Screen<'a> {
    /// For a physics/logic-only tick with no drawing primitive calls.
    pub fn state_only(state: &'a mut Tic80State) -> Self {
        Self {
            state,
            target: None,
        }
    }

    /// For an actual draw pass, writing into `target`.
    pub fn with_target(state: &'a mut Tic80State, target: ScreenTarget<'a>) -> Self {
        Self {
            state,
            target: Some(target),
        }
    }

    /// Plot one native-space pixel (already palette-resolved to a
    /// concrete index, not `-1`/transparent), applying the target's
    /// outer fit-scale. A no-op if there's no target (`state_only`) or
    /// the pixel falls outside `NATIVE_W`×`VISIBLE_H`.
    fn plot(&mut self, x: i32, y: i32, color_idx: i32) {
        if x < 0 || y < 0 || x >= NATIVE_W || y >= VISIBLE_H {
            return;
        }
        let Some(t) = self.target.as_mut() else {
            return;
        };
        let rgb = self.state.color_rgb565(color_idx);
        let bytes = rgb.to_be_bytes();
        // `scale` is 1 for essentially every pixel drawn during actual
        // gameplay (map tiles, mobs, projectiles, HUD bars) — only a
        // handful of menu/HUD title strings use 2x/4x. Skipping the
        // nested scale loop for the overwhelmingly common case matters:
        // this function is the single hottest call in the renderer
        // (`map()` alone invokes it for every pixel of every visible
        // tile, on the order of tens of thousands of calls per frame).
        if t.scale == 1 {
            let row = t.origin_y + y;
            if row < 0 {
                return;
            }
            let px = t.origin_x + x;
            if px < 0 {
                return;
            }
            let off = row as usize * (t.stride_px * 2) + px as usize * 2;
            if off + 2 <= t.buf.len() {
                t.buf[off] = bytes[0];
                t.buf[off + 1] = bytes[1];
            }
            return;
        }
        let stride_bytes = t.stride_px * 2;
        let dst_x0 = t.origin_x + x * t.scale;
        let dst_y0 = t.origin_y + y * t.scale;
        for sy in 0..t.scale {
            let row = dst_y0 + sy;
            if row < 0 {
                continue;
            }
            let row_off = row as usize * stride_bytes;
            for sx in 0..t.scale {
                let px = dst_x0 + sx;
                if px < 0 {
                    continue;
                }
                let off = row_off + px as usize * 2;
                if off + 2 <= t.buf.len() {
                    t.buf[off] = bytes[0];
                    t.buf[off + 1] = bytes[1];
                }
            }
        }
    }

    /// Fill a native-space horizontal run `x0..=x1` (caller-guaranteed
    /// `x0 <= x1`) at row `y` — used by `rect`/`cls`/`circ`'s scanlines.
    /// `cls` alone calls this once per row of the *entire* visible
    /// canvas, every single frame, unconditionally — looping `plot()`
    /// per pixel there meant redoing its bounds-check/target-unwrap/
    /// scale-check on all ~42,000 pixels every frame for what's always
    /// a single flat color. The `scale == 1` fast path resolves the
    /// target/color/row bounds once per *row* instead, then writes the
    /// clamped byte range directly — same "hoist the constant-per-call
    /// work out of the pixel loop" idea as `spr`'s fast paths.
    fn fill_run(&mut self, x0: i32, x1: i32, y: i32, color_idx: i32) {
        if !(0..VISIBLE_H).contains(&y) {
            return;
        }
        let x0 = x0.max(0);
        let x1 = x1.min(NATIVE_W - 1);
        if x0 > x1 {
            return;
        }
        let Some(t) = self.target.as_mut() else {
            return;
        };
        if t.scale == 1 {
            let row = t.origin_y + y;
            if row < 0 {
                return;
            }
            let stride_bytes = t.stride_px * 2;
            let row_off = row as usize * stride_bytes;
            let px0 = (t.origin_x + x0).max(0);
            let px1 = t.origin_x + x1;
            if px1 < px0 {
                return;
            }
            let bytes = self.state.color_rgb565(color_idx).to_be_bytes();
            let start = row_off + px0 as usize * 2;
            let end_excl = row_off + (px1 as usize + 1) * 2;
            let end_excl = end_excl.min(t.buf.len());
            let mut i = start;
            while i + 2 <= end_excl {
                t.buf[i] = bytes[0];
                t.buf[i + 1] = bytes[1];
                i += 2;
            }
            return;
        }
        for x in x0..=x1 {
            self.plot(x, y, color_idx);
        }
    }
}

/// One 8×8 source pixel lookup, applying flip/rotate — only exact for
/// the single-tile case (`w == h == 1`); multi-cell blits with a
/// non-zero rotate are never exercised in practice (verified: neither
/// of the two multi-cell `spr` call sites in `balmung.lua` pass a
/// non-zero rotate), so multi-cell rotate is intentionally not
/// supported (documented simplification, not a fidelity gap for
/// anything this game actually draws).
fn tile_source_xy(dx: i32, dy: i32, flip: i32, rotate: i32) -> (i32, i32) {
    let (mut x, mut y) = (dx, dy);
    if flip & 1 != 0 {
        x = 7 - x;
    }
    if flip & 2 != 0 {
        y = 7 - y;
    }
    // Undo `rotate` quarter-turns (each forward CW turn maps
    // (sx,sy) -> (7-sy,sx); the inverse is (x,y) -> (y,7-x)).
    for _ in 0..(rotate.rem_euclid(4)) {
        let (nx, ny) = (y, 7 - x);
        x = nx;
        y = ny;
    }
    (x, y)
}

impl Tic80 for Tic80Screen<'_> {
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
    ) {
        if !(0..512).contains(&id) || w <= 0 || h <= 0 || scale <= 0 {
            return;
        }
        // Strip clipping: skip the entire sprite if none of its rows
        // fall within the strip buffer's visible native-Y range.
        if let Some(t) = self.target.as_ref() {
            let (vis_min, vis_max) = t.visible_y_range();
            let sprite_h = 8 * h * scale;
            if y + sprite_h <= vis_min || y >= vis_max {
                return;
            }
        }
        let single_tile = w == 1 && h == 1;

        // Fast path: single 8x8 cell, no rotate (any flip) — every
        // `map()` tile takes this (its own `spr` call always passes
        // `flip=0,rotate=0,w=1,h=1`), plus every mob/player/effect
        // sprite that doesn't need a 90-degree rotation (in practice,
        // that's all of them — see `tile_source_xy`'s doc comment).
        // `flip` only mirrors within the same 8x8 cell for a
        // single-tile blit, so bank/local-id resolution and the
        // sub-cell being read are both constant across the whole
        // block regardless of `flip`'s value — doing that resolution
        // once here instead of redundantly on every one of the 64
        // pixels (the general path below still does, since a
        // multi-cell blit's source cell can genuinely vary per
        // destination pixel) was the single biggest per-pixel cost in
        // this renderer. Previously this fast path only covered
        // `flip == 0`, silently falling `flip != 0` sprites (every
        // left-facing player/mob draw) through to the slow general
        // path for no reason — the sub-cell math there was always a
        // no-op for a single tile anyway.
        if single_tile && rotate == 0 {
            let (bank, local_id) = if id < 256 {
                (&data::TILES_UNPACKED, id as usize)
            } else {
                (&data::SPRITES_UNPACKED, (id - 256) as usize)
            };
            let flip_x = flip & 1 != 0;
            let flip_y = flip & 2 != 0;
            // Hoists the colorkey comparison out of the pixel loop for
            // any tile already known (at compile time) to have no
            // colorkey-13 pixel at all — every `map()` tile call
            // reaches here with `colorkey=13`, and ~84% of tiles are
            // fully opaque against it (`data::
            // TILE_FULLY_OPAQUE_VS_COLORKEY_13`), so the per-pixel
            // `color as i32 == colorkey` comparison was pure wasted
            // work for the overwhelming majority of pixels `map()`
            // draws. Only valid for `colorkey==13` specifically — that
            // LUT says nothing about opacity vs any *other* colorkey a
            // caller might pass.
            let needs_colorkey_check = !(colorkey < 0
                || (id < 256
                    && colorkey == 13
                    && data::TILE_FULLY_OPAQUE_VS_COLORKEY_13[id as usize]));

            // Fully-in-bounds sub-fast-path: hoists the bounds check and
            // `target` fetch out of the pixel loop entirely (previously
            // redone via `plot()` on all 64 pixels of every tile, even
            // though the overwhelming majority of tiles — anything not
            // straddling a screen edge — are either fully visible or
            // fully clipped). Edge tiles (a small minority: at most the
            // outermost ring of whatever region a `map()` call draws)
            // fall through to the per-pixel `plot()` path below, which
            // still handles clipping correctly.
            if scale == 1 && x >= 0 && y >= 0 && x + 8 <= NATIVE_W && y + 8 <= VISIBLE_H {
                let Some(t) = self.target.as_mut() else {
                    return;
                };
                let stride_bytes = t.stride_px * 2;
                let dst_x0 = t.origin_x + x;
                // `dst_x0`/rows can still legitimately be negative (a
                // `ScreenTarget` with a negative `origin_x`/`origin_y` is
                // valid — e.g. a viewport taller than the physical
                // display would need one), so this still clips per-pixel
                // rather than assuming `t.origin_x/y >= 0`; it only
                // avoids the redundant native-space `NATIVE_W`/`VISIBLE_H`
                // re-check `plot()` would otherwise redo for all 64
                // pixels, since that's already established for the
                // whole tile by the `if` above.
                for sy in 0..8usize {
                    let row = t.origin_y + y + sy as i32;
                    if row < 0 {
                        continue;
                    }
                    let row_off = row as usize * stride_bytes;
                    let src_y = if flip_y { 7 - sy } else { sy };
                    for sx in 0..8usize {
                        let px = dst_x0 + sx as i32;
                        if px < 0 {
                            continue;
                        }
                        let src_x = if flip_x { 7 - sx } else { sx };
                        let color = data::sprite_pixel(bank, local_id, src_x, src_y);
                        if needs_colorkey_check && color as i32 == colorkey {
                            continue;
                        }
                        let off = row_off + px as usize * 2;
                        if off + 2 <= t.buf.len() {
                            unsafe {
                                core::ptr::write_unaligned(
                                    t.buf.as_mut_ptr().add(off).cast::<u16>(),
                                    self.state.palette_rgb565_be[color as usize],
                                );
                            }
                        }
                    }
                }
                return;
            }

            for sy in 0..8usize {
                let src_y = if flip_y { 7 - sy } else { sy };
                for sx in 0..8usize {
                    let src_x = if flip_x { 7 - sx } else { sx };
                    let color = data::sprite_pixel(bank, local_id, src_x, src_y);
                    if needs_colorkey_check && color as i32 == colorkey {
                        continue;
                    }
                    if scale == 1 {
                        self.plot(x + sx as i32, y + sy as i32, color as i32);
                    } else {
                        for py in 0..scale {
                            for px in 0..scale {
                                self.plot(
                                    x + sx as i32 * scale + px,
                                    y + sy as i32 * scale + py,
                                    color as i32,
                                );
                            }
                        }
                    }
                }
            }
            return;
        }

        // Multi-cell (w>1 or h>1), no flip/rotate — used by trees,
        // gates, and boss sprites (all 2x1/2x2 in practice), drawn
        // every frame for every visible one of them. Previously always
        // fell through to the fully general path below, which
        // redundantly recomputed which 8x8 source cell (and thus which
        // bank/local_id) to read on *every one of the block's pixels*,
        // even though that's constant within each cell — same
        // redundant-per-pixel-recompute problem the single-tile path
        // above was fixed for back in round 1, just never extended to
        // multi-cell blits until now. Resolves bank/local_id once per
        // cell instead; still goes through `plot()` per pixel (unlike
        // the single-tile path's further bounds-hoisted sub-fast-path)
        // since a multi-cell block is far more likely to straddle a
        // screen edge, and this is already the bulk of the win.
        if !single_tile && flip == 0 && rotate == 0 {
            for cell_row in 0..h {
                for cell_col in 0..w {
                    let sprite_id = id + cell_col + cell_row * 16;
                    let (bank, local_id) = if sprite_id < 256 {
                        (&data::TILES_UNPACKED, sprite_id as usize)
                    } else if sprite_id < 512 {
                        (&data::SPRITES_UNPACKED, (sprite_id - 256) as usize)
                    } else {
                        continue;
                    };
                    let cell_x = x + cell_col * 8 * scale;
                    let cell_y = y + cell_row * 8 * scale;
                    for sy in 0..8usize {
                        for sx in 0..8usize {
                            let color = data::sprite_pixel(bank, local_id, sx, sy);
                            if colorkey >= 0 && color as i32 == colorkey {
                                continue;
                            }
                            if scale == 1 {
                                self.plot(cell_x + sx as i32, cell_y + sy as i32, color as i32);
                            } else {
                                for py in 0..scale {
                                    for px in 0..scale {
                                        self.plot(
                                            cell_x + sx as i32 * scale + px,
                                            cell_y + sy as i32 * scale + py,
                                            color as i32,
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
            return;
        }

        let pw = 8 * w;
        let ph = 8 * h;

        for dy in 0..ph {
            for dx in 0..pw {
                // Destination pixel (dx,dy) within the w*h block, after
                // this call's own flip (and rotate, single-tile only).
                let (sx, sy) = if single_tile {
                    tile_source_xy(dx, dy, flip, rotate)
                } else {
                    let mut sx = dx;
                    let mut sy = dy;
                    if flip & 1 != 0 {
                        sx = pw - 1 - sx;
                    }
                    if flip & 2 != 0 {
                        sy = ph - 1 - sy;
                    }
                    (sx, sy)
                };
                let sub_col = sx / 8;
                let sub_row = sy / 8;
                let sprite_id = id + sub_col + sub_row * 16;
                let (bank, local_id) = if sprite_id < 256 {
                    (&data::TILES_UNPACKED, sprite_id as usize)
                } else if sprite_id < 512 {
                    (&data::SPRITES_UNPACKED, (sprite_id - 256) as usize)
                } else {
                    continue;
                };
                let color =
                    data::sprite_pixel(bank, local_id, (sx % 8) as usize, (sy % 8) as usize);
                if colorkey >= 0 && color as i32 == colorkey {
                    continue;
                }
                for py in 0..scale {
                    for px in 0..scale {
                        self.plot(x + dx * scale + px, y + dy * scale + py, color as i32);
                    }
                }
            }
        }
    }

    fn map(&mut self, x: i32, y: i32, w: i32, h: i32, sx: i32, sy: i32, colorkey: i32, scale: i32) {
        // Strip clipping: compute which tile rows overlap the visible
        // range so we can skip entire rows whose 8-pixel height falls
        // outside the strip buffer (same optimisation as Celeste's
        // renderer — eliminates ~75% of tile processing per strip).
        let (vis_min, vis_max) = if let Some(t) = self.target.as_ref() {
            t.visible_y_range()
        } else {
            (0, VISIBLE_H)
        };
        let tile_px = 8 * scale;
        let frame = self.state.frame;

        // Balmung's gameplay map is always an unflipped scale-1 tile
        // grid. Blit that case directly instead of routing every tile
        // through generic spr(), which repeats bank/scale/flip/target
        // checks for all 64 pixels.
        if scale == 1 && w <= 31 {
            let Some(t) = self.target.as_mut() else {
                return;
            };
            let stride_bytes = t.stride_px * 2;
            for row in 0..h {
                let tile_y = sy + row * 8;
                let draw_y0 = tile_y.max(vis_min).max(0);
                let draw_y1 = (tile_y + 8).min(vis_max).min(VISIBLE_H);
                if draw_y0 >= draw_y1 {
                    continue;
                }
                let map_y = y + row;
                let mut tile_ids = [0u8; 31];
                let mut opaque_tiles = 0u32;
                for col in 0..w {
                    let map_x = x + col;
                    let tile = if map_x >= 0
                        && map_y >= 0
                        && (map_x as usize) < data::MAP_W
                        && (map_y as usize) < data::MAP_H
                    {
                        self.state.map[map_y as usize * data::MAP_W + map_x as usize]
                    } else {
                        0
                    };
                    let group = data::ANIM_TILE_LUT[tile as usize];
                    let tile_id = if group == 0xFF {
                        tile as usize
                    } else {
                        let (first, count) = data::ANIM_TILES[group as usize];
                        first as usize
                            + ((frame / 15) as usize + col as usize + row as usize * 2)
                                % count as usize
                    };
                    tile_ids[col as usize] = tile_id as u8;
                    if colorkey < 0
                        || (colorkey == 13 && data::TILE_FULLY_OPAQUE_VS_COLORKEY_13[tile_id])
                    {
                        opaque_tiles |= 1 << col;
                    }
                }
                for col in 0..w {
                    let tile_x = sx + col * 8;
                    let draw_x0 = tile_x.max(0).max(-t.origin_x);
                    let draw_x1 = (tile_x + 8)
                        .min(NATIVE_W)
                        .min(t.stride_px as i32 - t.origin_x);
                    if draw_x0 >= draw_x1 {
                        continue;
                    }
                    let tile_base = tile_ids[col as usize] as usize * 64;
                    let opaque = opaque_tiles & (1 << col) != 0;
                    for dst_y in draw_y0..draw_y1 {
                        let src_y = (dst_y - tile_y) as usize;
                        let src_base = tile_base + src_y * 8;
                        let row_off = (t.origin_y + dst_y) as usize * stride_bytes;
                        if opaque {
                            for dst_x in draw_x0..draw_x1 {
                                let color =
                                    data::TILES_UNPACKED[src_base + (dst_x - tile_x) as usize];
                                let off = row_off + (t.origin_x + dst_x) as usize * 2;
                                unsafe {
                                    core::ptr::write_unaligned(
                                        t.buf.as_mut_ptr().add(off).cast::<u16>(),
                                        self.state.palette_rgb565_be[color as usize],
                                    );
                                }
                            }
                        } else {
                            for dst_x in draw_x0..draw_x1 {
                                let color =
                                    data::TILES_UNPACKED[src_base + (dst_x - tile_x) as usize];
                                if color as i32 == colorkey {
                                    continue;
                                }
                                let off = row_off + (t.origin_x + dst_x) as usize * 2;
                                unsafe {
                                    core::ptr::write_unaligned(
                                        t.buf.as_mut_ptr().add(off).cast::<u16>(),
                                        self.state.palette_rgb565_be[color as usize],
                                    );
                                }
                            }
                        }
                    }
                }
            }
            return;
        }

        for row in 0..h {
            // Tile row occupies native rows [sy + row*tile_px, sy + row*tile_px + tile_px)
            let tile_y = sy + row * tile_px;
            if tile_y + tile_px <= vis_min || tile_y >= vis_max {
                continue;
            }
            for col in 0..w {
                let tile = self.mget(x + col, y + row);
                let mut tile_id = tile;
                let group = data::ANIM_TILE_LUT[tile as usize];
                if group != 0xFF {
                    let (first, count) = data::ANIM_TILES[group as usize];
                    let first = first as i32;
                    let count = count as i32;
                    tile_id = first + (((frame / 15) as i32 + col + row * 2).rem_euclid(count));
                }
                self.spr(
                    tile_id,
                    sx + col * 8 * scale,
                    sy + row * 8 * scale,
                    colorkey,
                    scale,
                    0,
                    0,
                    1,
                    1,
                );
            }
        }
    }

    fn set_frame(&mut self, frame: u64) {
        self.state.frame = frame;
    }

    fn visible_y_range(&self) -> (i32, i32) {
        self.target
            .as_ref()
            .map_or((0, VISIBLE_H), ScreenTarget::visible_y_range)
    }

    fn cls(&mut self, color: i32) {
        let (y0, y1) = if let Some(t) = self.target.as_ref() {
            t.visible_y_range()
        } else {
            (0, VISIBLE_H)
        };
        for y in y0..y1 {
            self.fill_run(0, NATIVE_W - 1, y, color);
        }
    }

    fn pix(&mut self, x: i32, y: i32, color: i32) {
        self.plot(x, y, color);
    }

    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: i32) {
        if w <= 0 || h <= 0 {
            return;
        }
        // Fast path: resolve color/x-bounds/target *once* for the
        // whole rect instead of once per row via `h` separate
        // `fill_run` calls — matters for every caller of this
        // function, not just one big screen-sized fill: HUD bars (3
        // short rects/frame each), the dialog box (a 26-row rect), and
        // background tile-clearing (up to ~113 individual 8-row rects
        // per frame, `game.rs`'s `draw_game`) all pay this per-call
        // overhead on every row otherwise. Same "hoist the
        // constant-per-call work out of the loop" idea as `spr`'s
        // fast paths and `fill_run` itself.
        let Some(t_ref) = self.target.as_ref() else {
            return;
        };
        let scale = t_ref.scale;
        let (vis_min, vis_max) = t_ref.visible_y_range();
        if scale != 1 {
            for row in 0..h {
                let ry = y + row;
                if ry >= vis_min && ry < vis_max {
                    self.fill_run(x, x + w - 1, ry, color);
                }
            }
            return;
        }
        let x0 = x.max(0);
        let x1 = (x + w - 1).min(NATIVE_W - 1);
        // Clamp to visible strip range (avoids per-row origin_y checks
        // for rows entirely outside this strip buffer).
        let y0 = y.max(0).max(vis_min);
        let y1 = (y + h - 1).min(VISIBLE_H - 1).min(vis_max - 1);
        if x1 < x0 || y1 < y0 {
            return;
        }
        let bytes = self.state.color_rgb565(color).to_be_bytes();
        let t = self.target.as_mut().expect("checked Some above");
        let stride_bytes = t.stride_px * 2;
        let px0 = (t.origin_x + x0).max(0);
        let px1 = t.origin_x + x1;
        if px1 < px0 {
            return;
        }
        let start_col = px0 as usize * 2;
        let end_col_excl = (px1 as usize + 1) * 2;
        for row in y0..=y1 {
            let dst_row = t.origin_y + row;
            if dst_row < 0 {
                continue;
            }
            let row_off = dst_row as usize * stride_bytes;
            let start = row_off + start_col;
            let end_excl = (row_off + end_col_excl).min(t.buf.len());
            let mut i = start;
            while i + 2 <= end_excl {
                t.buf[i] = bytes[0];
                t.buf[i + 1] = bytes[1];
                i += 2;
            }
        }
    }

    fn rectb(&mut self, x: i32, y: i32, w: i32, h: i32, color: i32) {
        if w <= 0 || h <= 0 {
            return;
        }
        if let Some(t) = self.target.as_ref() {
            let (vis_min, vis_max) = t.visible_y_range();
            if y + h <= vis_min || y >= vis_max {
                return;
            }
        }
        self.fill_run(x, x + w - 1, y, color);
        self.fill_run(x, x + w - 1, y + h - 1, color);
        for row in 0..h {
            self.plot(x, y + row, color);
            self.plot(x + w - 1, y + row, color);
        }
    }

    fn circ(&mut self, cx: i32, cy: i32, r: i32, color: i32) {
        if r < 0 {
            return;
        }
        if let Some(t) = self.target.as_ref() {
            let (vis_min, vis_max) = t.visible_y_range();
            if cy - r >= vis_max || cy + r < vis_min {
                return;
            }
        }
        for dy in -r..=r {
            let span = sqrtf((r * r - dy * dy) as f32) as i32;
            self.fill_run(cx - span, cx + span, cy + dy, color);
        }
    }

    fn circb(&mut self, cx: i32, cy: i32, r: i32, color: i32) {
        if r < 0 {
            return;
        }
        if let Some(t) = self.target.as_ref() {
            let (vis_min, vis_max) = t.visible_y_range();
            if cy - r >= vis_max || cy + r < vis_min {
                return;
            }
        }
        // Midpoint circle algorithm, outline only.
        let mut f = 1 - r;
        let mut dd_fx = 1;
        let mut dd_fy = -2 * r;
        let mut x = 0;
        let mut y = r;

        let plot8 = |s: &mut Self, x: i32, y: i32| {
            s.plot(cx + x, cy + y, color);
            s.plot(cx - x, cy + y, color);
            s.plot(cx + x, cy - y, color);
            s.plot(cx - x, cy - y, color);
            s.plot(cx + y, cy + x, color);
            s.plot(cx - y, cy + x, color);
            s.plot(cx + y, cy - x, color);
            s.plot(cx - y, cy - x, color);
        };
        plot8(self, x, y);
        while x < y {
            if f >= 0 {
                y -= 1;
                dd_fy += 2;
                f += dd_fy;
            }
            x += 1;
            dd_fx += 2;
            f += dd_fx;
            plot8(self, x, y);
        }
    }

    fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: i32) {
        if let Some(t) = self.target.as_ref() {
            let (vis_min, vis_max) = t.visible_y_range();
            let min_y = y0.min(y1);
            let max_y = y0.max(y1);
            if max_y < vis_min || min_y >= vis_max {
                return;
            }
        }
        let mut x0 = x0;
        let mut y0 = y0;
        let dx = (x1 - x0).abs();
        let dy = (y1 - y0).abs();
        let sx: i32 = if x0 < x1 { 1 } else { -1 };
        let sy: i32 = if y0 < y1 { 1 } else { -1 };
        let mut err = dx - dy;

        loop {
            self.plot(x0, y0, color);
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

    fn print(
        &mut self,
        text: &str,
        x: i32,
        y: i32,
        color: i32,
        fixed: bool,
        scale: i32,
        small_font: bool,
    ) -> i32 {
        // `data::font`'s doc comment covers where this bitmap came from
        // (TIC-80's own system font isn't part of the cart's chunks, so
        // it couldn't be extracted the same way as the map/sprites) and
        // the `width+1` proportional-advance rule this loop relies on.
        let scale = scale.max(1);
        // Strip clipping: text is 8*scale pixels tall; skip if entirely
        // outside the strip. Guard: y < 0 measurement calls (y=-99)
        // must still run for accurate width — `plot` clips them anyway.
        if y >= 0
            && let Some(t) = self.target.as_ref()
        {
            let (vis_min, vis_max) = t.visible_y_range();
            if y + 8 * scale <= vis_min || y >= vis_max {
                return 0;
            }
        }
        let start_x = x;
        let mut cursor_x = x;
        for ch in text.chars() {
            let code = if ch.is_ascii() { ch as u8 } else { b'?' };
            if let Some((rows, _width)) = super::font::glyph(code, small_font) {
                for (dy, row_bits) in rows.iter().enumerate() {
                    for dx in 0..8i32 {
                        if row_bits & (1 << dx) == 0 {
                            continue;
                        }
                        for sy in 0..scale {
                            for sx in 0..scale {
                                self.plot(
                                    cursor_x + dx * scale + sx,
                                    y + dy as i32 * scale + sy,
                                    color,
                                );
                            }
                        }
                    }
                }
            }
            cursor_x += super::font::advance(code, small_font, fixed) * scale;
        }
        cursor_x - start_x
    }

    fn mget(&self, x: i32, y: i32) -> i32 {
        if x < 0 || y < 0 || x >= data::MAP_W as i32 || y >= data::MAP_H as i32 {
            return 0;
        }
        self.state.map[y as usize * data::MAP_W + x as usize] as i32
    }

    fn mset(&mut self, x: i32, y: i32, tile: u8) {
        if x < 0 || y < 0 || x >= data::MAP_W as i32 || y >= data::MAP_H as i32 {
            return;
        }
        let cell = &mut self.state.map[y as usize * data::MAP_W + x as usize];
        if *cell != tile {
            *cell = tile;
            self.state.map_revision = self.state.map_revision.wrapping_add(1);
        }
    }

    fn peek(&self, addr: i32) -> u8 {
        let i = addr - 0x3fc0;
        if (0..48).contains(&i) {
            self.state.palette_bytes[i as usize]
        } else {
            0
        }
    }

    /// `PaletteAdjust`/`Grayscale` call this once per color component
    /// per frame (48 times, not per pixel) — refreshing just the one
    /// affected color's cached RGB565 entry here keeps `plot`'s hot
    /// path (called for every pixel of every sprite/tile/HUD element)
    /// down to a single array read instead of re-deriving from raw
    /// bytes each time.
    fn poke(&mut self, addr: i32, val: u8) {
        let i = addr - 0x3fc0;
        if (0..48).contains(&i) {
            let i = i as usize;
            self.state.palette_bytes[i] = val;
            let color = i / 3;
            let base = color * 3;
            self.state.palette_rgb565[color] = rgb565_from_bytes(
                self.state.palette_bytes[base],
                self.state.palette_bytes[base + 1],
                self.state.palette_bytes[base + 2],
            );
            self.state.palette_rgb565_be[color] = self.state.palette_rgb565[color].to_be();
        }
    }

    fn btn(&self, b: i32) -> bool {
        if (0..8).contains(&b) {
            self.state.buttons & (1 << b) != 0
        } else {
            false
        }
    }

    fn btnp(&self, b: i32) -> bool {
        if (0..8).contains(&b) {
            let mask = 1 << b;
            (self.state.buttons & mask != 0) && (self.state.prev_buttons & mask == 0)
        } else {
            false
        }
    }
}

// ── Tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    const NATIVE_BYTES: usize = NATIVE_W as usize * VISIBLE_H as usize * 2;

    /// Build a `Tic80State` + native (scale=1) `ScreenTarget` over `buf` —
    /// native pixel `(x, y)` maps 1:1 to `buf[(y*NATIVE_W+x)*2..+2]`.
    fn native_screen<'a>(state: &'a mut Tic80State, buf: &'a mut [u8]) -> Tic80Screen<'a> {
        Tic80Screen::with_target(
            state,
            ScreenTarget {
                buf,
                stride_px: NATIVE_W as usize,
                origin_x: 0,
                origin_y: 0,
                scale: 1,
            },
        )
    }

    /// Read back the palette index a native-space pixel was drawn with,
    /// by reverse-mapping its stored RGB565 bytes through the (default,
    /// unadjusted) palette table.
    fn pixel_color(buf: &[u8], x: usize, y: usize) -> u8 {
        let off = (y * NATIVE_W as usize + x) * 2;
        let rgb = u16::from_be_bytes([buf[off], buf[off + 1]]);
        data::PALETTE_RGB565
            .iter()
            .position(|&c| c == rgb)
            .unwrap_or_else(|| panic!("pixel ({x},{y}) = {rgb:#06x} not in palette")) as u8
    }

    /// Whether a pixel was never drawn — the test buffers start as raw
    /// zero bytes, which is *not* the same as being drawn with color 0
    /// (this cartridge's color 0 is `(20,12,28)`, not black, so a real
    /// draw of color 0 would leave non-zero RGB565 bytes).
    fn is_untouched(buf: &[u8], x: usize, y: usize) -> bool {
        let off = (y * NATIVE_W as usize + x) * 2;
        buf[off] == 0 && buf[off + 1] == 0
    }

    #[test]
    fn fit_geometry_centers_extended_viewport() {
        let geo = fit_geometry(240, 320);
        assert_eq!(geo.scale, 1);
        assert_eq!(geo.origin_x, 0); // width matches exactly, no crop
        assert_eq!(geo.origin_y, (320 - VISIBLE_H) / 2);
    }

    #[test]
    fn cls_fills_whole_screen() {
        let mut state = Tic80State::new();
        let mut buf = [0u8; NATIVE_BYTES];
        let mut s = native_screen(&mut state, &mut buf);
        s.cls(3);
        assert_eq!(pixel_color(&buf, 0, 0), 3);
        assert_eq!(
            pixel_color(&buf, NATIVE_W as usize - 1, VISIBLE_H as usize - 1),
            3
        );
    }

    #[test]
    fn rect_fills_and_clips() {
        let mut state = Tic80State::new();
        let mut buf = [0u8; NATIVE_BYTES];
        let mut s = native_screen(&mut state, &mut buf);
        s.rect(-5, -5, 500, 500, 1); // should not panic, just clip
        assert_eq!(pixel_color(&buf, 0, 0), 1);
        assert_eq!(pixel_color(&buf, NATIVE_W as usize - 1, 0), 1);
    }

    #[test]
    fn fill_run_respects_nonzero_target_origin_and_stride() {
        // `fill_run`'s fast path resolves `origin_x`/`origin_y`/stride
        // once per row rather than per pixel (see its doc comment) —
        // no prior test exercised a non-zero origin at all, so this
        // pins down that the letterboxed-viewport case (a real
        // `fit_geometry` output whenever `VISIBLE_H < display_h`)
        // lands in the right place within a larger physical buffer,
        // not just the origin-zero native-buffer tests above.
        const DISPLAY_W: usize = NATIVE_W as usize + 20;
        const DISPLAY_H: usize = VISIBLE_H as usize + 20;
        let mut state = Tic80State::new();
        let mut buf = [0u8; DISPLAY_W * DISPLAY_H * 2];
        let origin_x = 5;
        let origin_y = 7;
        {
            let mut s = Tic80Screen::with_target(
                &mut state,
                ScreenTarget {
                    buf: &mut buf,
                    stride_px: DISPLAY_W,
                    origin_x,
                    origin_y,
                    scale: 1,
                },
            );
            s.rect(0, 0, 4, 3, 5);
        }
        let read = |x: usize, y: usize| -> u16 {
            let off = (y * DISPLAY_W + x) * 2;
            u16::from_be_bytes([buf[off], buf[off + 1]])
        };
        let color5 = data::PALETTE_RGB565[5];
        // Inside the rect, offset by the target's origin.
        for dy in 0..3 {
            for dx in 0..4 {
                assert_eq!(
                    read((origin_x + dx) as usize, (origin_y + dy) as usize),
                    color5,
                    "expected color 5 at offset ({dx},{dy}) from origin"
                );
            }
        }
        // Just outside every edge of the rect: untouched.
        assert_eq!(read((origin_x - 1) as usize, origin_y as usize), 0);
        assert_eq!(read((origin_x + 4) as usize, origin_y as usize), 0);
        assert_eq!(read(origin_x as usize, (origin_y - 1) as usize), 0);
        assert_eq!(read(origin_x as usize, (origin_y + 3) as usize), 0);
    }

    #[test]
    fn rectb_draws_outline_only() {
        let mut state = Tic80State::new();
        let mut buf = [0u8; NATIVE_BYTES];
        let mut s = native_screen(&mut state, &mut buf);
        s.rectb(2, 2, 5, 5, 7);
        // Corners and edges set.
        assert_eq!(pixel_color(&buf, 2, 2), 7);
        assert_eq!(pixel_color(&buf, 6, 6), 7);
        assert_eq!(pixel_color(&buf, 2, 6), 7);
        // Interior untouched (still color 0).
        assert!(is_untouched(&buf, 4, 4));
    }

    #[test]
    fn pix_sets_single_pixel() {
        let mut state = Tic80State::new();
        let mut buf = [0u8; NATIVE_BYTES];
        let mut s = native_screen(&mut state, &mut buf);
        s.pix(10, 10, 5);
        assert_eq!(pixel_color(&buf, 10, 10), 5);
        assert!(is_untouched(&buf, 11, 10));
    }

    #[test]
    fn line_horizontal_and_vertical() {
        let mut state = Tic80State::new();
        let mut buf = [0u8; NATIVE_BYTES];
        let mut s = native_screen(&mut state, &mut buf);
        s.line(0, 0, 5, 0, 3);
        for x in 0..=5 {
            assert_eq!(pixel_color(&buf, x, 0), 3);
        }
        assert!(is_untouched(&buf, 6, 0));

        let mut state2 = Tic80State::new();
        let mut buf2 = [0u8; NATIVE_BYTES];
        let mut s2 = native_screen(&mut state2, &mut buf2);
        s2.line(0, 0, 0, 5, 4);
        for y in 0..=5 {
            assert_eq!(pixel_color(&buf2, 0, y), 4);
        }
    }

    #[test]
    fn circ_and_circb_center_pixel() {
        let mut state = Tic80State::new();
        let mut buf = [0u8; NATIVE_BYTES];
        let mut s = native_screen(&mut state, &mut buf);
        s.circ(50, 50, 5, 6);
        assert_eq!(pixel_color(&buf, 50, 50), 6);
        assert_eq!(pixel_color(&buf, 50, 45), 6); // top of the filled disc

        let mut state2 = Tic80State::new();
        let mut buf2 = [0u8; NATIVE_BYTES];
        let mut s2 = native_screen(&mut state2, &mut buf2);
        s2.circb(50, 50, 5, 6);
        assert!(is_untouched(&buf2, 50, 50)); // center untouched (outline only)
        assert_eq!(pixel_color(&buf2, 55, 50), 6); // rightmost point on the ring
    }

    #[test]
    fn mget_mset_roundtrip_and_bounds() {
        let mut state = Tic80State::new();
        let s = Tic80Screen::state_only(&mut state);
        assert_eq!(s.mget(0, 0), data::MAP_DATA[0] as i32);
        assert_eq!(s.mget(-1, 0), 0);
        assert_eq!(s.mget(data::MAP_W as i32, 0), 0);
        drop(s);

        let mut s = Tic80Screen::state_only(&mut state);
        s.mset(3, 4, 200);
        assert_eq!(s.mget(3, 4), 200);
        // The static MAP_DATA is untouched — only the mutable copy changed.
        assert_ne!(data::MAP_DATA[4 * data::MAP_W + 3], 200);
    }

    #[test]
    fn spr_draws_pixels_matching_data_lookup() {
        let mut state = Tic80State::new();
        let mut buf = [0u8; NATIVE_BYTES];
        let mut s = native_screen(&mut state, &mut buf);
        // Sprite 0, no transparency (-1), scale 1, no flip/rotate.
        s.spr(0, 0, 0, -1, 1, 0, 0, 1, 1);
        for y in 0..8 {
            for x in 0..8 {
                let expected = data::sprite_pixel(&data::TILES_UNPACKED, 0, x, y);
                assert_eq!(pixel_color(&buf, x, y), expected);
            }
        }
    }

    #[test]
    fn spr_colorkey_skips_matching_pixels() {
        let mut state = Tic80State::new();
        let mut buf = [0u8; NATIVE_BYTES];
        let mut s = native_screen(&mut state, &mut buf);
        s.rect(0, 0, 8, 8, 9); // background fill, distinct from any expected sprite color
        // Treat every color as transparent by using an id whose pixels are
        // all color 0, keyed out — background must remain 9 everywhere.
        s.spr(0, 0, 0, 0, 1, 0, 0, 1, 1);
        for y in 0..8 {
            for x in 0..8 {
                let src = data::sprite_pixel(&data::TILES_UNPACKED, 0, x, y);
                let expected = if src == 0 { 9 } else { src };
                assert_eq!(pixel_color(&buf, x, y), expected, "pixel ({x},{y})");
            }
        }
    }

    #[test]
    fn spr_skips_colorkey_check_only_for_known_opaque_tiles_at_colorkey_13() {
        // The hoisted `needs_colorkey_check` optimization must produce
        // *identical* output to a real per-pixel check — for a tile
        // `TILE_FULLY_OPAQUE_VS_COLORKEY_13` reports as opaque, every
        // pixel should draw its real color regardless (since none of
        // them are ever `13` anyway); for a tile the LUT says is *not*
        // opaque, colorkey-13 pixels must still correctly show the
        // background through, proving the check wasn't wrongly skipped.
        let opaque_id = (0..256)
            .find(|&i| data::TILE_FULLY_OPAQUE_VS_COLORKEY_13[i])
            .expect("at least one opaque tile must exist");
        let non_opaque_id = (0..256)
            .find(|&i| !data::TILE_FULLY_OPAQUE_VS_COLORKEY_13[i])
            .expect("at least one non-opaque tile must exist");

        let mut state = Tic80State::new();
        let mut buf = [0u8; NATIVE_BYTES];
        let mut s = native_screen(&mut state, &mut buf);
        s.rect(0, 0, 8, 8, 9); // background fill, distinct from any real tile color
        s.spr(opaque_id as i32, 0, 0, 13, 1, 0, 0, 1, 1);
        for y in 0..8 {
            for x in 0..8 {
                let expected = data::sprite_pixel(&data::TILES_UNPACKED, opaque_id, x, y);
                assert_eq!(
                    pixel_color(&buf, x, y),
                    expected,
                    "opaque tile pixel ({x},{y})"
                );
            }
        }

        let mut state2 = Tic80State::new();
        let mut buf2 = [0u8; NATIVE_BYTES];
        let mut s2 = native_screen(&mut state2, &mut buf2);
        s2.rect(0, 0, 8, 8, 9);
        s2.spr(non_opaque_id as i32, 0, 0, 13, 1, 0, 0, 1, 1);
        for y in 0..8 {
            for x in 0..8 {
                let src = data::sprite_pixel(&data::TILES_UNPACKED, non_opaque_id, x, y);
                let expected = if src == 13 { 9 } else { src };
                assert_eq!(
                    pixel_color(&buf2, x, y),
                    expected,
                    "non-opaque tile pixel ({x},{y})"
                );
            }
        }
    }

    #[test]
    fn spr_flip_x_mirrors_columns() {
        let mut state = Tic80State::new();
        let mut buf = [0u8; NATIVE_BYTES];
        let mut s = native_screen(&mut state, &mut buf);
        s.spr(0, 0, 0, -1, 1, 1, 0, 1, 1); // flip_x
        for y in 0..8 {
            for x in 0..8 {
                let expected = data::sprite_pixel(&data::TILES_UNPACKED, 0, 7 - x, y);
                assert_eq!(pixel_color(&buf, x, y), expected);
            }
        }
    }

    #[test]
    fn spr_bank_selection_by_id() {
        let mut state = Tic80State::new();
        let mut buf = [0u8; NATIVE_BYTES];
        let mut s = native_screen(&mut state, &mut buf);
        s.spr(256, 0, 0, -1, 1, 0, 0, 1, 1); // first sprite of bank 1
        for y in 0..8 {
            for x in 0..8 {
                let expected = data::sprite_pixel(&data::SPRITES_UNPACKED, 0, x, y);
                assert_eq!(pixel_color(&buf, x, y), expected);
            }
        }
    }

    #[test]
    fn spr_scale_upscales_nearest_neighbor() {
        let mut state = Tic80State::new();
        let mut buf = [0u8; NATIVE_BYTES];
        let mut s = native_screen(&mut state, &mut buf);
        s.spr(0, 0, 0, -1, 2, 0, 0, 1, 1);
        let expected = data::sprite_pixel(&data::TILES_UNPACKED, 0, 0, 0);
        // The top-left source pixel becomes a 2x2 block.
        assert_eq!(pixel_color(&buf, 0, 0), expected);
        assert_eq!(pixel_color(&buf, 1, 0), expected);
        assert_eq!(pixel_color(&buf, 0, 1), expected);
        assert_eq!(pixel_color(&buf, 1, 1), expected);
    }

    #[test]
    fn spr_multi_cell_resolves_correct_sprite_per_cell() {
        // No prior test exercised `w > 1 || h > 1` at all (trees,
        // gates, and boss sprites all draw 2x1/2x2 blocks in practice)
        // — this is the correctness guarantee for the new multi-cell
        // fast path: cross-checks every pixel of a 2x2 block against
        // `sprite_pixel` computed directly for each cell's own
        // `id + cell_col + cell_row*16`, not just a couple of spot
        // checks.
        let mut state = Tic80State::new();
        let mut buf = [0u8; NATIVE_BYTES];
        let mut s = native_screen(&mut state, &mut buf);
        s.spr(0, 0, 0, -1, 1, 0, 0, 2, 2);
        for cell_row in 0..2usize {
            for cell_col in 0..2usize {
                let sprite_id = cell_col + cell_row * 16;
                for py in 0..8usize {
                    for px in 0..8usize {
                        let expected = data::sprite_pixel(&data::TILES_UNPACKED, sprite_id, px, py);
                        let actual = pixel_color(&buf, cell_col * 8 + px, cell_row * 8 + py);
                        assert_eq!(
                            actual, expected,
                            "cell ({cell_col},{cell_row}) pixel ({px},{py})"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn spr_multi_cell_colorkey_skips_matching_pixels() {
        let mut state = Tic80State::new();
        let mut buf = [0u8; NATIVE_BYTES];
        let mut s = native_screen(&mut state, &mut buf);
        let sample = data::sprite_pixel(&data::TILES_UNPACKED, 0, 0, 0);
        s.spr(0, 0, 0, sample as i32, 1, 0, 0, 2, 2);
        assert!(is_untouched(&buf, 0, 0));
    }

    #[test]
    fn spr_multi_cell_flip_still_uses_general_path_correctly() {
        // `flip != 0` multi-cell blits are intentionally left on the
        // pre-existing general path (not fast-pathed this round) —
        // confirm that path is still reached and still correct after
        // the new `flip == 0` fast path was inserted right before it.
        let mut state = Tic80State::new();
        let mut buf = [0u8; NATIVE_BYTES];
        let mut s = native_screen(&mut state, &mut buf);
        s.spr(0, 0, 0, -1, 1, 1, 0, 2, 2); // flip_x
        // Mirrored horizontally across the whole 16px-wide block: the
        // destination's rightmost column (x=15) is the source's first
        // column (x=0) of the top-left source cell (cell 0,0), sub-x 0.
        let expected = data::sprite_pixel(&data::TILES_UNPACKED, 0, 0, 0);
        assert_eq!(pixel_color(&buf, 15, 0), expected);
    }

    #[test]
    fn rotate_four_times_is_identity() {
        // Structural round-trip: rotating 4 quarter-turns must return to
        // the original orientation, regardless of the exact CW/CCW
        // direction convention (that's verified empirically once phase 6
        // renders the player's 8-directional sprite against real gameplay
        // expectations).
        assert_eq!(tile_source_xy(3, 1, 0, 0), tile_source_xy(3, 1, 0, 4));
        assert_eq!(tile_source_xy(3, 1, 0, 1), tile_source_xy(3, 1, 0, 5));
    }

    #[test]
    fn rotate_is_not_a_no_op() {
        // A non-corner, non-center point must actually move under a
        // quarter turn (guards against an accidentally-identity transform).
        assert_ne!(tile_source_xy(2, 5, 0, 0), tile_source_xy(2, 5, 0, 1));
    }

    #[test]
    fn map_draws_tiles_and_animates() {
        let mut state = Tic80State::new();
        let mut buf = [0u8; NATIVE_BYTES];
        let mut s = native_screen(&mut state, &mut buf);
        s.set_frame(0);
        s.map(0, 0, 4, 4, 0, 0, -1, 1);
        let drawn = buf.chunks_exact(2).filter(|px| *px != [0, 0]).count();
        assert!(
            drawn > 0,
            "expected map() to draw some non-background pixels"
        );
    }

    #[test]
    fn map_animated_tile_cycles_with_frame() {
        // Force a known animated tile (id 14, a 2-frame WATER/ANIM_TILES
        // entry) at map cell (0,0) and confirm the drawn sprite id changes
        // between frame 0 and a frame far enough along to land on the
        // other phase of its 2-frame cycle.
        let mut state = Tic80State::new();
        state.map[0] = 14;
        let mut buf_a = [0u8; 8 * 8 * 2];
        {
            let mut s = Tic80Screen::with_target(
                &mut state,
                ScreenTarget {
                    buf: &mut buf_a,
                    stride_px: 8,
                    origin_x: 0,
                    origin_y: 0,
                    scale: 1,
                },
            );
            s.set_frame(0);
            s.map(0, 0, 1, 1, 0, 0, -1, 1);
        }
        let mut buf_b = [0u8; 8 * 8 * 2];
        {
            let mut s = Tic80Screen::with_target(
                &mut state,
                ScreenTarget {
                    buf: &mut buf_b,
                    stride_px: 8,
                    origin_x: 0,
                    origin_y: 0,
                    scale: 1,
                },
            );
            s.set_frame(15);
            s.map(0, 0, 1, 1, 0, 0, -1, 1);
        }
        assert_ne!(
            &buf_a[..],
            &buf_b[..],
            "animated tile should differ across frames"
        );
    }

    #[test]
    fn btn_and_btnp_edge_detection() {
        let mut state = Tic80State::new();
        state.set_buttons_raw(0);
        {
            let s = Tic80Screen::state_only(&mut state);
            assert!(!s.btn(4));
            assert!(!s.btnp(4));
        }
        state.set_buttons_raw(1 << 4);
        {
            let s = Tic80Screen::state_only(&mut state);
            assert!(s.btn(4));
            assert!(s.btnp(4), "just pressed this frame");
        }
        state.set_buttons_raw(1 << 4);
        {
            let s = Tic80Screen::state_only(&mut state);
            assert!(s.btn(4));
            assert!(!s.btnp(4), "still held, not a new press");
        }
        state.set_buttons_raw(0);
        {
            let s = Tic80Screen::state_only(&mut state);
            assert!(!s.btn(4));
            assert!(!s.btnp(4));
        }
    }

    #[test]
    fn peek_poke_roundtrip_and_initial_values() {
        let mut state = Tic80State::new();
        let mut s = Tic80Screen::state_only(&mut state);
        // Color 0's raw RGB bytes at addresses 0x3fc0..0x3fc0+3.
        assert_eq!(s.peek(0x3fc0), data::PALETTE_RGB888[0].0);
        assert_eq!(s.peek(0x3fc0 + 1), data::PALETTE_RGB888[0].1);
        assert_eq!(s.peek(0x3fc0 + 2), data::PALETTE_RGB888[0].2);
        s.poke(0x3fc0, 200);
        assert_eq!(s.peek(0x3fc0), 200);
        // Out of range: no-op / reads as 0.
        assert_eq!(s.peek(0), 0);
        s.poke(0, 123); // must not panic
    }

    #[test]
    fn poked_palette_affects_drawing() {
        let mut state = Tic80State::new();
        // Rewrite color 1's raw bytes to pure red (255,0,0) and confirm a
        // draw using color 1 picks that up instead of the cartridge's own.
        {
            let mut s = Tic80Screen::state_only(&mut state);
            s.poke(0x3fc0 + 3, 255);
            s.poke(0x3fc0 + 4, 0);
            s.poke(0x3fc0 + 5, 0);
        }
        let mut buf = [0u8; NATIVE_BYTES];
        let mut s = native_screen(&mut state, &mut buf);
        s.pix(0, 0, 1);
        let off = 0;
        let rgb = u16::from_be_bytes([buf[off], buf[off + 1]]);
        assert_eq!(rgb, 0xF800); // pure red in RGB565
    }

    #[test]
    fn print_draws_glyph_pixels() {
        let mut state = Tic80State::new();
        let mut buf = [0u8; NATIVE_BYTES];
        let mut s = native_screen(&mut state, &mut buf);
        // 'A' (normal font) is [14,19,19,31,19,0] — row0 bits1,2,3 lit,
        // i.e. pixel (1,0) relative to the print origin should be lit.
        s.print("A", 20, 20, 7, false, 1, false);
        assert_eq!(pixel_color(&buf, 21, 20), 7);
        assert!(is_untouched(&buf, 20, 20), "column 0 of row 0 is blank");
    }

    #[test]
    fn print_returns_pixel_width() {
        let mut state = Tic80State::new();
        let mut s = Tic80Screen::state_only(&mut state);
        // 'A'/'B' both have trimmed ink width 5 (normal) / 3 (small),
        // so proportional advance is 6 / 4 for each — see `font.rs`'s
        // module doc for how these were measured against real tic80.
        assert_eq!(s.print("AB", 0, 0, 7, false, 1, false), 12); // 2 * 6px
        assert_eq!(s.print("AB", 0, 0, 7, true, 1, false), 12); // fixed: 2 * 6px
        assert_eq!(s.print("AB", 0, 0, 7, false, 1, true), 8); // small font: 2 * 4px
    }
}
