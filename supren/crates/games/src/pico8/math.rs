/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! PICO-8 math functions — faithful ports of the decomp'd routines from
//! ccleste's float-mode path. These must match the original's behaviour
//! exactly (modulo, sin, rng) to keep gameplay 1:1.

use supren_no_panic::no_panic;

// ── PICO-8 RNG (decomp'd) ──────────────────────────────────────────────

/// PICO-8 RNG state — two 32-bit halves.
#[derive(Clone, Copy)]
pub struct Pico8Rng {
    pub lo: u32,
    pub hi: u32,
}

impl Pico8Rng {
    #[no_panic]
    pub const fn new() -> Self {
        // Non-zero defaults; `srand` should be called before use.
        Self { lo: 0, hi: 1 }
    }

    /// Seed the RNG (decomp'd pico8_srand).
    #[no_panic]
    pub const fn srand(&mut self, mut seed: u32) {
        if seed == 0 {
            self.hi = 0x6000_9755;
            seed = 0xDEAD_BEEF;
        } else {
            self.hi = seed ^ 0xBEAD_29BA;
        }
        let mut round = 0;
        while round < 0x20 {
            self.hi = self.hi.rotate_left(16).wrapping_add(seed);
            seed = seed.wrapping_add(self.hi);
            round += 1;
        }
        self.lo = seed;
    }

    /// Return a random integer in `[0, max)`. Returns 0 when `max == 0`.
    #[no_panic]
    pub const fn random(&mut self, max: u32) -> u32 {
        if max == 0 {
            return 0;
        }
        self.hi = self.hi.rotate_left(16).wrapping_add(self.lo);
        self.lo = self.lo.wrapping_add(self.hi);
        self.hi % max
    }
}

impl Default for Pico8Rng {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

// ── Scalar helpers ──────────────────────────────────────────────────────

/// `pico8 rnd(max)` — random float in `[0, max)`.
#[inline]
#[no_panic]
pub fn p8_rnd(rng: &mut Pico8Rng, max: f32) -> f32 {
    let n = rng.random((max * 65536.0) as u32);
    n as f32 / 65536.0
}

/// `pico8 sin(x)` — PICO-8 sin is negated and uses turns (0..1 = full circle).
// Tried `#[inline(never)]` here to keep libm's sinf body out of every
// caller's stack frame (real, but the specific frame it fixed just got
// backfilled by the games codebase's broader "fractal" stack-bloat
// pattern anyway — see docs this session). Reverted: this function has
// enough call sites across the games crate that de-inlining it shifted
// flash code layout widely, and a real hardware DIAG capture showed
// several *unrelated* flash-resident tasks (ADC_PROCESS, MCP23017)
// regress in CPU cost — cross-core XIP flash-cache contention from the
// layout shift, the same mechanism documented in
// docs/smp-adc-validation.md, not a logic change. Not worth it for a
// stack-frame win that didn't move the aggregate "frames over goal" count.
#[inline]
#[no_panic]
pub fn p8_sin(x: f32) -> f32 {
    -supren_math::sin(x * core::f32::consts::TAU)
}

/// `pico8 cos(x)` — `cos(x) = -sin(x + 0.25)`.
#[inline]
#[no_panic]
pub fn p8_cos(x: f32) -> f32 {
    -p8_sin(x + 0.25)
}

/// `pico8 flr(x)` — floor, returning f32 (like the original C uses int casts
/// in places, but the float version returns float for arithmetic compat).
#[inline]
#[no_panic]
pub fn p8_flr(x: f32) -> f32 {
    supren_math::floor(x)
}

/// `pico8 flr(x)` as `i32`.
#[inline]
#[no_panic]
pub fn p8_flr_i(x: f32) -> i32 {
    supren_math::floor(x) as i32
}

/// `pico8 mid(a, b, c)` — median of the three, order-independent (unlike
/// [`clamp`], which assumes `a <= b`).
#[inline]
#[no_panic]
pub fn p8_mid(a: f32, b: f32, c: f32) -> f32 {
    p8_max(p8_min(a, b), p8_min(p8_max(a, b), c))
}

/// Clamped pico8 `max(a, b)`.
#[inline]
#[no_panic]
pub fn p8_max(a: f32, b: f32) -> f32 {
    supren_math::max(a, b)
}

/// Clamped pico8 `min(a, b)`.
#[inline]
#[no_panic]
pub fn p8_min(a: f32, b: f32) -> f32 {
    supren_math::min(a, b)
}

/// Pico8 `abs(x)`.
#[inline]
#[no_panic]
pub fn p8_abs(x: f32) -> f32 {
    supren_math::abs(x)
}

/// Wrap bounded game coordinates/phases into `[0, b)` for positive `b`.
/// Callers use fixed tile/animation periods, not arbitrary IEEE operands.
/// Power-of-two periods make division/multiplication exact scaling; other
/// periods may round, which is acceptable for their visual animation uses.
#[inline]
#[no_panic]
pub fn p8_modulo(a: f32, b: f32) -> f32 {
    let remainder = a - supren_math::floor(a / b) * b;
    if remainder < 0.0 {
        remainder + b
    } else if remainder >= b {
        0.0
    } else {
        remainder
    }
}

/// `pico8 sqrt(x)` — 0 for negative input, matching real PICO-8 (no NaN).
#[inline]
#[no_panic]
pub fn p8_sqrt(x: f32) -> f32 {
    if x < 0.0 { 0.0 } else { supren_math::sqrt(x) }
}

/// `pico8 atan2(dx, dy)` — angle to point `(dx, dy)` in turns `[0, 1)`,
/// inverting [`p8_cos`]/[`p8_sin`]'s own conventions (`p8_cos(x) =
/// cos(2*pi*x)`, `p8_sin(x) = -sin(2*pi*x)`, derived from their doc
/// comments) rather than assuming a textbook `atan2` — so `p8_cos(a)` and
/// `p8_sin(a)` reconstruct `(dx, dy)`'s *direction* for
/// `a = p8_atan2(dx, dy)`, which is the property callers (e.g. a camera
/// spring pulling toward the origin along the `(camx, camy)` direction)
/// actually depend on. `(0, 0)` returns `0`, matching real PICO-8.
#[inline]
#[no_panic]
pub fn p8_atan2(dx: f32, dy: f32) -> f32 {
    if dx == 0.0 && dy == 0.0 {
        return 0.0;
    }
    let turns = supren_math::atan2(-dy, dx) / core::f32::consts::TAU;
    if turns < 0.0 { turns + 1.0 } else { turns }
}

// ── Game helpers (from celeste.c) ───────────────────────────────────────

/// Clamp `val` to `[a, b]`.
#[inline]
#[no_panic]
pub fn clamp(val: f32, a: f32, b: f32) -> f32 {
    p8_max(a, p8_min(b, val))
}

/// Approach `target` from `val` by at most `amount`.
#[inline]
#[no_panic]
pub fn appr(val: f32, target: f32, amount: f32) -> f32 {
    if val > target {
        p8_max(val - amount, target)
    } else {
        p8_min(val + amount, target)
    }
}

/// Sign of a value: -1, 0, or 1.
#[inline]
#[no_panic]
pub fn sign(v: f32) -> f32 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        0.0
    }
}

/// 50/50 coin flip.
#[inline]
#[no_panic]
pub fn maybe(rng: &mut Pico8Rng) -> bool {
    p8_rnd(rng, 1.0) < 0.5
}

// ── Tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pico8_srand_nonzero() {
        let mut rng = Pico8Rng::new();
        rng.srand(42);
        // After seeding, both halves should be deterministic and non-zero.
        assert_ne!(rng.lo, 0);
        assert_ne!(rng.hi, 0);
        // Two calls with the same seed must produce the same sequence.
        let mut rng2 = Pico8Rng::new();
        rng2.srand(42);
        assert_eq!(rng.random(100), rng2.random(100));
        assert_eq!(rng.random(1000), rng2.random(1000));
    }

    #[test]
    fn test_pico8_srand_zero() {
        let mut rng = Pico8Rng::new();
        rng.srand(0);
        // seed=0 uses the special path; state should be deterministic.
        assert_ne!(rng.lo, 0);
        assert_ne!(rng.hi, 0);
        let mut rng2 = Pico8Rng::new();
        rng2.srand(0);
        assert_eq!(rng.lo, rng2.lo);
        assert_eq!(rng.hi, rng2.hi);
    }

    #[test]
    fn test_random_in_range() {
        let mut rng = Pico8Rng::new();
        rng.srand(123);
        for _ in 0..200 {
            let v = rng.random(10);
            assert!(v < 10);
        }
        assert_eq!(rng.random(0), 0);
    }

    #[test]
    fn test_p8_rnd_range() {
        let mut rng = Pico8Rng::new();
        rng.srand(99);
        for _ in 0..200 {
            let v = p8_rnd(&mut rng, 5.0);
            assert!(v >= 0.0 && v < 5.0);
        }
    }

    #[test]
    fn test_p8_sin_cos() {
        // sin(0) in PICO-8 is -sin(0) = 0
        assert!((p8_sin(0.0)).abs() < 1e-6);
        // sin(0.25) in PICO-8 = -sin(pi/2) = -1
        assert!((p8_sin(0.25) - (-1.0)).abs() < 1e-5);
        // cos(0) = -sin(0.25) = 1
        assert!((p8_cos(0.0) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn test_p8_modulo() {
        assert!((p8_modulo(5.5, 3.0) - 2.5).abs() < 1e-6);
        assert!((p8_modulo(-1.0, 3.0) - 2.0).abs() < 1e-6);
    }

    #[test]
    fn tile_wrap_preserves_fixed_point_collision_edges() {
        const UNIT: i32 = 65_536;
        for tile in -16..=16 {
            for edge in [0, 2, 6, 8] {
                for delta in [-1, 0, 1] {
                    let units = (tile * 8 + edge) * UNIT + delta;
                    let coordinate = units as f32 / UNIT as f32;
                    let expected = units.rem_euclid(8 * UNIT) as f32 / UNIT as f32;
                    let wrapped = p8_modulo(coordinate, 8.0);
                    assert_eq!(wrapped, expected, "coordinate={coordinate}");
                    assert_eq!(wrapped <= 2.0, expected <= 2.0);
                    assert_eq!(wrapped >= 6.0, expected >= 6.0);
                }
            }
        }
    }

    #[test]
    fn test_p8_mid() {
        assert_eq!(p8_mid(5.0, 1.0, 0.0), 1.0);
        assert_eq!(p8_mid(1.0, 5.0, 0.0), 1.0);
        assert_eq!(p8_mid(0.0, 1.0, 5.0), 1.0);
        assert_eq!(p8_mid(3.0, 3.0, 3.0), 3.0);
    }

    #[test]
    fn test_helpers() {
        assert_eq!(sign(5.0), 1.0);
        assert_eq!(sign(-3.0), -1.0);
        assert_eq!(sign(0.0), 0.0);
        assert_eq!(clamp(10.0, 0.0, 5.0), 5.0);
        assert_eq!(clamp(-2.0, 0.0, 5.0), 0.0);
        assert_eq!(appr(5.0, 3.0, 1.0), 4.0);
        assert_eq!(appr(1.0, 3.0, 1.0), 2.0);
        assert_eq!(appr(3.0, 3.0, 1.0), 3.0);
    }

    #[test]
    fn test_p8_sqrt() {
        assert_eq!(p8_sqrt(9.0), 3.0);
        assert_eq!(p8_sqrt(0.0), 0.0);
        // Real PICO-8 returns 0 for negative input, not NaN.
        assert_eq!(p8_sqrt(-4.0), 0.0);
    }

    #[test]
    fn test_p8_atan2_range_and_origin() {
        assert_eq!(p8_atan2(0.0, 0.0), 0.0);
        for &(dx, dy) in &[
            (1.0, 0.0),
            (0.0, 1.0),
            (-1.0, 0.0),
            (0.0, -1.0),
            (1.0, 1.0),
            (-3.0, 2.0),
        ] {
            let a = p8_atan2(dx, dy);
            assert!((0.0..1.0).contains(&a), "{dx},{dy} -> {a}");
        }
    }

    #[test]
    fn test_p8_atan2_inverts_cos_sin() {
        // The property callers actually rely on (e.g. hot_wax's camera
        // spring): p8_cos(a)/p8_sin(a) must reconstruct (dx,dy)'s
        // direction for a = p8_atan2(dx,dy).
        for &(dx, dy) in &[
            (1.0, 0.0),
            (0.0, 1.0),
            (-1.0, 0.0),
            (0.0, -1.0),
            (3.0, 4.0),
            (-2.0, -5.0),
            (7.0, -1.0),
        ] {
            let r = p8_sqrt(dx * dx + dy * dy);
            let a = p8_atan2(dx, dy);
            assert!(
                (p8_cos(a) * r - dx).abs() < 1e-3,
                "dx mismatch for {dx},{dy}"
            );
            assert!(
                (p8_sin(a) * r - dy).abs() < 1e-3,
                "dy mismatch for {dx},{dy}"
            );
        }
    }
}
