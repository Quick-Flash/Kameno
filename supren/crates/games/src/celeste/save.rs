/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Save/load — a lightweight *checkpoint* of progress, not a pixel-exact
//! mid-air snapshot. PICO-8 Celeste has no save system at all; this adds
//! one in the spirit of a level-select checkpoint: room reached, fruit
//! collected, deaths, dash upgrades, and elapsed time. Loading a checkpoint
//! re-enters its room fresh, at the room's normal spawn point, exactly as a
//! new room load would (not resuming mid-air) — see `CelesteGame::load_checkpoint`.

use postcard::experimental::max_size::MaxSize;
use supren_no_panic::no_panic;

use super::FRUIT_COUNT;

/// Number of save slots.
pub const SAVE_SLOTS: usize = 3;

/// A checkpoint of progress: enough to resume play, not a full physics
/// snapshot. Room coordinates and `got_fruit` bits index the same way as
/// `CelesteGame::room` / `CelesteGame::got_fruit`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, MaxSize)]
pub struct CelesteCheckpoint {
    pub room_x: i32,
    pub room_y: i32,
    /// Bitmask over room index (`room_x % 8 + room_y * 8`), bit set = collected.
    pub got_fruit: u32,
    pub deaths: i32,
    pub max_djump: i32,
    pub minutes: i16,
    pub seconds: i32,
}

impl CelesteCheckpoint {
    /// Number of fruit collected — `got_fruit`'s popcount, for display.
    #[no_panic]
    pub fn fruit_count(&self) -> u32 {
        self.got_fruit.count_ones()
    }

    /// 0-indexed room number (`0..30`), for display (rooms are shown 1-indexed).
    #[no_panic]
    pub fn room_number(&self) -> i32 {
        self.room_x % 8 + self.room_y * 8
    }
}

/// The full set of save slots. Saved to flash by the firmware as a single
/// entity (all `SAVE_SLOTS` at once) — simpler than per-slot flash keys, and
/// tiny either way (a handful of small integers per slot).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, MaxSize)]
pub struct CelesteSaveSlots {
    pub slots: [Option<CelesteCheckpoint>; SAVE_SLOTS],
}

impl CelesteSaveSlots {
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

impl Default for CelesteSaveSlots {
    #[no_panic]
    fn default() -> Self {
        Self::const_default()
    }
}

// `got_fruit`'s bitmask must have enough bits for every room's fruit.
const _: () = assert!(FRUIT_COUNT <= u32::BITS as usize);
