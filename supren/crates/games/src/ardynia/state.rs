/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Persisted save data — verbatim port of `src/state.h`/`src/state.cpp`.
//!
//! The original persists this as one raw `EEPROM.put` of the whole
//! struct (plus a 1-byte magic-id check) via `State::saveToEEPROM`/
//! `State::load`. This port goes through the project's generic flash
//! pipeline instead (`PendingGameData`/`storage.rs`, port phase 8) —
//! `hasUserSaved`/`saveToEEPROM`/`clearEEPROM`/`load` aren't ported here,
//! only the plain data + the pure room-state bit manipulation
//! (`is_triggered`/`set_triggered`).
//!
//! `set_current_room_triggered` needs the current room's index, which
//! comes from the map engine (port phase 4) — not ported yet; callers
//! will call `set_triggered` directly with a precomputed index until
//! then.
//!
//! ardynia:src/state.h ardynia:src/state.cpp

// Counting the overworld as a "dungeon" and all 5 secret areas as a
// single "dungeon".
use supren_no_panic::no_panic;
pub const MAX_DUNGEON_COUNT: usize = 5;
pub const MAX_ROOM_COUNT: usize = 8 * 8 + 7 * 6;
pub const ROOM_STATE_BYTE_COUNT: usize = MAX_ROOM_COUNT / 8 + 1;
pub const DUNGEON_ROOM_OFFSET: u8 = 7 * 6;
pub const MAX_KEYS: u8 = 6;

/// ardynia:src/state.h:17 GameState
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
)]
pub struct ArdyniaSaveData {
    pub total_health: i8,
    pub has_sword: i8,
    pub num_acquired_items: i8,
    pub num_keys: [i8; MAX_DUNGEON_COUNT],
    pub boss_keys: [i8; MAX_DUNGEON_COUNT],
    pub current_dungeon: u8,
    /// One bit per room — see module doc. The `+1` is because the room
    /// count isn't necessarily divisible by 8; there are leftover bits.
    pub room_states: [u8; ROOM_STATE_BYTE_COUNT],
    /// Per-dungeon "visited" fog-of-war bitmap (4 dungeon slots × 64
    /// bits) — independent of `room_states`' one-time-event tracking.
    /// Only 4 slots despite `MAX_DUNGEON_COUNT` being 5 — the original
    /// has no minimap for the 5th "secret areas" pseudo-dungeon.
    pub map_states: [[u8; 8]; 4],
}

impl Default for ArdyniaSaveData {
    /// ardynia:src/state.cpp:64 State::load's no-save-found branch.
    #[no_panic]
    fn default() -> Self {
        ArdyniaSaveData {
            total_health: 2,
            has_sword: 0,
            num_acquired_items: 0,
            num_keys: [0; MAX_DUNGEON_COUNT],
            boss_keys: [0; MAX_DUNGEON_COUNT],
            current_dungeon: 0,
            room_states: [0; ROOM_STATE_BYTE_COUNT],
            map_states: [[0; 8]; 4],
        }
    }
}

impl ArdyniaSaveData {
    /// Whether the player has previously saved. In the original this
    /// checks a magic EEPROM ID byte; here we simply check whether any
    /// room has been triggered or visited (i.e. play has begun).
    ///
    /// ardynia:src/state.cpp:48 State::hasUserSaved
    #[no_panic]
    pub fn has_user_saved(&self) -> bool {
        self.room_states.iter().any(|&b| b != 0)
            || self
                .map_states
                .iter()
                .any(|row| row.iter().any(|&b| b != 0))
    }

    #[no_panic]
    pub fn is_in_dungeon(&self) -> bool {
        self.current_dungeon > 0
    }

    /// Tells whether a given room's state has triggered — if this
    /// returns true, that room's chest is open, its key is taken, etc.
    /// `room_index` is local to whichever map (overworld or dungeon)
    /// `considerMap` should apply the dungeon offset for; pass `false`
    /// when `room_index` already accounts for it.
    ///
    /// ardynia:src/state.cpp:12 State::isTriggered
    #[no_panic]
    pub fn is_triggered(&self, mut room_index: u8, consider_map: bool) -> bool {
        if consider_map && self.is_in_dungeon() {
            room_index += DUNGEON_ROOM_OFFSET;
        }

        let byte_to_grab = (room_index / 8) as usize;
        let bit_to_grab = room_index % 8;
        let bit_mask = 1u8 << bit_to_grab;

        self.room_states
            .get(byte_to_grab)
            .is_some_and(|&bits| bits & bit_mask != 0)
    }

    /// Set a room's state — e.g. after the user takes a key, so it
    /// never respawns. ardynia:src/state.cpp:30 State::setTriggered
    #[no_panic]
    pub fn set_triggered(&mut self, mut room_index: u8) {
        if self.is_in_dungeon() {
            room_index += DUNGEON_ROOM_OFFSET;
        }

        let byte_to_set = (room_index / 8) as usize;
        let bit_to_set = room_index % 8;
        let bit_mask = 1u8 << bit_to_set;

        if let Some(bits) = self.room_states.get_mut(byte_to_set) {
            *bits |= bit_mask;
        }
    }

    /// Fog-of-war: has this room been visited on the current dungeon's
    /// minimap? Only dungeons 0-3 have a minimap (`map_states` has 4
    /// slots) — always `false` beyond that, matching the original's
    /// early-return.
    ///
    /// ardynia:src/map.cpp:11 Map::render's per-room read (`hasVisited`)
    #[no_panic]
    pub fn has_visited_room(&self, room_x: u8, room_y: u8, map_width_in_rooms: u8) -> bool {
        let dungeon_index = self.current_dungeon;
        if dungeon_index > 3 {
            return false;
        }

        let room_index = room_y as u16 * map_width_in_rooms as u16 + room_x as u16;
        let byte_to_grab = (room_index >> 3) as usize;
        let bit_to_grab = room_index % 8;
        let bit_mask = 1u8 << bit_to_grab;

        self.map_states
            .get(dungeon_index as usize)
            .and_then(|states| states.get(byte_to_grab))
            .is_some_and(|&bits| bits & bit_mask != 0)
    }

    /// ardynia:src/map.cpp:42 Map::visitRoom
    #[no_panic]
    pub fn visit_room(&mut self, room_x: u8, room_y: u8, map_width_in_rooms: u8) {
        let dungeon_index = self.current_dungeon;
        if dungeon_index > 3 {
            return;
        }

        let room_index = room_y as u16 * map_width_in_rooms as u16 + room_x as u16;
        let byte_to_set = (room_index >> 3) as usize;
        let bit_to_set = room_index % 8;
        let bit_mask = 1u8 << bit_to_set;

        if let Some(bits) = self
            .map_states
            .get_mut(dungeon_index as usize)
            .and_then(|states| states.get_mut(byte_to_set))
        {
            *bits |= bit_mask;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_matches_original_no_save_defaults() {
        let s = ArdyniaSaveData::default();
        assert_eq!(s.total_health, 2);
        assert_eq!(s.has_sword, 0);
        assert_eq!(s.current_dungeon, 0);
    }

    #[test]
    fn triggered_state_round_trips() {
        let mut s = ArdyniaSaveData::default();
        assert!(!s.is_triggered(5, false));
        s.set_triggered(5);
        assert!(s.is_triggered(5, false));
        // Unrelated room stays untriggered.
        assert!(!s.is_triggered(6, false));
    }

    #[test]
    fn dungeon_offset_separates_overworld_and_dungeon_room_indices() {
        let mut s = ArdyniaSaveData::default();
        s.current_dungeon = 1; // now "in dungeon"
        s.set_triggered(0); // sets bit DUNGEON_ROOM_OFFSET + 0, not bit 0

        // Reading room 0 with consider_map so the same offset is applied
        // sees the trigger...
        assert!(s.is_triggered(0, true));
        // ...but the overworld's own room 0 (raw bit 0, no offset) is
        // untouched — the two maps don't collide.
        assert!(!s.is_triggered(0, false));
    }

    #[test]
    fn room_state_byte_count_covers_all_rooms() {
        assert_eq!(MAX_ROOM_COUNT, 106);
        assert_eq!(ROOM_STATE_BYTE_COUNT, 14);
    }

    #[test]
    fn visited_room_state_round_trips() {
        let mut s = ArdyniaSaveData::default();
        s.current_dungeon = 1; // dungeon 1, has a minimap (0-3)
        assert!(!s.has_visited_room(3, 2, 8));
        s.visit_room(3, 2, 8);
        assert!(s.has_visited_room(3, 2, 8));
        assert!(!s.has_visited_room(3, 3, 8));
    }

    #[test]
    fn no_minimap_beyond_dungeon_3() {
        let mut s = ArdyniaSaveData::default();
        s.current_dungeon = 4; // the "secret areas" pseudo-dungeon
        s.visit_room(0, 0, 8); // no-op, no minimap slot for it
        assert!(!s.has_visited_room(0, 0, 8));
    }
}
