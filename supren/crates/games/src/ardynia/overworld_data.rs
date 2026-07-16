/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Overworld map data — verbatim port of `src/overworld.h`.
//!
//! `OVERWORLD_MAP` is the RLE-compressed tile layout for all 7×6 = 42
//! room slots: a 4-byte header (`[length_lo, length_hi, width_in_rooms,
//! height_in_rooms]`), then `width*height` little-endian `u16` byte
//! offsets (one per room, into the compressed blob that follows), then
//! the nibble-packed, run-length-compressed tile data itself. See the
//! port's map-engine phase for the decompressor
//! (`TileRoom::loadRoom` in the original).
//!
//! `OVERWORLD_ENTITY_DEFS[room_y][room_x]` gives that room's raw entity
//! byte stream: a count byte, then `count` × `(misc_and_entity_type,
//! xy)` pairs (see `entity_types::misc_and_entity_type`/`xy`). Empty
//! rooms point at `EMPTY_ROOM` (`[0]` — zero entities). This collapses
//! the original's 3-level PROGMEM pointer-to-pointer-to-pointer table
//! (`overworld_entities[y][x]` → row array → room array) into a plain
//! 2D array of slices — no pointer-chasing needed once it isn't
//! PROGMEM-addressed.
//!
//! `OVERWORLD_TELEPORTERS` is a flat `(dest_room_x, dest_room_y)` byte
//! pair table — a `TELEPORTER` entity's misc field indexes into it.
//!
//! `src/rooms.h`'s alternate `RoomDef` format is dead/vestigial code in
//! the original (never `#include`d) — not ported.
//!
//! ardynia:src/overworld.h

use super::entity_types::*;

/// Zero-entity room placeholder — ardynia:src/emptyRoom.h
pub const EMPTY_ROOM: [u8; 1] = [0];

// ardynia:src/overworld.h:9 overworld_map
pub const OVERWORLD_MAP: [u8; 446] = [
    190, 1, 7, 6, 0, 0, 10, 0, 19, 0, 28, 0, 37, 0, 43, 0, 48, 0, 61, 0, 69, 0, 79, 0, 83, 0, 90,
    0, 100, 0, 108, 0, 116, 0, 125, 0, 131, 0, 136, 0, 146, 0, 152, 0, 158, 0, 168, 0, 176, 0, 180,
    0, 189, 0, 198, 0, 212, 0, 220, 0, 233, 0, 242, 0, 247, 0, 253, 0, 7, 1, 16, 1, 27, 1, 38, 1,
    46, 1, 55, 1, 65, 1, 74, 1, 83, 1, 92, 1, 0x44, 0x4f, 0x06, 0x44, 0x4f, 0x06, 0x2f, 0x20, 0x2f,
    0x20, 0x66, 0xf1, 0xb6, 0x6f, 0x20, 0x6f, 0x20, 0x6f, 0x10, 0xbb, 0x4f, 0x0b, 0x00, 0x4f, 0x20,
    0xf1, 0x4f, 0x30, 0xf2, 0xb4, 0xf2, 0x0f, 0x14, 0x04, 0x4f, 0x20, 0x40, 0xfb, 0x4f, 0x20, 0x4f,
    0x10, 0x40, 0xfa, 0x4f, 0x30, 0x4f, 0x26, 0x44, 0x6f, 0x14, 0x06, 0x04, 0x74, 0x00, 0x50, 0x00,
    0xcf, 0x06, 0x44, 0x40, 0x2f, 0x20, 0x2f, 0x20, 0xf3, 0x68, 0xf2, 0x30, 0x06, 0xf2, 0x06, 0xf1,
    0x06, 0x6f, 0x10, 0x3f, 0x10, 0x40, 0xff, 0x00, 0x0f, 0x34, 0xf2, 0x04, 0xf2, 0x04, 0xf3, 0x0f,
    0x34, 0x4f, 0x10, 0xf1, 0x4f, 0x10, 0x44, 0x00, 0x04, 0xf2, 0x00, 0x4f, 0x26, 0xf2, 0x06, 0xf2,
    0x06, 0xf2, 0x04, 0xf4, 0x6f, 0x44, 0x00, 0xf1, 0x40, 0x04, 0x44, 0x44, 0x47, 0xf0, 0x4f, 0x20,
    0x4f, 0x20, 0xf3, 0x40, 0x4f, 0x10, 0x4f, 0xa0, 0x4f, 0x20, 0xf3, 0x4f, 0xc0, 0xf1, 0x40, 0x4b,
    0xbb, 0x44, 0x4f, 0x10, 0x4f, 0x20, 0x40, 0xf3, 0x40, 0x4f, 0xf0, 0x04, 0x0f, 0x04, 0x00, 0xf2,
    0x04, 0xf9, 0x04, 0x0f, 0x24, 0x44, 0x00, 0x44, 0x4f, 0x20, 0x44, 0x00, 0x40, 0xf5, 0x40, 0xf3,
    0x41, 0xf2, 0x02, 0xf2, 0x02, 0xf2, 0x00, 0x4f, 0xf0, 0xf4, 0x00, 0x00, 0xf1, 0x40, 0x04, 0xf2,
    0x04, 0xf2, 0x0f, 0x14, 0x47, 0xf1, 0x4f, 0x00, 0x6f, 0x20, 0x60, 0x0f, 0x34, 0x40, 0xf0, 0x40,
    0x00, 0x40, 0x04, 0x00, 0x04, 0x00, 0x40, 0x44, 0x40, 0x04, 0x40, 0x0f, 0x24, 0x04, 0xf2, 0x04,
    0x00, 0xf6, 0x40, 0xf0, 0x40, 0x44, 0x00, 0x04, 0x04, 0x44, 0xf0, 0x04, 0x44, 0x00, 0xf0, 0x40,
    0x2f, 0x20, 0x2f, 0x20, 0x2f, 0x20, 0x2f, 0x10, 0x40, 0xff, 0x00, 0x04, 0xf2, 0x00, 0x00, 0xf1,
    0x4f, 0xd0, 0xf0, 0x40, 0xf3, 0x4f, 0x10, 0x44, 0xf1, 0x04, 0x44, 0xf0, 0x04, 0x40, 0x44, 0x40,
    0x04, 0x44, 0xf2, 0x04, 0xf2, 0x0f, 0x34, 0xf3, 0x4f, 0x00, 0x66, 0x6f, 0x00, 0x66, 0x64, 0x00,
    0x04, 0x44, 0x40, 0x0f, 0x14, 0x00, 0xf1, 0x40, 0x0f, 0x14, 0x00, 0xf0, 0x40, 0x2f, 0x10, 0x4f,
    0x36, 0x2f, 0x10, 0x4f, 0x36, 0x4f, 0x20, 0x66, 0xf1, 0x04, 0x6f, 0x10, 0xf3, 0x60, 0x00, 0x0f,
    0x04, 0x00, 0x0f, 0x04, 0xf2, 0x04, 0xf3, 0x60, 0x4f, 0x00, 0x44, 0x4f, 0x20, 0x4f, 0x20, 0xf3,
    0x60, 0xf0, 0x47, 0x44, 0xf2, 0x04, 0xf2, 0x04, 0xf3, 0x60, 0x40, 0x00, 0xf0, 0x4f, 0x20, 0x4f,
    0x20, 0xf3, 0x60, 0x40, 0x0f, 0x04, 0x00, 0x0f, 0x04, 0xf1, 0x04, 0x4f, 0x36,
];

// ardynia:src/overworld.h:604 overworld_teleporters
pub const OVERWORLD_TELEPORTERS: [u8; 16] = [3, 7, 0, 7, 4, 2, 1, 4, 6, 0, 7, 4, 7, 5, 7, 6];

// ── Per-room entity defs ─────────────────────────────────────────────
// ardynia:src/overworld.h:102-602 overworld_room{X}_{Y}

pub const OVERWORLD_ROOM_0_0: [u8; 5] = [
    2,
    misc_and_entity_type(0, SECRET_WALL),
    xy(16, 16),
    misc_and_entity_type(2, TELEPORTER),
    xy(16, 16),
];

pub const OVERWORLD_ROOM_0_1: [u8; 5] = [
    2,
    misc_and_entity_type(0, SUNKEN_BRIDGE),
    xy(48, 32),
    misc_and_entity_type(0, SWITCH),
    xy(64, 12),
];

pub const OVERWORLD_ROOM_0_2: [u8; 9] = [
    4,
    misc_and_entity_type(LAST_TORCH_OPENS_DOORS, TORCH),
    xy(40, 16),
    misc_and_entity_type(0, TRIGGER_DOOR),
    xy(48, 16),
    misc_and_entity_type(3, TELEPORTER),
    xy(48, 0),
    misc_and_entity_type(LAST_TORCH_OPENS_DOORS, TORCH),
    xy(64, 16),
];

pub const OVERWORLD_ROOM_0_3: [u8; 9] = [
    4,
    misc_and_entity_type(THREE_SWITCHES_ONE_BOOMERANG, BLOB),
    xy(8, 24),
    misc_and_entity_type(0, SWITCH),
    xy(32, 36),
    misc_and_entity_type(0, SWITCH),
    xy(48, 36),
    misc_and_entity_type(0, SWITCH),
    xy(64, 36),
];

pub const OVERWORLD_ROOM_0_4: [u8; 5] = [
    2,
    misc_and_entity_type(THREE_SWITCHES_ONE_BOOMERANG, BLOB),
    xy(16, 20),
    misc_and_entity_type(THREE_SWITCHES_ONE_BOOMERANG, BLOB),
    xy(24, 28),
];

pub const OVERWORLD_ROOM_0_5: [u8; 5] = [
    2,
    misc_and_entity_type(0, KEY),
    xy(48, 36),
    misc_and_entity_type(THREE_SWITCHES_ONE_BOOMERANG, BLOB),
    xy(16, 12),
];

pub const OVERWORLD_ROOM_1_0: [u8; 5] = [
    2,
    misc_and_entity_type(0, SNAKE),
    xy(40, 16),
    misc_and_entity_type(0, SNAKE),
    xy(64, 20),
];

pub const OVERWORLD_ROOM_1_4: [u8; 5] = [
    2,
    misc_and_entity_type(0, BLOB),
    xy(40, 28),
    misc_and_entity_type(0, BLOB),
    xy(56, 36),
];

pub const OVERWORLD_ROOM_1_5: [u8; 5] = [
    2,
    misc_and_entity_type(0, SNAKE),
    xy(80, 44),
    misc_and_entity_type(0, SNAKE),
    xy(40, 36),
];

pub const OVERWORLD_ROOM_2_0: [u8; 3] = [1, misc_and_entity_type(HEART, CHEST), xy(64, 20)];

pub const OVERWORLD_ROOM_2_1: [u8; 7] = [
    3,
    misc_and_entity_type(0, BLOB),
    xy(48, 16),
    misc_and_entity_type(0, BLOB),
    xy(56, 24),
    misc_and_entity_type(0, BLOB),
    xy(48, 28),
];

pub const OVERWORLD_ROOM_2_2: [u8; 3] = [
    1,
    misc_and_entity_type(THREE_SWITCHES_ONE_BOOMERANG, BLOB),
    xy(48, 20),
];

pub const OVERWORLD_ROOM_2_3: [u8; 9] = [
    4,
    misc_and_entity_type(0, CHEST),
    xy(48, 28),
    misc_and_entity_type(0, CHEST),
    xy(64, 28),
    misc_and_entity_type(0, CHEST),
    xy(80, 28),
    misc_and_entity_type(OPEN_CHESTS_IN_RIGHT_ORDER, SUNKEN_BRIDGE),
    xy(16, 36),
];

pub const OVERWORLD_ROOM_2_5: [u8; 5] = [
    2,
    misc_and_entity_type(0, SECRET_WALL),
    xy(80, 16),
    misc_and_entity_type(6, TELEPORTER),
    xy(80, 16),
];

pub const OVERWORLD_ROOM_3_0: [u8; 3] = [1, misc_and_entity_type(0, LOCK), xy(64, 32)];

pub const OVERWORLD_ROOM_3_1: [u8; 5] = [
    2,
    misc_and_entity_type(0, LOCK),
    xy(96, 32),
    misc_and_entity_type(0, SKELETON),
    xy(48, 20),
];

pub const OVERWORLD_ROOM_3_2: [u8; 5] = [
    2,
    misc_and_entity_type(SWORD, CHEST),
    xy(32, 20),
    misc_and_entity_type(0, HEART),
    xy(96, 20),
];

pub const OVERWORLD_ROOM_3_3: [u8; 7] = [
    3,
    misc_and_entity_type(0, SUNKEN_BRIDGE),
    xy(64, 36),
    misc_and_entity_type(0, SWITCH),
    xy(40, 28),
    misc_and_entity_type(5, TELEPORTER),
    xy(16, 0),
];

pub const OVERWORLD_ROOM_3_5: [u8; 7] = [
    3,
    misc_and_entity_type(0, BLOB),
    xy(24, 44),
    misc_and_entity_type(0, BLOB),
    xy(56, 44),
    misc_and_entity_type(0, BLOB),
    xy(40, 44),
];

pub const OVERWORLD_ROOM_4_0: [u8; 3] = [1, misc_and_entity_type(0, BLOB), xy(24, 36)];

pub const OVERWORLD_ROOM_4_3: [u8; 5] = [
    2,
    misc_and_entity_type(0, SECRET_WALL),
    xy(64, 0),
    misc_and_entity_type(4, TELEPORTER),
    xy(64, 0),
];

pub const OVERWORLD_ROOM_4_5: [u8; 11] = [
    5,
    misc_and_entity_type(1, TELEPORTER),
    xy(64, 0),
    misc_and_entity_type(0, BAT),
    xy(96, 44),
    misc_and_entity_type(0, BAT),
    xy(64, 20),
    misc_and_entity_type(0, BAT),
    xy(72, 48),
    misc_and_entity_type(0, BAT),
    xy(80, 20),
];

pub const OVERWORLD_ROOM_5_0: [u8; 7] = [
    3,
    misc_and_entity_type(0, BLOB),
    xy(32, 36),
    misc_and_entity_type(0, BLOB),
    xy(48, 36),
    misc_and_entity_type(0, BLOB),
    xy(64, 36),
];

pub const OVERWORLD_ROOM_5_1: [u8; 5] = [
    2,
    misc_and_entity_type(0, SNAKE),
    xy(88, 20),
    misc_and_entity_type(0, SNAKE),
    xy(32, 36),
];

pub const OVERWORLD_ROOM_5_2: [u8; 5] = [
    2,
    misc_and_entity_type(0, SKELETON),
    xy(56, 40),
    misc_and_entity_type(0, SKELETON),
    xy(32, 36),
];

pub const OVERWORLD_ROOM_5_3: [u8; 3] = [1, misc_and_entity_type(HEART, CHEST), xy(32, 28)];

pub const OVERWORLD_ROOM_5_4: [u8; 7] = [
    3,
    misc_and_entity_type(0, BAT),
    xy(72, 24),
    misc_and_entity_type(0, BAT),
    xy(88, 36),
    misc_and_entity_type(0, BAT),
    xy(104, 24),
];

pub const OVERWORLD_ROOM_5_5: [u8; 9] = [
    4,
    misc_and_entity_type(0, SKELETON),
    xy(16, 32),
    misc_and_entity_type(0, SKELETON),
    xy(32, 32),
    misc_and_entity_type(0, SKELETON),
    xy(48, 48),
    misc_and_entity_type(0, SKELETON),
    xy(64, 48),
];

pub const OVERWORLD_ROOM_6_0: [u8; 3] = [1, misc_and_entity_type(0, TELEPORTER), xy(80, 16)];

pub const OVERWORLD_ROOM_6_1: [u8; 5] = [
    2,
    misc_and_entity_type(0, SECRET_WALL),
    xy(48, 16),
    misc_and_entity_type(7, TELEPORTER),
    xy(48, 16),
];

pub const OVERWORLD_ROOM_6_2: [u8; 3] = [1, misc_and_entity_type(0, SECRET_WALL), xy(64, 48)];

pub const OVERWORLD_ROOM_6_3: [u8; 3] = [1, misc_and_entity_type(0, LOCK), xy(0, 16)];

pub const OVERWORLD_ROOM_6_4: [u8; 3] = [1, misc_and_entity_type(0, SKELETON), xy(16, 36)];

pub const OVERWORLD_ROOM_6_5: [u8; 5] = [
    2,
    misc_and_entity_type(0, SKELETON),
    xy(72, 36),
    misc_and_entity_type(0, SKELETON),
    xy(56, 36),
];
// ── Entity-defs lookup table ─────────────────────────────────────────
// ardynia:src/overworld.h:620-693 overworld_row0..5, overworld_entities
pub const OVERWORLD_ENTITY_DEFS: [[&[u8]; 7]; 6] = [
    [
        &OVERWORLD_ROOM_0_0,
        &OVERWORLD_ROOM_1_0,
        &OVERWORLD_ROOM_2_0,
        &OVERWORLD_ROOM_3_0,
        &OVERWORLD_ROOM_4_0,
        &OVERWORLD_ROOM_5_0,
        &OVERWORLD_ROOM_6_0,
    ],
    [
        &OVERWORLD_ROOM_0_1,
        &EMPTY_ROOM,
        &OVERWORLD_ROOM_2_1,
        &OVERWORLD_ROOM_3_1,
        &EMPTY_ROOM,
        &OVERWORLD_ROOM_5_1,
        &OVERWORLD_ROOM_6_1,
    ],
    [
        &OVERWORLD_ROOM_0_2,
        &EMPTY_ROOM,
        &OVERWORLD_ROOM_2_2,
        &OVERWORLD_ROOM_3_2,
        &EMPTY_ROOM,
        &OVERWORLD_ROOM_5_2,
        &OVERWORLD_ROOM_6_2,
    ],
    [
        &OVERWORLD_ROOM_0_3,
        &EMPTY_ROOM,
        &OVERWORLD_ROOM_2_3,
        &OVERWORLD_ROOM_3_3,
        &OVERWORLD_ROOM_4_3,
        &OVERWORLD_ROOM_5_3,
        &OVERWORLD_ROOM_6_3,
    ],
    [
        &OVERWORLD_ROOM_0_4,
        &OVERWORLD_ROOM_1_4,
        &EMPTY_ROOM,
        &EMPTY_ROOM,
        &EMPTY_ROOM,
        &OVERWORLD_ROOM_5_4,
        &OVERWORLD_ROOM_6_4,
    ],
    [
        &OVERWORLD_ROOM_0_5,
        &OVERWORLD_ROOM_1_5,
        &OVERWORLD_ROOM_2_5,
        &OVERWORLD_ROOM_3_5,
        &OVERWORLD_ROOM_4_5,
        &OVERWORLD_ROOM_5_5,
        &OVERWORLD_ROOM_6_5,
    ],
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_header_matches_declared_dims() {
        assert_eq!(OVERWORLD_MAP[2], 7); // width in rooms
        assert_eq!(OVERWORLD_MAP[3], 6); // height in rooms
    }

    #[test]
    fn teleporters_are_room_coordinate_pairs() {
        assert_eq!(OVERWORLD_TELEPORTERS.len() % 2, 0);
        assert_eq!(OVERWORLD_TELEPORTERS.len() / 2, 8);
    }

    #[test]
    fn entity_defs_room_count_matches_first_byte() {
        // Every non-empty room's first byte is its entity count, and the
        // rest of the array is exactly count*2 bytes (one
        // misc_and_entity_type + one xy per entity).
        for row in OVERWORLD_ENTITY_DEFS {
            for room in row {
                let count = room[0] as usize;
                assert_eq!(room.len(), 1 + count * 2);
            }
        }
    }
}
