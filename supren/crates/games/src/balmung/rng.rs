/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `math.random` on top of the shared xorshift64 PRNG already used by
//! Tetris/Snake/UncleWorm/2048/Ardynia in this crate — same fidelity
//! rule as Ardynia's own `rng.rs`: reuse the existing generator rather
//! than add a second implementation, accepting a different (but
//! equally uniform) sequence than the original's `math.random`.
//!
//! `balmung.lua:73-75` — `rf`/`r1`/`r2` are all just aliases for plain
//! `math.random` (not distinct wrapper functions with different
//! semantics): `rf=math.random; r1=math.random; r2=math.random`. Lua's
//! `math.random` is overloaded by argument count: no args → float in
//! `[0,1)`; one arg `n` → integer in `[1,n]`; two args `(m,n)` →
//! integer in `[m,n]` — both ends **inclusive**, unlike
//! `ardynia::rng::random_range`'s Arduino-style max-exclusive.

use crate::rng::XorShift64;
use crate::tetris::RandomGenerator;

/// `math.random(m, n)` — both ends inclusive. Matches every `r2(lo,hi)`
/// call site.
pub fn random_int(rng: &mut XorShift64, lo: i32, hi: i32) -> i32 {
    lo + (rng.next_random() % (hi - lo + 1) as usize) as i32
}

/// `math.random(n)` — `1..=n` inclusive. Matches every `r1(n)` call site.
pub fn random_int1(rng: &mut XorShift64, n: i32) -> i32 {
    random_int(rng, 1, n)
}

/// `math.random()` — float in `[0, 1)`. Matches every `rf()` call site.
pub fn random_float(rng: &mut XorShift64) -> f32 {
    (rng.next_random() % 1_000_000) as f32 / 1_000_000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_int_stays_within_inclusive_bounds() {
        let mut rng = XorShift64::new(42);
        for _ in 0..500 {
            let v = random_int(&mut rng, 30, 60);
            assert!((30..=60).contains(&v));
        }
    }

    #[test]
    fn random_int1_stays_within_one_to_n() {
        let mut rng = XorShift64::new(7);
        for _ in 0..500 {
            let v = random_int1(&mut rng, 2);
            assert!((1..=2).contains(&v));
        }
    }

    #[test]
    fn random_float_stays_in_zero_one_range() {
        let mut rng = XorShift64::new(1);
        for _ in 0..500 {
            let v = random_float(&mut rng);
            assert!((0.0..1.0).contains(&v));
        }
    }
}
