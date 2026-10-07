/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use supren_no_panic::no_panic;
/// Trait for types that produce pseudo-random `usize` values.
/// Implemented by [`XorShift64`].
pub trait RandomGenerator {
    fn next_random(&mut self) -> usize;

    /// Pseudo-random value in `[0, n)`; `0` when `n` is `0`. Equivalent to
    /// `next_random() % n`.
    #[no_panic]
    fn bounded(&mut self, n: usize) -> usize {
        self.next_random() % n.max(1)
    }
}

/// xorshift64 PRNG — small, no-dep randomness for games.
/// Not cryptographic; seeded from uptime at game start.
pub struct XorShift64 {
    state: u64,
}

impl XorShift64 {
    #[no_panic]
    pub const fn new(seed: u64) -> Self {
        Self {
            // xorshift state must be non-zero.
            state: seed | 1,
        }
    }

    /// Arduino-style `random(min, max)` — `min` inclusive, `max` exclusive.
    #[no_panic]
    pub fn range(&mut self, min: i32, max: i32) -> i32 {
        min + self.bounded((max - min) as usize) as i32
    }

    /// Lua-style `math.random(m, n)` — both ends inclusive.
    #[no_panic]
    pub fn range_inclusive(&mut self, lo: i32, hi: i32) -> i32 {
        self.range(lo, hi + 1)
    }

    /// Lua-style `math.random(n)` — `1..=n` inclusive.
    #[no_panic]
    pub fn one_to(&mut self, n: i32) -> i32 {
        self.range_inclusive(1, n)
    }

    /// Lua-style `math.random()` — float in `[0.0, 1.0)`.
    #[no_panic]
    pub fn float01(&mut self) -> f32 {
        self.bounded(1_000_000) as f32 / 1_000_000.0
    }
}

impl RandomGenerator for XorShift64 {
    #[no_panic]
    fn next_random(&mut self) -> usize {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_stays_within_min_inclusive_max_exclusive() {
        let mut rng = XorShift64::new(42);
        for _ in 0..500 {
            let v = rng.range(5, 10);
            assert!((5..10).contains(&v));
        }
    }

    #[test]
    fn range_inclusive_stays_within_both_inclusive_bounds() {
        let mut rng = XorShift64::new(42);
        for _ in 0..500 {
            let v = rng.range_inclusive(30, 60);
            assert!((30..=60).contains(&v));
        }
    }

    #[test]
    fn one_to_stays_within_one_to_n() {
        let mut rng = XorShift64::new(7);
        for _ in 0..500 {
            let v = rng.one_to(2);
            assert!((1..=2).contains(&v));
        }
    }

    #[test]
    fn bounded_is_in_range_and_zero_gives_zero() {
        let mut rng = XorShift64::new(9);
        assert_eq!(rng.bounded(0), 0);
        let mut seen = [false; 7];
        for _ in 0..500 {
            let v = rng.bounded(7);
            assert!(v < 7);
            seen[v] = true;
        }
        assert!(seen.iter().all(|&hit| hit));
    }

    #[test]
    fn float01_stays_in_zero_one_range() {
        let mut rng = XorShift64::new(1);
        for _ in 0..500 {
            let v = rng.float01();
            assert!((0.0..1.0).contains(&v));
        }
    }
}
