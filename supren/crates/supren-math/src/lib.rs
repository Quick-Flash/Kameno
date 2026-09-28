/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Float math that maps to Cortex-M33 FPU instructions where libm would use
//! software routines.

#![no_std]
#![feature(core_float_math)]

/// Square root. One `vsqrt.f32` on the device (libm's `sqrtf` is software).
/// Both are correctly rounded IEEE square roots, so results are identical.
#[inline(always)]
pub fn sqrt(x: f32) -> f32 {
    core::f32::math::sqrt(x)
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
