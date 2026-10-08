/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Float math for the firmware, in place of `libm`.
//!
//! `libm` computes `sinf`/`cosf`/`powf` in `f64`, which the RP2350's
//! single-precision FPU runs in software, and its table lookups carry bounds
//! checks the `no-panic` prover cannot discharge. Everything here is `f32`,
//! panic-free, and either one FPU instruction (`sqrt`, `floor`, `ceil`, `trunc`,
//! `round`, `abs`, `min`, `max`, `mul_add`) or a short polynomial.
//!
//! The trigonometric and exponential functions live in `approx.rs`; their
//! accuracy tests (against `libm`'s `f64`) are in `accuracy.rs`.

#![no_std]
#![feature(core_float_math)]

use supren_no_panic::no_panic;

mod approx;
pub use approx::{acos, asin, atan2, cos, cos_fast, exp, exp2, sin, sin_fast, sincos};

#[cfg(test)]
extern crate std;
#[cfg(test)]
mod accuracy;

/// Square root. One `vsqrt.f32` on the device (libm's `sqrtf` is software).
/// Both are correctly rounded IEEE square roots, so results are identical.
#[inline(always)]
#[no_panic]
pub fn sqrt(x: f32) -> f32 {
    core::f32::math::sqrt(x)
}

/// Round down using the target's floating-point instruction when available.
#[inline(always)]
#[no_panic]
pub fn floor(x: f32) -> f32 {
    core::f32::math::floor(x)
}

/// Round toward zero using the target's floating-point instruction when available.
#[inline(always)]
#[no_panic]
pub fn trunc(x: f32) -> f32 {
    core::f32::math::trunc(x)
}

/// Compute `x * y + z` with one rounding, avoiding cancellation in phase math.
#[inline(always)]
#[no_panic]
pub fn mul_add(x: f32, y: f32, z: f32) -> f32 {
    core::f32::math::mul_add(x, y, z)
}

/// Round up.
#[inline(always)]
#[no_panic]
pub fn ceil(x: f32) -> f32 {
    core::f32::math::ceil(x)
}

/// Round to nearest, halves away from zero (`libm::roundf`).
#[inline(always)]
#[no_panic]
pub fn round(x: f32) -> f32 {
    core::f32::math::round(x)
}

/// Absolute value.
#[inline(always)]
#[no_panic]
pub fn abs(x: f32) -> f32 {
    x.abs()
}

/// Larger of two values; a NaN argument yields the other one.
#[inline(always)]
#[no_panic]
pub fn max(x: f32, y: f32) -> f32 {
    x.max(y)
}

/// Smaller of two values; a NaN argument yields the other one.
#[inline(always)]
#[no_panic]
pub fn min(x: f32, y: f32) -> f32 {
    x.min(y)
}

#[cfg(test)]
mod tests {
    #[test]
    fn sqrt_matches_ieee() {
        assert_eq!(super::sqrt(2.0), 2.0f32.sqrt());
        assert_eq!(super::sqrt(0.0), 0.0);
        assert!(super::sqrt(-1.0).is_nan());
    }

    #[test]
    fn rounding_matches_libm() {
        for n in -4000..=4000 {
            let x = n as f32 * 0.37;
            assert_eq!(super::ceil(x), libm::ceilf(x));
            assert_eq!(super::round(x), libm::roundf(x));
            assert_eq!(super::floor(x), libm::floorf(x));
            assert_eq!(super::trunc(x), libm::truncf(x));
            assert_eq!(super::abs(x), libm::fabsf(x));
        }
    }
}
