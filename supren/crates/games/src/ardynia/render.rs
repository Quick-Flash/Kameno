/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! **TEMPORARY PLACEHOLDER.** The real `render.rs` was written in an
//! earlier session on another machine but was never `git add`ed there
//! before committing (`git log --all` shows no commit, on any branch,
//! ever touching this path) — only `mod.rs`'s two `pub mod` lines made it
//! into the repo. This stand-in exists solely so `session.rs`/`host.rs`
//! (which already call this module's API) type-check and the workspace
//! compiles again.
//!
//! `fit_geometry`/`Renderer::blit_to_rgb565` are real, working
//! implementations (mirroring `arduventure::ArduventureGame`'s own
//! `blit_to_rgb565` exactly, at native 1:1 scale rather than 2x). The
//! actual sprite/tile/text drawing (`draw_overwrite`/`draw_plus_mask`/
//! `draw_string`) are no-ops — decoding the "plus mask" interlaced
//! image+mask format, `Invert`/`Xor` draw modes, and the custom string
//! encoding is real, not-yet-built work (see `ARDYNIA_PORT_PLAN.md`
//! §2 and Phase 7) that this placeholder doesn't attempt to guess at.
//! Replace this file wholesale with the recovered/rebuilt version.

use super::entity::{HEIGHT, MirrorMode, WIDTH};

pub const NATIVE_W: i32 = WIDTH as i32;
pub const NATIVE_H: i32 = HEIGHT as i32;
const FIT_SCALE: i32 = 1;
const BUF_LEN: usize = (NATIVE_W as usize * NATIVE_H as usize) / 8;

/// Resolved geometry for fitting the native 128×64 canvas into a
/// `display_w`×`display_h` panel — same shape as
/// `arduventure::session::FitGeometry`, at a fixed 1x scale (no crop)
/// since Ardynia's native canvas already fits comfortably inside this
/// project's display.
#[derive(Clone, Copy)]
pub struct FitGeometry {
    pub origin_x: i32,
    pub origin_y: i32,
    pub blit_origin_x: i32,
    pub scale: i32,
    pub scaled_w: i32,
    pub scaled_h: i32,
}

pub fn fit_geometry(display_w: i32, display_h: i32) -> FitGeometry {
    let scaled_w = NATIVE_W * FIT_SCALE;
    let scaled_h = NATIVE_H * FIT_SCALE;
    let origin_x = (display_w - scaled_w) / 2;
    let origin_y = (display_h - scaled_h) / 2;
    FitGeometry {
        origin_x,
        origin_y,
        blit_origin_x: origin_x,
        scale: FIT_SCALE,
        scaled_w,
        scaled_h,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DrawMode {
    Normal,
    Invert,
    Xor,
}

/// Owned 1bpp framebuffer, `NATIVE_W`×`NATIVE_H` — same model as
/// Arduventure's own `fb`. See the module doc: only `clear`/`fill_rect`/
/// `blit_to_rgb565` actually touch it; the sprite/tile/text draw calls
/// are no-ops for now.
pub struct Renderer {
    buf: [u8; BUF_LEN],
    pub translate_x: i16,
    pub translate_y: i8,
}

impl Default for Renderer {
    fn default() -> Self {
        Self {
            buf: [0; BUF_LEN],
            translate_x: 0,
            translate_y: 0,
        }
    }
}

impl Renderer {
    pub fn clear(&mut self) {
        self.buf = [0; BUF_LEN];
    }

    fn set_pixel(&mut self, x: i16, y: i16, on: bool) {
        let x = x as i32 + self.translate_x as i32;
        let y = y as i32 + self.translate_y as i32;
        if x < 0 || y < 0 || x >= NATIVE_W || y >= NATIVE_H {
            return;
        }
        let idx = (y * NATIVE_W + x) as usize;
        let byte = idx / 8;
        let bit = idx % 8;
        if on {
            self.buf[byte] |= 1 << bit;
        } else {
            self.buf[byte] &= !(1 << bit);
        }
    }

    /// Real (if simplistic) — fills translated screen-space pixels, used
    /// today for the HUD backdrop/toast-bar clear.
    pub fn fill_rect(&mut self, x: i16, y: i16, w: u8, h: u8, color: u8) {
        for dy in 0..h as i16 {
            for dx in 0..w as i16 {
                self.set_pixel(x + dx, y + dy, color != 0);
            }
        }
    }

    /// Stub — doesn't decode `tiles`; leaves the target area untouched.
    #[allow(clippy::too_many_arguments, unused_variables)]
    pub fn draw_overwrite(
        &mut self,
        x: i16,
        y: i16,
        tiles: &[u8],
        frame: u8,
        mirror: MirrorMode,
        mode: DrawMode,
    ) {
    }

    /// Stub — doesn't decode `tiles`; leaves the target area untouched.
    #[allow(clippy::too_many_arguments, unused_variables)]
    pub fn draw_plus_mask(
        &mut self,
        x: i16,
        y: i16,
        tiles: &[u8],
        frame: u8,
        mirror: MirrorMode,
        mode: DrawMode,
    ) {
    }

    /// Stub — doesn't decode `strings.rs`'s custom char-code encoding.
    #[allow(unused_variables)]
    pub fn draw_string(&mut self, x: i16, y: i16, text: &[u8]) {}

    /// Real — mirrors `arduventure::ArduventureGame::blit_to_rgb565`
    /// exactly (same scale/origin/fg/bg blit over an owned 1bpp buffer).
    #[allow(clippy::too_many_arguments)]
    pub fn blit_to_rgb565(
        &self,
        dst: &mut [u8],
        stride_px: usize,
        origin_x: i32,
        origin_y: i32,
        scale: i32,
        fg: [u8; 2],
        bg: [u8; 2],
    ) {
        for sy in 0..NATIVE_H as usize {
            for sx in 0..NATIVE_W as usize {
                let idx = sy * NATIVE_W as usize + sx;
                let byte = idx / 8;
                let bit = idx % 8;
                let on = (self.buf[byte] >> bit) & 1 != 0;
                let color = if on { fg } else { bg };
                for dy in 0..scale {
                    let dst_y = origin_y + sy as i32 * scale + dy;
                    if dst_y < 0 {
                        continue;
                    }
                    let dst_y = dst_y as usize;
                    for dx in 0..scale {
                        let dst_x = origin_x + sx as i32 * scale + dx;
                        if dst_x < 0 || dst_x >= stride_px as i32 {
                            continue;
                        }
                        let dst_x = dst_x as usize;
                        let didx = (dst_y * stride_px + dst_x) * 2;
                        if didx + 1 < dst.len() {
                            dst[didx] = color[0];
                            dst[didx + 1] = color[1];
                        }
                    }
                }
            }
        }
    }
}
