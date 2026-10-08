/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Save/load — a lightweight *checkpoint* of progress, not a pixel-exact
//! mid-air snapshot. Mirrors the Celeste 1 save system design: captures
//! level reached, berries collected, deaths, and elapsed time. Loading a
//! checkpoint re-enters its level fresh at the last checkpoint marker,
//! exactly as a restart would — see `Celeste2Game::load_checkpoint`.

use postcard::experimental::max_size::MaxSize;
use supren_no_panic::no_panic;

use super::MAX_BERRIES;

/// Number of save slots.
pub const SAVE_SLOTS: usize = 3;

/// A checkpoint of progress: enough to resume play, not a full physics
/// snapshot. Level index and collected berry IDs are persisted so the
/// player can resume from where they left off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, MaxSize)]
pub struct Celeste2Checkpoint {
    pub level_index: i32,
    pub level_checkpoint: i32,
    /// Collected berry IDs (level_index * 100 + tile offset). -1 = empty slot.
    pub collected: [i32; MAX_BERRIES],
    pub collected_count: u8,
    pub berry_count: i32,
    pub death_count: i32,
    pub have_grapple: bool,
    pub minutes: i32,
    pub seconds: i32,
}

impl Celeste2Checkpoint {
    /// Number of berries collected, for display.
    #[no_panic]
    pub fn berry_count(&self) -> i32 {
        self.berry_count
    }

    /// Level number (1-8), for display.
    #[no_panic]
    pub fn level_number(&self) -> i32 {
        self.level_index
    }
}

/// The full set of save slots. Saved to flash by the firmware as a single
/// entity — same pattern as Celeste 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, MaxSize)]
pub struct Celeste2SaveSlots {
    pub slots: [Option<Celeste2Checkpoint>; SAVE_SLOTS],
}

impl Celeste2SaveSlots {
    #[no_panic]
    pub const fn const_default() -> Self {
        Self {
            slots: [None; SAVE_SLOTS],
        }
    }

    #[no_panic]
    pub fn any_saved(&self) -> bool {
        self.slots.iter().any(Option::is_some)
    }
}

impl Default for Celeste2SaveSlots {
    #[no_panic]
    fn default() -> Self {
        Self::const_default()
    }
}
