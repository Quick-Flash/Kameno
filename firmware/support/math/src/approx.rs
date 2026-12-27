/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The `f32` trigonometric and exponential approximations the firmware uses
//! (ported from a C math library for Cortex-M), re-exported from the crate root.
//!
//! Estimated Cortex-M33 cost (see `docs/performance/math.md`):
//! [`sin`]/[`cos`] ~31-42 cycles, [`sincos`] ~47-54, [`sin_fast`]/[`cos_fast`]
//! ~26-30, [`atan2`] ~80-116, [`acos`]/[`asin`] ~47-55, [`exp`]/[`exp2`] ~45-55.
//! Errors: `sin`/`cos` 7e-7 over one turn and 7e-6 at 100 rad, `atan2` 5e-7,
//! `acos`/`asin` 7e-5, `exp` 1e-5 relative.
//!
//! Where the C code writes `(i & 1) ? a : b` this keeps the same branch; the
//! compiler is free to turn it into a predicated move.

// Constants keep the C source's digits so they can be diffed against it.
#![allow(clippy::excessive_precision)]

use crate::{abs, max, min, round, sqrt};
use kameno_no_panic::no_panic;

const PI: f32 = core::f32::consts::PI;
const FRAC_PI_2: f32 = core::f32::consts::FRAC_PI_2;
const FRAC_2_PI: f32 = core::f32::consts::FRAC_2_PI;

/// Sine for `x` in `[-pi/4, pi/4]`: Taylor series, degree-9 odd polynomial.
#[inline]
#[no_panic]
pub fn sin_fast(x: f32) -> f32 {
    const C1: f32 = 1.0;
    const C3: f32 = -0.166_666_666_666_666_67; // -1/3!
    const C5: f32 = 0.008_333_333_333_333_333; //  1/5!
    const C7: f32 = -0.000_198_412_698_412_698_41; // -1/7!
    const C9: f32 = 0.000_002_755_731_922_398_589_3; //  1/9!
    let x2 = x * x;
    x * (C1 + x2 * (C3 + x2 * (C5 + x2 * (C7 + x2 * C9))))
}

/// Cosine for `x` in `[-pi/4, pi/4]`: Taylor series, degree-8 even polynomial.
#[inline]
#[no_panic]
pub fn cos_fast(x: f32) -> f32 {
    const C0: f32 = 1.0;
    const C2: f32 = -0.5; // -1/2
    const C4: f32 = 0.041_666_666_666_666_664; //  1/24
    const C6: f32 = -0.001_388_888_888_888_889; // -1/720
    const C8: f32 = 0.000_024_801_587_301_587_3; //  1/40320
    let x2 = x * x;
    C0 + x2 * (C2 + x2 * (C4 + x2 * (C6 + x2 * C8)))
}

/// `sin(pi/2 * r)` for `r` in `[-0.5, 0.5]`: minimum-degree (5) odd polynomial.
#[inline]
#[no_panic]
fn sin_poly(r: f32) -> f32 {
    const C1: f32 = 1.570_788_468_983_057;
    const C3: f32 = -0.645_711_990_181_946;
    const C5: f32 = 0.077_667_393_626_301;
    let r2 = r * r;
    r * (C1 + r2 * (C3 + r2 * C5))
}

/// `cos(pi/2 * r)` for `r` in `[-0.5, 0.5]`: minimum-degree (6) even polynomial.
#[inline]
#[no_panic]
fn cos_poly(r: f32) -> f32 {
    const C2: f32 = -1.233_697_953_970_536;
    const C4: f32 = 0.253_606_361_920_527;
    const C6: f32 = -0.020_426_250_304_794;
    let r2 = r * r;
    1.0 + r2 * (C2 + r2 * (C4 + r2 * C6))
}

/// Splits `rad` into a quadrant count and a remainder in `[-0.5, 0.5]` quarter turns.
#[inline(always)]
#[no_panic]
fn quadrant(rad: f32) -> (i32, f32) {
    let x = rad * FRAC_2_PI;
    let q = round(x);
    (q as i32, x - q)
}

/// Sine of any `rad`. Accurate to the C library's claim of >20 bits.
#[inline]
#[no_panic]
pub fn sin(rad: f32) -> f32 {
    let (i, r) = quadrant(rad);
    let y = if i & 1 != 0 { cos_poly(r) } else { sin_poly(r) };
    if i & 2 != 0 { -y } else { y }
}

/// Cosine of any `rad`.
#[inline]
#[no_panic]
pub fn cos(rad: f32) -> f32 {
    let (i, r) = quadrant(rad);
    let y = if i & 1 != 0 {
        -sin_poly(r)
    } else {
        cos_poly(r)
    };
    if i & 2 != 0 { -y } else { y }
}

/// Sine and cosine of any `rad`, sharing the argument reduction.
#[inline]
#[no_panic]
pub fn sincos(rad: f32) -> (f32, f32) {
    let (i, r) = quadrant(rad);
    let s = sin_poly(r);
    let c = cos_poly(r);
    let sv = if i & 1 != 0 { c } else { s };
    let cv = if i & 1 != 0 { -s } else { c };
    if i & 2 != 0 { (-sv, -cv) } else { (sv, cv) }
}

/// Arccosine for `x` in `[-1, 1]`.
#[inline]
#[no_panic]
pub fn acos(x: f32) -> f32 {
    const A0: f32 = 1.570_728_8;
    const A1: f32 = -0.212_114_4;
    const A2: f32 = 0.074_261_0;
    const A3: f32 = -0.018_729_3;
    let z = abs(x);
    let y = sqrt(max(0.0, 1.0 - z)) * (A0 + z * (A1 + z * (A2 + z * A3)));
    if x < 0.0 { PI - y } else { y }
}

/// Arcsine for `x` in `[-1, 1]`.
#[inline]
#[no_panic]
pub fn asin(x: f32) -> f32 {
    FRAC_PI_2 - acos(x)
}

/// Four-quadrant arctangent of `y / x`, in `[-pi, pi]`: a rational function
/// of the smaller-over-larger ratio.
#[inline]
#[no_panic]
pub fn atan2(y: f32, x: f32) -> f32 {
    const N1: f32 = 3.145_516_658_848_36e-7;
    const N2: f32 = 0.999_973_566_139_87;
    const N3: f32 = 0.147_440_070_582_976_84;
    const N4: f32 = 0.309_981_429_235_135_3;
    const N5: f32 = 0.050_301_764_258_721_75;
    const D1: f32 = 0.147_103_913_365_246_9;
    const D2: f32 = 0.644_464_067_689_154_8;
    let abs_x = abs(x);
    let abs_y = abs(y);
    let z = max(abs_x, abs_y);
    let r = if z != 0.0 { min(abs_x, abs_y) / z } else { 0.0 };
    let mut s = -((((N5 * r - N4) * r - N3) * r - N2) * r - N1) / ((D2 * r + D1) * r + 1.0);
    if abs_y > abs_x {
        s = FRAC_PI_2 - s;
    }
    if x < 0.0 {
        s = PI - s;
    }
    if y < 0.0 {
        s = -s;
    }
    s
}

/// `e^x`, by building a float from the integer `x / ln 2` and a polynomial
/// correction. Saturates to 0 and to infinity-ish at the ends.
#[inline]
#[no_panic]
pub fn exp(x: f32) -> f32 {
    const C1: f32 = 12_102_203.161_561_4;
    const C2: f32 = 1_065_353_216.0;
    const C3: f32 = 2_139_095_040.0;
    let a = C1 * x + C2;
    let b = if a < C3 { a } else { C3 };
    let c = if b > 0.0 { b as i32 } else { 0 };
    let scale = f32::from_bits((c & 0x7F80_0000) as u32);
    let m = f32::from_bits(((c & 0x007F_FFFF) | 0x3F80_0000) as u32);
    scale
        * (0.509_871_020_343_597_8
            + m * (0.312_146_713_032_169_9
                + m * (0.166_617_139_319_965_97
                    + m * (-2.190_619_930_492_150_8e-3 + m * 1.355_574_723_475_848_4e-2))))
}

/// `2^x`, as `exp(x ln 2)`; same range and accuracy as [`exp`].
#[inline]
#[no_panic]
pub fn exp2(x: f32) -> f32 {
    exp(x * core::f32::consts::LN_2)
}
