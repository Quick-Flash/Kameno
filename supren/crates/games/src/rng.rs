/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::tetris::RandomGenerator;

/// xorshift64 PRNG — small, no-dep randomness for piece selection.
/// Not cryptographic; seeded from uptime at game start.
pub struct XorShift64 {
    state: u64,
}

impl XorShift64 {
    pub fn new(seed: u64) -> Self {
        Self {
            // xorshift state must be non-zero.
            state: seed | 1,
        }
    }
}

impl RandomGenerator for XorShift64 {
    fn next_random(&mut self) -> usize {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x as usize
    }
}
