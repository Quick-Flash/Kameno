/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Small math helpers shared across mob/projectile/effect behavior —
//! verbatim port of `balmung.lua`'s top-level utility functions
//! (balmung.lua:52-95).

use supren_no_panic::no_panic;

/// 8-direction unit-vector components, indexed by the same `dir: u8`
/// (0-7) every `Mob`/`Projectile` uses. *Not* true trigonometric
/// cosine/sine (diagonals use ±1, not ±0.707) — a discrete 8-way
/// movement table, ported byte-for-byte from `balmung.lua`'s `cos`/`sin`
/// arrays (balmung.lua:52-55, including the explicit `cos[0]=1`/
/// `sin[0]=0` — Lua's 1-indexed table literals `{1,0,-1,-1,-1,0,1}` /
/// `{1,1,1,0,-1,-1,-1}` occupy indices 1-7, then index 0 is set
/// separately).
pub const COS: [f32; 8] = [1.0, 1.0, 0.0, -1.0, -1.0, -1.0, 0.0, 1.0];
pub const SIN: [f32; 8] = [0.0, 1.0, 1.0, 1.0, 0.0, -1.0, -1.0, -1.0];

/// balmung.lua:57-63 `addAngles` — wraps a direction sum into 0-7.
///
/// The source's own body (`if sum<0 then sum=sum+8*(sum//8)+8 end`
/// before `return sum%8`) is provably a no-op for every integer input —
/// algebraically, `sum + 8*floor(sum/8) + 8`, taken mod 8, always
/// reduces back to plain `sum mod 8` regardless of that adjustment
/// (verified symbolically, not just spot-checked, before dropping it).
/// `i32::rem_euclid` alone reproduces Lua's `%` (which floors toward
/// negative infinity, unlike Rust's default `%`) for every case.
#[no_panic]
pub fn add_angles(a1: i32, a2: i32) -> i32 {
    (a1 + a2).rem_euclid(8)
}

/// balmung.lua:65-67 `round` — round-half-up (not round-half-to-even).
#[no_panic]
pub fn round(x: f32) -> f32 {
    supren_math::floor(x + 0.5)
}

/// balmung.lua:69-71 `sign`.
#[no_panic]
pub fn sign(x: f32) -> i32 {
    if x > 0.0 {
        1
    } else if x < 0.0 {
        -1
    } else {
        0
    }
}

/// balmung.lua:77-79 `clamp`.
#[no_panic]
pub fn clamp(x: f32, min: f32, max: f32) -> f32 {
    x.max(min).min(max)
}

/// balmung.lua:81-83 `dist1` — Chebyshev distance (max of the two axis
/// deltas), used for vision/aggro-range checks throughout.
#[no_panic]
pub fn dist1(x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    (x2 - x1).abs().max((y2 - y1).abs())
}

/// balmung.lua:85-89 `dist2` — squared Euclidean distance.
#[no_panic]
pub fn dist2(x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let dx = x2 - x1;
    let dy = y2 - y1;
    dx * dx + dy * dy
}

/// balmung.lua:91-95 `atan` — snaps a direction vector to the nearest
/// of the 8 `COS`/`SIN` directions. Not real `atan2`; a cheap
/// octant-comparison approximation, ported exactly (including reusing
/// `round`/`sign` the same way the source does).
#[no_panic]
pub fn atan(x: f32, y: f32) -> u8 {
    let dir = if x > (y / 2.0).abs() {
        (8 + sign(round(y * 2.0 / x))).rem_euclid(8)
    } else if x < -(y / 2.0).abs() {
        4 + sign(round(y * 2.0 / x))
    } else {
        4 - 2 * sign(y)
    };
    dir.rem_euclid(8) as u8
}

/// balmung.lua:128-162 `CastRay` — steps a ray from `(x, y)` in
/// direction `(dx, dy)` cell-by-cell (via the same "distance to the
/// next grid line" trick the source uses, not a per-pixel walk), up to
/// 40 steps, returning the first `SOLID`/`CLIMB`/`GRASS` cell hit (its
/// world-space intersection point and tile id), or `None` if nothing
/// was hit within that many steps.
pub struct RayHit {
    pub x: f32,
    pub y: f32,
    pub cell: u8,
}

#[no_panic]
pub fn cast_ray(mget: impl Fn(i32, i32) -> u8, x: f32, y: f32, dx: f32, dy: f32) -> Option<RayHit> {
    let mut x = x;
    let mut y = y;
    const ITER: i32 = 40;

    for _ in 0..ITER {
        let xdist = if dx > 0.0 {
            8.0 * supren_math::floor(x / 8.0) + 8.0 - x
        } else {
            8.0 * supren_math::ceil(x / 8.0) - 8.0 - x
        };
        let ydist = if dy > 0.0 {
            8.0 * supren_math::floor(y / 8.0) + 8.0 - y
        } else {
            8.0 * supren_math::ceil(y / 8.0) - 8.0 - y
        };

        if (dx * ydist).abs() > (dy * xdist).abs() {
            x += xdist;
            y += xdist * dy / dx;
        } else {
            x += ydist * dx / dy;
            y += ydist;
        }

        let i_lo = supren_math::floor((x - 1.0) / 8.0) as i32;
        let i_hi = supren_math::floor((x + 1.0) / 8.0) as i32;
        let j_lo = supren_math::floor((y - 1.0) / 8.0) as i32;
        let j_hi = supren_math::floor((y + 1.0) / 8.0) as i32;
        for i in i_lo..=i_hi {
            for j in j_lo..=j_hi {
                let cell = mget(i, j);
                if super::data::is_solid(cell)
                    || super::data::is_climb(cell)
                    || super::data::is_grass(cell)
                {
                    return Some(RayHit { x, y, cell });
                }
            }
        }
    }
    None
}

/// Re-exported `libm` trig, so callers (e.g. `Sentinel`'s attack-angle
/// roll, balmung.lua:1601-1603, `math.cos`/`math.sin` on a *continuous*
/// angle rather than the 8-direction table above) don't need their own
/// `libm` import for a one-off call.
#[no_panic]
pub fn cos(radians: f32) -> f32 {
    supren_math::cos(radians)
}

#[no_panic]
pub fn sin(radians: f32) -> f32 {
    supren_math::sin(radians)
}

#[no_panic]
pub fn sqrt(x: f32) -> f32 {
    supren_math::sqrt(x)
}

/// Lua's `math.atan(y, x)` (real, continuous `atan2` — Lua 5.3+'s
/// two-argument form, `y` first) — a genuinely different function from
/// this module's own `atan` above (which snaps to one of the 8
/// `COS`/`SIN` directions). Used by `ArcaneBoss`'s precise projectile-
/// aim math (balmung.lua:2096,2165), which needs the real angle, not an
/// 8-way snap.
#[no_panic]
pub fn atan2(y: f32, x: f32) -> f32 {
    supren_math::atan2(y, x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_angles_wraps_negative_and_positive() {
        assert_eq!(add_angles(3, 4), 7);
        assert_eq!(add_angles(6, 4), 2);
        assert_eq!(add_angles(0, -1), 7);
        assert_eq!(add_angles(-10, 0), 6);
    }

    #[test]
    fn sign_matches_lua() {
        assert_eq!(sign(5.0), 1);
        assert_eq!(sign(-5.0), -1);
        assert_eq!(sign(0.0), 0);
    }

    #[test]
    fn round_half_up() {
        assert_eq!(round(1.5), 2.0);
        assert_eq!(round(1.4), 1.0);
        assert_eq!(round(-1.5), -1.0); // floor(-1.5+0.5) = floor(-1.0) = -1.0
    }

    #[test]
    fn dist1_is_chebyshev() {
        assert_eq!(dist1(0.0, 0.0, 3.0, 5.0), 5.0);
        assert_eq!(dist1(0.0, 0.0, 7.0, 2.0), 7.0);
    }

    #[test]
    fn atan_cardinal_directions() {
        // Pure +x (east): dir 0.
        assert_eq!(atan(10.0, 0.0), 0);
        // Pure -x (west): dir 4.
        assert_eq!(atan(-10.0, 0.0), 4);
    }

    #[test]
    fn cast_ray_hits_solid_tile() {
        // Tile 14 is SOLID+WATER; place it at map cell (5,5) and cast a
        // ray toward it from just outside.
        let mget = |x: i32, y: i32| if (x, y) == (5, 5) { 14u8 } else { 0u8 };
        let hit = cast_ray(mget, 0.0, 44.0, 1.0, 0.0);
        assert!(hit.is_some());
        assert_eq!(hit.unwrap().cell, 14);
    }

    #[test]
    fn cast_ray_returns_none_when_nothing_hit() {
        let mget = |_x: i32, _y: i32| 0u8;
        assert!(cast_ray(mget, 0.0, 0.0, 1.0, 0.0).is_none());
    }
}
