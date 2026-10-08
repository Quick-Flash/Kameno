/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Port of `engine/camera.lua` — screen shake decay and a full-screen
//! flash-color overlay countdown. Drawing the flash overlay itself is
//! the renderer's job (`rectfill(0,0,128,128,color)` every frame while
//! `is_flashing()`); this module only owns the timing/decay state.

use crate::pico8::math::{Pico8Rng, p8_rnd};
use supren_no_panic::no_panic;

#[derive(Clone, Copy, Debug, Default)]
pub struct CameraFx {
    shake_mag: f32,
    shaking: bool,
    /// `camzx`/`camzy` — zeroes out shake on that axis while set.
    zx: bool,
    zy: bool,
    flash_countdown: i32,
    flash_color: i32,
    flashing: bool,
    /// `cam_shake_x`/`cam_shake_y` — this frame's shake offset, applied
    /// wherever the source calls `camera(cam_shake_x, cam_shake_y)`.
    pub shake_x: f32,
    pub shake_y: f32,
}

impl CameraFx {
    #[no_panic]
    pub const fn new() -> Self {
        Self {
            shake_mag: 0.0,
            shaking: false,
            zx: false,
            zy: false,
            flash_countdown: 0,
            flash_color: 0,
            flashing: false,
            shake_x: 0.0,
            shake_y: 0.0,
        }
    }

    /// `flash_camera(color, time)`.
    #[no_panic]
    pub fn flash(&mut self, color: i32, time: i32) {
        self.flash_countdown = time;
        self.flash_color = color;
        self.flashing = true;
    }

    /// `shake_camera(magnitude, zx, zy)` — `zx`/`zy` default `false`
    /// when omitted at the call site (`zx or false, zy or false`).
    #[no_panic]
    pub fn shake(&mut self, magnitude: f32, zx: bool, zy: bool) {
        self.shake_mag += magnitude;
        self.shaking = true;
        self.zx = zx;
        self.zy = zy;
    }

    /// `p_shake()` — advances shake decay, called once per frame
    /// (`camera_fx()`'s `if camera_shaking then p_shake() else camera(0,0);
    /// cam_shake_x,y=0,0 end`, folded into one call here since both
    /// branches just settle `shake_x`/`shake_y`).
    #[no_panic]
    pub fn tick_shake(&mut self, rng: &mut Pico8Rng) {
        if !self.shaking {
            self.shake_x = 0.0;
            self.shake_y = 0.0;
            return;
        }
        let x_shake = (16.0 - p8_rnd(rng, 32.0)) * self.shake_mag * if self.zx { 0.0 } else { 1.0 };
        let y_shake = (16.0 - p8_rnd(rng, 32.0)) * self.shake_mag * if self.zy { 0.0 } else { 1.0 };
        self.shake_mag *= 0.8;
        if self.shake_mag < 0.05 {
            self.shake_mag = 0.0;
            self.shaking = false;
            self.zx = false;
            self.zy = false;
        }
        self.shake_x = x_shake;
        self.shake_y = y_shake;
    }

    /// `p_flash`'s countdown half — call once per frame; draw the overlay
    /// (if [`is_flashing`](Self::is_flashing)) before or after per the
    /// renderer's own layering, then call this to age the countdown.
    #[no_panic]
    pub fn tick_flash(&mut self) {
        if !self.flashing {
            return;
        }
        if self.flash_countdown == 0 {
            self.flashing = false;
        } else {
            self.flash_countdown -= 1;
        }
    }

    /// `camera_fx()` runs after `_draw()` in the source.
    #[no_panic]
    pub fn tick_frame_end(&mut self, rng: &mut Pico8Rng) {
        self.tick_shake(rng);
        self.tick_flash();
    }

    #[no_panic]
    pub fn is_flashing(&self) -> bool {
        self.flashing
    }

    #[no_panic]
    pub fn flash_color(&self) -> i32 {
        self.flash_color
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shake_decays_and_eventually_stops() {
        let mut cam = CameraFx::new();
        let mut rng = Pico8Rng { lo: 1, hi: 1 };
        cam.shake(1.0, false, false);
        for _ in 0..200 {
            cam.tick_shake(&mut rng);
        }
        assert!(!cam.shaking, "shake must decay to a stop eventually");
        assert_eq!(cam.shake_x, 0.0);
        assert_eq!(cam.shake_y, 0.0);
    }

    #[test]
    fn zx_zy_zero_that_axis() {
        let mut cam = CameraFx::new();
        let mut rng = Pico8Rng { lo: 1, hi: 1 };
        cam.shake(5.0, true, true);
        cam.tick_shake(&mut rng);
        assert_eq!(cam.shake_x, 0.0);
        assert_eq!(cam.shake_y, 0.0);
    }

    #[test]
    fn flash_countdown_matches_source_draw_frames() {
        let mut cam = CameraFx::new();
        cam.flash(7, 2);
        assert!(cam.is_flashing());
        cam.tick_flash(); // source draw rendered countdown 2
        assert!(cam.is_flashing());
        cam.tick_flash(); // source draw rendered countdown 1
        assert!(cam.is_flashing());
        cam.tick_flash(); // source draw rendered countdown 0
        assert!(!cam.is_flashing());
        cam.tick_flash();
        assert!(!cam.is_flashing());
    }

    #[test]
    fn not_shaking_keeps_offset_at_zero() {
        let mut cam = CameraFx::new();
        let mut rng = Pico8Rng { lo: 1, hi: 1 };
        cam.tick_shake(&mut rng);
        assert_eq!((cam.shake_x, cam.shake_y), (0.0, 0.0));
    }
}
