/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Arduino-style `random(min, max)` (min-inclusive, max-exclusive) on
//! top of the shared xorshift64 PRNG already used by
//! Tetris/Snake/UncleWorm/2048 in this crate. The original relies on
//! `Arduino.h`'s `random()`, not a bespoke PRNG of its own — reusing
//! the existing generator here rather than adding a second
//! implementation gets a different (but equally uniform) sequence,
//! matching this port's stated RNG fidelity rule.

use crate::rng::XorShift64;
use crate::tetris::RandomGenerator;

/// ardynia:Arduino.h `random(min, max)` — `min` inclusive, `max`
/// exclusive, matching every call site in the original source.
pub fn random_range(rng: &mut XorShift64, min: i32, max: i32) -> i32 {
    min + (rng.next_random() % (max - min) as usize) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_within_min_inclusive_max_exclusive_bounds() {
        let mut rng = XorShift64::new(42);
        for _ in 0..200 {
            let v = random_range(&mut rng, 5, 10);
            assert!((5..10).contains(&v));
        }
    }
}
