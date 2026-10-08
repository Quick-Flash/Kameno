/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The game's own camera bookkeeping — verbatim port of `balmung.lua`'s
//! `camera` table + `LockCamera`/`UnlockCamera`/`ShakeCamera` helpers
//! (balmung.lua:172-193). Not part of the `Tic80` platform layer (see
//! `tic80.rs`'s module doc for why): this game does its own manual
//! camera-offset subtraction before ever calling `spr`/`map`, so
//! `Camera` is plain game state, not a platform primitive.
//!
//! `x`/`y` (and `real_x`/`real_y`) are `f32`, matching `Player`'s own
//! position type — `real_x`/`real_y` are seeded from `player.x`/`.y`
//! (`balmung.lua:544-545`), which can carry a fractional part from
//! `Mob::mv`'s sub-pixel accumulation, so an integer camera position
//! would silently truncate that.

use super::tic80::Tic80;
use supren_no_panic::no_panic;

pub struct Camera {
    /// The position actually used for drawing this frame — set equal to
    /// `real_x`/`real_y` each frame in `UpdateGame` (balmung.lua:2951-2952,
    /// 3014-3015), then possibly nudged by `shake`.
    pub x: f32,
    pub y: f32,
    /// The "true" tracked position, eased toward the player (or the lock
    /// target) each frame — see the game-state-machine phase's camera
    /// follow logic (`UpdateGame`, balmung.lua:2991-3013).
    pub real_x: f32,
    pub real_y: f32,
    /// Frames of shake remaining. balmung.lua:191-193 `ShakeCamera`.
    pub shake: i32,
    pub lock: bool,
    pub lock_x: f32,
    pub lock_y: f32,
}

/// balmung.lua's vertical follow constants (`-68`/`-58`/`-78`,
/// balmung.lua:545,3008-3011) are tuned to center the player in
/// TIC-80's native 136px-tall viewport — rescaled by
/// `VISIBLE_H/136` for this port's extended vertical viewport
/// (`renderer::VISIBLE_H`), per the port plan's canvas-fit decision.
/// `X` needs no rescaling (`renderer::NATIVE_W` is still 240,
/// unchanged from TIC-80's native width). `Y_OFFSET` (`88`, `68*176/136`)
/// is the scaled centering offset; `Y_FOLLOW_NEAR`/`Y_FOLLOW_FAR`
/// (`75`/`101`, straddling `Y_OFFSET` the same ratio as the original's
/// `-58`/`-78` around `-68`) are the follow deadzone `game.rs`'s
/// camera-update uses. Re-derive these (`68`/`58`/`78` × `VISIBLE_H/136`)
/// if `VISIBLE_H` changes again — see its own doc comment for why it
/// was cut down from an earlier, slower-to-render value.
pub const Y_OFFSET: f32 = 88.0;
pub const Y_FOLLOW_NEAR: f32 = 75.0;
pub const Y_FOLLOW_FAR: f32 = 101.0;

impl Camera {
    #[no_panic]
    pub fn new(player_x: f32, player_y: f32) -> Self {
        // balmung.lua:544-545 — seeded from the player's spawn position,
        // offset so the player isn't glued to the corner of the view.
        // `Y_OFFSET` (not the source's literal `68`) — see its own doc
        // comment for the rescaling.
        Self {
            x: 0.0,
            y: 0.0,
            real_x: player_x - 120.0,
            real_y: player_y - Y_OFFSET,
            shake: 0,
            lock: false,
            lock_x: 0.0,
            lock_y: 0.0,
        }
    }

    /// balmung.lua:182-186 LockCamera
    #[no_panic]
    pub fn lock_to(&mut self, x: f32, y: f32) {
        self.lock = true;
        self.lock_x = x;
        self.lock_y = y;
    }

    /// balmung.lua:187-189 UnlockCamera
    #[no_panic]
    pub fn unlock(&mut self) {
        self.lock = false;
    }

    /// balmung.lua:191-193 ShakeCamera — only ever *increases* the shake
    /// counter, never shortens an already-longer shake in progress.
    #[no_panic]
    pub fn shake_by(&mut self, amt: i32) {
        if amt > self.shake {
            self.shake = amt;
        }
    }

    /// The map-cell column/row `real_x`/`real_y` falls in — floor
    /// division matching Lua's `//` (which floors toward negative
    /// infinity, unlike Rust's `as i32` truncation-toward-zero; matters
    /// once the camera can go negative, e.g. near the map's edges).
    #[no_panic]
    pub fn tile_x(&self) -> i32 {
        supren_math::floor(self.real_x / 8.0) as i32
    }

    #[no_panic]
    pub fn tile_y(&self) -> i32 {
        supren_math::floor(self.real_y / 8.0) as i32
    }

    /// balmung.lua:195-203 `sprc` — draws a sprite at world position
    /// `(x, y)`, applying this camera's manual offset (the `x-camera.x,
    /// y-camera.y` subtraction every draw call in the source does — see
    /// `tic80.rs`'s module doc for why that's plain game-side math here
    /// rather than a platform-level `camera()` primitive).
    #[allow(clippy::too_many_arguments)]
    #[no_panic]
    pub fn sprc(
        &self,
        tic: &mut impl Tic80,
        id: i32,
        x: f32,
        y: f32,
        colorkey: i32,
        scale: i32,
        flip: i32,
        rotate: i32,
        w: i32,
        h: i32,
    ) {
        tic.spr(
            id,
            (x - self.x) as i32,
            (y - self.y) as i32,
            colorkey,
            scale,
            flip,
            rotate,
            w,
            h,
        );
    }

    /// balmung.lua:164-170,205-209 `spr45`/`spr45c` — picks between
    /// sprite `id` (facing `r`'s even half-steps) and `id+w` (the
    /// odd/diagonal-pose variant), at half the angular resolution
    /// (`r//2` quarter-turns), then camera-offsets like `sprc`. `r` is
    /// the full 8-direction facing (0-7); `w`/`h` as in `spr`.
    #[allow(clippy::too_many_arguments)]
    #[no_panic]
    pub fn spr45c(
        &self,
        tic: &mut impl Tic80,
        id: i32,
        x: f32,
        y: f32,
        colorkey: i32,
        scale: i32,
        flip: i32,
        r: u8,
        w: i32,
        h: i32,
    ) {
        let r = r % 8;
        let rotate = (r / 2) as i32;
        let sprite_id = if r.is_multiple_of(2) { id } else { id + w };
        self.sprc(tic, sprite_id, x, y, colorkey, scale, flip, rotate, w, h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_seeds_from_player_position() {
        let cam = Camera::new(300.0, 900.0);
        assert_eq!(cam.real_x, 180.0);
        assert_eq!(cam.real_y, 900.0 - Y_OFFSET);
        assert!(!cam.lock);
    }

    #[test]
    fn shake_only_increases() {
        let mut cam = Camera::new(0.0, 0.0);
        cam.shake_by(10);
        assert_eq!(cam.shake, 10);
        cam.shake_by(5);
        assert_eq!(
            cam.shake, 10,
            "a smaller shake must not shorten one in progress"
        );
        cam.shake_by(20);
        assert_eq!(cam.shake, 20);
    }

    #[test]
    fn lock_and_unlock() {
        let mut cam = Camera::new(0.0, 0.0);
        cam.lock_to(50.0, 60.0);
        assert!(cam.lock);
        assert_eq!((cam.lock_x, cam.lock_y), (50.0, 60.0));
        cam.unlock();
        assert!(!cam.lock);
    }

    #[test]
    fn tile_floor_matches_lua_floor_division() {
        let mut cam = Camera::new(0.0, 0.0);
        cam.real_x = -1.0;
        cam.real_y = -9.0;
        // Lua: (-1)//8 == -1, (-9)//8 == -2 (floors toward -inf).
        assert_eq!(cam.tile_x(), -1);
        assert_eq!(cam.tile_y(), -2);
    }
}
