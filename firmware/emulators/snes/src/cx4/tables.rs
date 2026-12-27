/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The numbers in the chip's own ROM, from the formulas in fullsnes, "SNES Cart Capcom CX4".
//!
//! All are rounded down. With that, the chip's own test of this ROM gives the sum that the Super Famicom
//! Development Wiki has for it (`tests.rs`).

const HALF_PI: f64 = core::f64::consts::FRAC_PI_2;

/// The largest number of 24 bits, for those that do not fit.
const LARGEST: f64 = 0xFF_FFFF as f64;

/// Six tables: 256 inverse numbers and 256 square roots, and then sines, arcsines, tangents and cosines of the
/// first quarter with 128 each.
pub(super) static TABLES: [u32; 1024] = make();

const fn make() -> [u32; 1024] {
    let mut tables = [0; 1024];
    let mut at = 0;
    while at < 256 {
        let number = at as f64;
        tables[at] = if at == 0 { LARGEST as u32 } else { down(8_388_608.0 / number) };
        tables[0x100 + at] = down(1_048_576.0 * root(number));
        at += 1;
    }
    let mut at = 0;
    while at < 128 {
        let part = at as f64 / 128.0;
        let (sine, cosine) = (sine(part * HALF_PI), sine((1.0 - part) * HALF_PI));
        tables[0x200 + at] = down(16_777_216.0 * sine);
        tables[0x280 + at] = down(8_388_608.0 / HALF_PI * arcsine(part));
        tables[0x300 + at] = down(65_536.0 * sine / cosine);
        tables[0x380 + at] = down(16_777_216.0 * cosine);
        at += 1;
    }
    tables
}

/// Rounds down. What is a whole number has to stay that, so it is a little more before.
const fn down(value: f64) -> u32 {
    let value = value + 1e-6;
    if value > LARGEST { LARGEST as u32 } else { value as u32 }
}

const fn root(value: f64) -> f64 {
    if value == 0.0 {
        return 0.0;
    }
    let (mut root, mut round) = (value, 0);
    while round < 20 {
        root = (root + value / root) / 2.0;
        round += 1;
    }
    root
}

/// The series of the sine. An angle of up to a quarter needs few terms.
const fn sine(angle: f64) -> f64 {
    let (mut sum, mut term, mut n) = (0.0, angle, 1.0);
    while n < 40.0 {
        sum += term;
        term *= -angle * angle / ((n + 1.0) * (n + 2.0));
        n += 2.0;
    }
    sum
}

/// The angle with a sine, found by halving.
const fn arcsine(value: f64) -> f64 {
    let (mut low, mut high, mut round) = (0.0, HALF_PI, 0);
    while round < 60 {
        let middle = (low + high) / 2.0;
        if sine(middle) <= value {
            low = middle;
        } else {
            high = middle;
        }
        round += 1;
    }
    low
}
