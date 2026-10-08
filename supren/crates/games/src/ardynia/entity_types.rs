/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Entity type IDs, room-clear-condition flags, and the two byte-packing
//! helpers the map data is built from — verbatim port of
//! `src/entityTypes.h` and `src/entityExpressions.h`.
//!
//! Plain byte constants, not yet the richer `EntityKind` enum + dispatch
//! (that lands in the port's core-structs phase) — the map data (this
//! phase) needs to reference entity types symbolically, the same way the
//! original C++ map data does.
//!
//! ardynia:src/entityTypes.h ardynia:src/entityExpressions.h

use supren_no_panic::no_panic;
pub type EntityType = u8;

// Max of 32 entity type ids, and max of 8 misc-flag values per room.
pub const ENTITY_MASK: EntityType = 0b0001_1111;
pub const ENTITY_MISC_MASK: EntityType = 0b0000_0111;

// Items the player can use, anything with ID less than 8 can be stored
// in a chest.
pub const SWORD: EntityType = 0;
pub const BOOMERANG: EntityType = 1;
pub const BOMB: EntityType = 2;
pub const CHEST: EntityType = 3;
pub const HEART: EntityType = 4;
pub const KEY: EntityType = 5;

// Enemies.
pub const BLOB: EntityType = 6;
pub const BAT: EntityType = 7;
pub const SKELETON: EntityType = 8;
pub const SPIKE: EntityType = 9;
pub const SNAKE: EntityType = 10;

// Bosses.
pub const GIANT_BAT: EntityType = 11;
pub const BLOB_MOTHER: EntityType = 12;
pub const NEMESIS: EntityType = 13;

// Navigating maps and interacting with the world.
pub const TELEPORTER: EntityType = 14; // aka a door
pub const LOCK: EntityType = 15;
pub const BOSS_LOCK: EntityType = 16;

// Projectiles.
pub const PROJECTILE: EntityType = 17;
pub const EXPLOSION: EntityType = 18;

// Misc.
pub const SECRET_WALL: EntityType = 19;
pub const TRIGGER_DOOR: EntityType = 20;
pub const SWITCH: EntityType = 21;
pub const POT: EntityType = 22;
pub const SUNKEN_BRIDGE: EntityType = 23;
pub const TORCH: EntityType = 24;

pub const NUM_ENTITIES: u8 = TORCH + 1;

// These are entities in a sense, but they don't fully participate in
// the entity system.
pub const ITEM_DROP: EntityType = 253;
pub const PLAYER: EntityType = 254;
pub const UNSET: EntityType = 255;

// These need to match their index in `sprites::SECONDARY_ITEM_SPRITES`.
pub const RING: EntityType = 3;
pub const BOSS_KEY: EntityType = 6;
pub const SAD_FACE: EntityType = 7;
pub const HAPPY_FACE: EntityType = 8;

// Room-wide "clear condition" mechanic — stored in one entity's 3-bit
// misc field (see `misc_and_entity_type`) per room. Plain constants
// (mirroring the C++ `RoomType` enum's implicit uint8_t values) rather
// than a Rust enum, so map-data call sites read identically to the
// original source (`misc_and_entity_type(THREE_SWITCHES_ONE_BOOMERANG,
// BLOB)`); the port's game-state-machine phase interprets these values.
pub const NORMAL: u8 = 0;
pub const SLAM_SHUT: u8 = 1;
pub const LAST_ENEMY_HAS_KEY: u8 = 2;
pub const LAST_ENEMY_HAS_HEART_CONTAINER: u8 = 3;
pub const LAST_ENEMY_HAS_BOSS_KEY: u8 = 4;
pub const THREE_SWITCHES_ONE_BOOMERANG: u8 = 5;
pub const OPEN_CHESTS_IN_RIGHT_ORDER: u8 = 6;
pub const LAST_TORCH_OPENS_DOORS: u8 = 7;

// Other misc values.
pub const VERTICAL: u8 = 1;

/// Packs a room-local position into one byte: x quantized to an 8px
/// grid (high nibble), y quantized to a 4px grid (low nibble). Rooms are
/// at most 128×64, so this covers the full room.
///
/// ardynia:src/entityExpressions.h:4 xy
#[no_panic]
pub const fn xy(x: u8, y: u8) -> u8 {
    ((x / 8) << 4) | (y / 4)
}

/// Packs a 3-bit "misc" flag (top bits) and an entity type (bottom 5
/// bits) into one byte — the first byte of every entity-def pair.
///
/// ardynia:src/entityExpressions.h:8 miscAndEntityType
#[no_panic]
pub const fn misc_and_entity_type(misc: u8, entity_type: EntityType) -> u8 {
    (misc << 5) | entity_type
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xy_packs_quantized_position() {
        assert_eq!(xy(16, 16), (2 << 4) | 4);
        assert_eq!(xy(0, 0), 0);
    }

    #[test]
    fn misc_and_entity_type_packs_top_and_bottom_bits() {
        assert_eq!(misc_and_entity_type(0, SECRET_WALL), SECRET_WALL);
        assert_eq!(
            misc_and_entity_type(THREE_SWITCHES_ONE_BOOMERANG, BLOB),
            (THREE_SWITCHES_ONE_BOOMERANG << 5) | BLOB
        );
    }
}
