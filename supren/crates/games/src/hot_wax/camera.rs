/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `init_camera`/`update_camera`/`get_camera`/`push_camera`/`add_shake`
//! (`hot_wax.p8:1819-1877`) — a spring-toward-origin camera with
//! decaying shake and a separate slide-in/out offset (`transx`/`transy`)
//! used to park the board off-screen during the title screen.
//!
//! Ported now (phase 4) even though the plan originally bucketed camera
//! work under "Presentation" (phase 7): `update_game` calls
//! `update_camera()` unconditionally every frame and `init_game` calls
//! `init_camera()`, so the turn loop can't run without it. Only the
//! *use* of shake/push in draw code (phase 7) is actually deferred —
//! this module itself is complete, not a stub.

use crate::pico8::math::{Pico8Rng, p8_atan2, p8_cos, p8_flr, p8_max, p8_sin, p8_sqrt};
use supren_no_panic::no_panic;

/// `lerp_to(a,b,i,m)` (`hot_wax.p8:1953`) — lerp `a` toward `b` by
/// fraction `i`, snapping to `b` once within `m`.
#[no_panic]
fn lerp_to(a: f32, b: f32, i: f32, m: f32) -> f32 {
    let r = (1.0 - i) * a + i * b;
    if (b - r).abs() < m { b } else { r }
}

/// `round(n) = flr(n+0.5)` (`hot_wax.p8:1939`).
#[no_panic]
fn round(n: f32) -> i32 {
    p8_flr(n + 0.5) as i32
}

#[derive(Clone, Copy)]
pub struct Camera {
    cam_x: f32,
    cam_y: f32,
    cam_vx: f32,
    cam_vy: f32,
    shk_x: f32,
    shk_y: f32,
    trans_x: f32,
    trans_y: f32,
}

impl Camera {
    /// `init_camera()` — `hot_wax.p8:1819`. `trans_x` starts at -40 (board
    /// parked off-screen left) and `trans_y` at 32, matching the source's
    /// literal `pip"0,0,0,0,0,0,-40,32"`.
    #[no_panic]
    pub fn new() -> Self {
        Self {
            cam_x: 0.0,
            cam_y: 0.0,
            cam_vx: 0.0,
            cam_vy: 0.0,
            shk_x: 0.0,
            shk_y: 0.0,
            trans_x: -40.0,
            trans_y: 32.0,
        }
    }

    /// `update_camera()` — `hot_wax.p8:1823`. `title_or_gameover` is
    /// `TITLE or GAMEOVER` at the call site.
    #[no_panic]
    pub fn update(&mut self, title_or_gameover: bool, rng: &mut Pico8Rng) {
        self.trans_x = lerp_to(
            self.trans_x,
            if title_or_gameover { -40.0 } else { 0.0 },
            0.1,
            1.0,
        );
        self.trans_y = lerp_to(self.trans_y, 0.0, 0.1, 1.0);

        if self.shk_x.abs() + self.shk_y.abs() < 0.7 {
            self.shk_x = 0.0;
            self.shk_y = 0.0;
        } else {
            self.shk_x *= -(0.4 + crate::pico8::math::p8_rnd(rng, 0.2));
            self.shk_y *= -(0.4 + crate::pico8::math::p8_rnd(rng, 0.2));
        }

        self.cam_x += self.cam_vx;
        self.cam_y += self.cam_vy;

        if self.cam_x.abs() + self.cam_y.abs() > 0.5 {
            let a = p8_atan2(self.cam_x, self.cam_y);
            let d = p8_sqrt(self.cam_x * self.cam_x + self.cam_y * self.cam_y);
            // `vd` (sqrt of velocity magnitude) is computed in the
            // source (hot_wax.p8:1841) but never used — a dead local,
            // not ported.

            self.cam_vx -= p8_cos(a) * (0.25 + p8_max(d - 2.0, 0.0) * 0.1);
            self.cam_vy -= p8_sin(a) * (0.25 + p8_max(d - 2.0, 0.0) * 0.1);

            self.cam_vx = lerp_to(self.cam_vx, 0.0, 0.4, 0.1);
            self.cam_vy = lerp_to(self.cam_vy, 0.0, 0.4, 0.1);

            self.cam_x = lerp_to(self.cam_x, 0.0, 0.2, 0.1);
            self.cam_y = lerp_to(self.cam_y, 0.0, 0.2, 0.1);
        } else {
            self.cam_x = 0.0;
            self.cam_y = 0.0;
        }
    }

    /// `get_camera()` — `hot_wax.p8:1856`.
    #[no_panic]
    pub fn get(&self) -> (i32, i32) {
        (
            round(self.cam_x + self.shk_x + self.trans_x),
            round(self.cam_y + self.shk_y + self.trans_y),
        )
    }

    /// `push_camera(a, pow)` — `hot_wax.p8:1860`.
    #[no_panic]
    pub fn push(&mut self, a: f32, pow: f32) {
        self.cam_vx += pow * p8_cos(a);
        self.cam_vy += pow * p8_sin(a);
        self.cam_x += pow * p8_cos(a);
        self.cam_y += pow * p8_sin(a);
    }

    /// `add_shake(p)` — `hot_wax.p8:1867`.
    #[no_panic]
    pub fn add_shake(&mut self, p: f32, rng: &mut Pico8Rng) {
        let a = crate::pico8::math::p8_rnd(rng, 1.0);
        self.shk_x += p * p8_cos(a);
        self.shk_y += p * p8_sin(a);
    }
}

impl Default for Camera {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_camera_starts_parked_offscreen_left() {
        let cam = Camera::new();
        // trans_x=-40, everything else 0 -> get() reports x=-40.
        assert_eq!(cam.get(), (-40, 32));
    }

    #[test]
    fn update_slides_trans_toward_zero_when_not_title_or_gameover() {
        let mut cam = Camera::new();
        let mut rng = Pico8Rng::new();
        rng.srand(1);
        for _ in 0..200 {
            cam.update(false, &mut rng);
        }
        let (x, y) = cam.get();
        assert_eq!(x, 0);
        assert_eq!(y, 0);
    }

    #[test]
    fn update_holds_trans_x_negative_while_title_or_gameover() {
        let mut cam = Camera::new();
        let mut rng = Pico8Rng::new();
        rng.srand(1);
        for _ in 0..200 {
            cam.update(true, &mut rng);
        }
        let (x, _) = cam.get();
        assert_eq!(x, -40);
    }

    #[test]
    fn shake_decays_to_zero() {
        let mut cam = Camera::new();
        let mut rng = Pico8Rng::new();
        rng.srand(2);
        cam.add_shake(5.0, &mut rng);
        assert!(cam.shk_x.abs() + cam.shk_y.abs() > 0.0);
        for _ in 0..200 {
            cam.update(false, &mut rng);
        }
        assert_eq!(cam.shk_x, 0.0);
        assert_eq!(cam.shk_y, 0.0);
    }

    #[test]
    fn push_camera_moves_position_and_velocity_together() {
        let mut cam = Camera::new();
        cam.push(0.0, 10.0); // angle 0 turns -> p8_cos(0)=1, p8_sin(0)=0
        assert!((cam.cam_x - 10.0).abs() < 1e-4);
        assert!((cam.cam_vx - 10.0).abs() < 1e-4);
        assert!(cam.cam_y.abs() < 1e-4);
    }

    #[test]
    fn camera_springs_back_toward_origin_after_a_push() {
        let mut cam = Camera::new();
        let mut rng = Pico8Rng::new();
        rng.srand(3);
        cam.push(0.0, 10.0);
        for _ in 0..500 {
            cam.update(false, &mut rng);
        }
        assert!(cam.cam_x.abs() < 0.5, "cam_x settled at {}", cam.cam_x);
        assert!(cam.cam_y.abs() < 0.5, "cam_y settled at {}", cam.cam_y);
    }
}
