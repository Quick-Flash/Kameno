/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Float math that maps to Cortex-M33 FPU instructions where libm would use
//! software routines.

#![no_std]
#![feature(core_float_math)]

use supren_no_panic::no_panic;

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

#[cfg(test)]
mod tests {
    #[test]
    fn sqrt_matches_ieee() {
        assert_eq!(super::sqrt(2.0), 2.0f32.sqrt());
        assert_eq!(super::sqrt(0.0), 0.0);
        assert!(super::sqrt(-1.0).is_nan());
    }
}
