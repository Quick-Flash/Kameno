/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::game::Character;
use postcard::experimental::max_size::MaxSize;
use supren_no_panic::no_panic;

pub(super) const SAVE_SLOTS: usize = 3;

/// Progress at level entry. Loading restarts level; no live actor state saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, MaxSize)]
pub struct MarioCheckpoint {
    pub(super) level: u8,
    pub(super) character: Character,
    pub(super) power: u8,
    pub(super) lives: i16,
    pub(super) coins: u8,
    pub(super) score: u32,
    pub(super) quest: bool,
    pub(super) minus: bool,
}

impl MarioCheckpoint {
    #[no_panic]
    pub(super) fn is_valid(self) -> bool {
        (1..=32).contains(&self.level)
            && (1..=3).contains(&self.power)
            && self.lives > 0
            && self.coins < 100
    }
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, MaxSize,
)]
pub struct MarioSaveSlots {
    pub(super) slots: [Option<MarioCheckpoint>; SAVE_SLOTS],
}
