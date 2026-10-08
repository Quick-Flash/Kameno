/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Persisted save data — mirrors `player.lua`'s `plr_stats` table, minus
//! `entry_x`/`entry_y` (pure room-transition scratch: `map_entry_exit`
//! and checkpoint-respawn both recompute them fresh from
//! `checkpoint_x`/`checkpoint_y` every load, so they're never durable
//! state worth persisting — same reasoning this project's other ports
//! already apply to their own transient fields).
//!
//! One save, no slots (unlike Celeste/Blood Moon's 3-slot systems) —
//! `plr_stats` is a single global table in the source, not a per-slot
//! array; matches Ardynia/Balmung's single-save shape.
//!
//! Size is derived automatically via `postcard::MaxSize`, not hand-measured
//! (see `crates/games/src/storage_size.rs`).

use postcard::experimental::max_size::MaxSize;
use supren_no_panic::no_panic;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, MaxSize)]
pub struct FissureBladeSaveData {
    pub current_hp: i16,
    pub max_hp: i16,
    pub ammo: u8,
    pub max_num_heals: u8,
    pub num_heals: u8,
    pub beat_boss_1: bool,
    pub beat_boss_2: bool,
    pub beat_boss_3: bool,
    pub beat_boss_3_phase2: bool,
    pub checkpoint_x: i16,
    pub checkpoint_y: i16,
    pub checkpoint_map_x: i16,
    pub checkpoint_map_y: i16,
    /// `plr_stats.can_leave_room` — false while a boss fight is active
    /// (`create_boss` clears it, `boss_death` restores it); persisted so
    /// reloading mid-fight doesn't let the player walk out of the arena.
    pub can_leave_room: bool,
}

impl FissureBladeSaveData {
    /// `reset_plr_stats()`'s fresh-save defaults (`player.lua`): 25/25 hp,
    /// 4 ammo, 3/3 heals, no bosses beaten, spawn checkpoint at (64, 64)
    /// in room (0, 0).
    #[no_panic]
    pub const fn new_game() -> Self {
        Self {
            current_hp: 25,
            max_hp: 25,
            ammo: 4,
            max_num_heals: 3,
            num_heals: 3,
            beat_boss_1: false,
            beat_boss_2: false,
            beat_boss_3: false,
            beat_boss_3_phase2: false,
            checkpoint_x: 0,
            checkpoint_y: 0,
            checkpoint_map_x: 0,
            checkpoint_map_y: 0,
            can_leave_room: true,
        }
    }
}

impl Default for FissureBladeSaveData {
    #[no_panic]
    fn default() -> Self {
        Self::new_game()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_game_matches_reset_plr_stats_defaults() {
        let s = FissureBladeSaveData::new_game();
        assert_eq!(s.current_hp, 25);
        assert_eq!(s.max_hp, 25);
        assert_eq!(s.ammo, 4);
        assert_eq!(s.num_heals, 3);
        assert_eq!(s.max_num_heals, 3);
        assert!(!s.beat_boss_1 && !s.beat_boss_2 && !s.beat_boss_3 && !s.beat_boss_3_phase2);
        assert!(s.can_leave_room);
    }

    #[test]
    fn default_matches_new_game() {
        assert_eq!(
            FissureBladeSaveData::default(),
            FissureBladeSaveData::new_game()
        );
    }
}
