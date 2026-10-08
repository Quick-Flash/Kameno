/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `cartdata("hotwax_remy")` / `dget`/`dset(DIFF, score)` (`hot_wax.p8:4`,
//! `:1346-1349`). One high score per difficulty, indexed by `DIFF` (1–3).
//!
//! PICO-8 numbers are 16.16 fixed-point throughout, and `draw_ui` splits
//! the stored score back into integer/fractional halves to display it
//! (`hot_wax.p8:1355`) — so scores are stored here as raw 16.16 (`i32`,
//! value = real score × 65536), not as plain integers, to keep that
//! display code byte-for-byte faithful.

use supren_no_panic::no_panic;
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Default,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
)]
pub struct HotWaxSave {
    /// Index 0 = DIFF 1 (normal), 1 = DIFF 2 (hard), 2 = DIFF 3 (wax
    /// whisperer) — `dget(DIFF)`/`dset(DIFF, ..)` use 1-based DIFF
    /// directly as the `dget`/`dset` slot; stored 0-based here.
    pub high_scores: [i32; 3],
}

impl HotWaxSave {
    /// `dget(diff)` — `diff` is 1..=3, matching the source's `DIFF` global.
    #[no_panic]
    pub fn get(&self, diff: i32) -> i32 {
        self.high_scores
            .get((diff - 1) as usize)
            .copied()
            .unwrap_or(0)
    }

    /// `dset(diff, score)`.
    #[no_panic]
    pub fn set(&mut self, diff: i32, score: i32) {
        if let Some(slot) = self.high_scores.get_mut((diff - 1) as usize) {
            *slot = score;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_set_round_trip_per_difficulty() {
        let mut save = HotWaxSave::default();
        save.set(1, 100 << 16);
        save.set(3, 250 << 16);
        assert_eq!(save.get(1), 100 << 16);
        assert_eq!(save.get(2), 0);
        assert_eq!(save.get(3), 250 << 16);
    }
}
