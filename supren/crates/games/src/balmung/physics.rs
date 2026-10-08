/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Shared collision primitive — verbatim port of `balmung.lua`'s
//! `BoxSolid` (balmung.lua:34-50). Free function (not a `Mob` method):
//! also used directly by `Projectile`'s own wall-collision check
//! (phase 5's port of `Projectile.Update`, balmung.lua:396-399), which
//! isn't a `Mob` at all.

use supren_no_panic::no_panic;

/// Whether any tile the `w`×`h` box at `(x, y)` (top-left corner, same
/// convention as the source) overlaps is `SOLID`, or (unless `climb`)
/// `CLIMB`.
#[no_panic]
pub fn box_solid(
    mget: &impl Fn(i32, i32) -> u8,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    climb: bool,
) -> bool {
    let l = supren_math::floor(x / 8.0) as i32;
    let r = supren_math::floor((x + w) / 8.0) as i32;
    let u = supren_math::floor(y / 8.0) as i32;
    let d = supren_math::floor((y + h) / 8.0) as i32;
    for i in l..=r {
        for j in u..=d {
            let tile = mget(i, j);
            if super::data::is_solid(tile) || (!climb && super::data::is_climb(tile)) {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_solid_tile_in_box() {
        let mget = |x: i32, y: i32| if (x, y) == (2, 2) { 14u8 } else { 0u8 };
        assert!(box_solid(&mget, 16.0, 16.0, 4.0, 4.0, false));
        assert!(!box_solid(&mget, 100.0, 100.0, 4.0, 4.0, false));
    }

    #[test]
    fn climb_tiles_only_block_when_not_climbing() {
        // Tile 17 is CLIMB but not SOLID.
        let mget = |x: i32, y: i32| if (x, y) == (2, 2) { 17u8 } else { 0u8 };
        assert!(box_solid(&mget, 16.0, 16.0, 4.0, 4.0, false));
        assert!(!box_solid(&mget, 16.0, 16.0, 4.0, 4.0, true));
    }
}
