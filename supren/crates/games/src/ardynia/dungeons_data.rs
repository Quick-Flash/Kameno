/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Dungeons map data — verbatim port of `src/dungeons.h`. Same shape as
//! `overworld_data`, just bigger: 8×8 = 64 room slots (all populated —
//! unlike the overworld, no room here is empty) spanning all 5 dungeons.
//! See `overworld_data`'s module doc for the format (RLE-compressed
//! `DUNGEONS_MAP`, `(misc_and_entity_type, xy)`-pair entity streams,
//! `DUNGEONS_TELEPORTERS` dest-room-coordinate table).
//!
//! ardynia:src/dungeons.h

use super::entity_types::*;

// ardynia:src/dungeons.h:9 dungeons_map
pub const DUNGEONS_MAP: [u8; 807] = [
    39, 3, 8, 8, 0, 0, 11, 0, 20, 0, 27, 0, 37, 0, 51, 0, 63, 0, 76, 0, 84, 0, 96, 0, 110, 0, 120,
    0, 130, 0, 142, 0, 155, 0, 164, 0, 175, 0, 186, 0, 196, 0, 207, 0, 217, 0, 228, 0, 238, 0, 250,
    0, 6, 1, 17, 1, 26, 1, 38, 1, 48, 1, 59, 1, 69, 1, 77, 1, 88, 1, 100, 1, 111, 1, 121, 1, 131,
    1, 143, 1, 153, 1, 165, 1, 176, 1, 186, 1, 195, 1, 205, 1, 218, 1, 229, 1, 237, 1, 249, 1, 3,
    2, 12, 2, 22, 2, 27, 2, 39, 2, 49, 2, 59, 2, 72, 2, 83, 2, 96, 2, 108, 2, 117, 2, 126, 2, 135,
    2, 144, 2, 152, 2, 0x1f, 0x1b, 0x92, 0xf1, 0x0c, 0x2f, 0x20, 0x44, 0x40, 0x44, 0x40, 0x1f,
    0x1b, 0x42, 0xf1, 0x04, 0xf3, 0x08, 0xf1, 0x34, 0xf5, 0x4f, 0x10, 0x4f, 0x20, 0xf3, 0x40, 0x4f,
    0x1b, 0x4f, 0x20, 0x4f, 0x20, 0x44, 0xf0, 0x30, 0x40, 0x44, 0x46, 0x64, 0x44, 0x04, 0x66, 0x40,
    0x4f, 0x00, 0x46, 0x40, 0x40, 0x04, 0x00, 0x4b, 0xb6, 0xbb, 0x40, 0x00, 0x60, 0x04, 0xf0, 0x6f,
    0x20, 0x60, 0x04, 0x4b, 0xbb, 0x4b, 0x44, 0x04, 0xf2, 0x04, 0x04, 0x04, 0x43, 0x40, 0x44, 0x40,
    0x4b, 0xf1, 0x4f, 0x20, 0x44, 0xf1, 0x0f, 0x44, 0x44, 0x10, 0x94, 0x44, 0xf1, 0x04, 0x44, 0xf0,
    0x0f, 0x04, 0x0a, 0x44, 0x1b, 0xb6, 0x44, 0x42, 0x00, 0x60, 0x00, 0x20, 0x06, 0x00, 0xf0, 0x46,
    0x44, 0x40, 0x1f, 0x1b, 0x9f, 0x20, 0xcf, 0x36, 0x83, 0x30, 0x33, 0xa0, 0x1f, 0x0b, 0x04, 0x2f,
    0x20, 0x2f, 0x20, 0x8f, 0x03, 0x04, 0x40, 0x40, 0x04, 0x00, 0x04, 0x00, 0x40, 0x00, 0xf0, 0x40,
    0x4f, 0x23, 0x00, 0x06, 0x00, 0x90, 0x00, 0x60, 0x0c, 0x00, 0x06, 0x56, 0x6f, 0x20, 0x40, 0x4b,
    0xbb, 0xf0, 0x4f, 0x20, 0x40, 0x00, 0xf6, 0x40, 0x1f, 0x1b, 0x9f, 0x20, 0xc2, 0xf1, 0x0c, 0x83,
    0x30, 0x33, 0xa0, 0x44, 0x40, 0x44, 0x42, 0xf2, 0x02, 0xf1, 0x0c, 0x8f, 0x13, 0xa0, 0x1f, 0x1b,
    0x9f, 0x20, 0xc2, 0xf1, 0x0c, 0x8f, 0x13, 0xa0, 0x1b, 0xb0, 0xbb, 0x92, 0xf1, 0x0c, 0xf3, 0x62,
    0x00, 0x06, 0x0c, 0xf1, 0x40, 0x44, 0xf1, 0x04, 0x4f, 0x10, 0x44, 0xf1, 0x34, 0x1b, 0xb0, 0xbb,
    0x92, 0xf1, 0x0c, 0x2f, 0x10, 0xc8, 0xf1, 0x3a, 0x2f, 0x10, 0x42, 0xf1, 0x04, 0x2f, 0x20, 0x4f,
    0x10, 0x40, 0xf0, 0x46, 0xbf, 0x04, 0x06, 0x04, 0xf0, 0x05, 0x0f, 0x14, 0x63, 0x40, 0x44, 0x40,
    0xf0, 0x4f, 0x10, 0x42, 0xf1, 0x0c, 0x44, 0x40, 0x44, 0x40, 0x1f, 0x1b, 0x92, 0xf2, 0x02, 0xf1,
    0x0c, 0x44, 0x40, 0x44, 0x40, 0x1f, 0x1b, 0x9f, 0x30, 0x2f, 0x10, 0xc8, 0xf1, 0x3a, 0x20, 0x00,
    0x60, 0xcf, 0x00, 0x60, 0xcf, 0x16, 0x0c, 0x8f, 0x03, 0x04, 0xf3, 0x62, 0xf1, 0x0c, 0x2f, 0x10,
    0xc8, 0x33, 0x03, 0x3a, 0x1f, 0x1b, 0x42, 0xf2, 0x02, 0xf1, 0x04, 0x83, 0x30, 0x33, 0x40, 0x1f,
    0x10, 0x4f, 0x20, 0xc2, 0xf1, 0x0c, 0x8f, 0x13, 0xa0, 0xf8, 0x40, 0x44, 0x4f, 0x00, 0x44, 0xf1,
    0x04, 0x44, 0x40, 0x44, 0x4f, 0x20, 0xc4, 0xf1, 0x0c, 0x4f, 0x13, 0xa0, 0x1b, 0xb0, 0xbb, 0x92,
    0xf1, 0x0c, 0x2f, 0x10, 0xc8, 0x33, 0x03, 0x3a, 0x1f, 0x1b, 0x92, 0xf1, 0x0c, 0x2f, 0x10, 0xc8,
    0x33, 0x03, 0x3a, 0x1f, 0x0b, 0x04, 0x2f, 0x10, 0x42, 0xf2, 0x08, 0xf1, 0x3a, 0x44, 0x40, 0xf2,
    0x40, 0x44, 0x4f, 0x20, 0xc8, 0xf1, 0x3a, 0x1b, 0xb0, 0xbb, 0x92, 0xf1, 0x0c, 0x2f, 0x10, 0xc4,
    0x04, 0x44, 0x04, 0x4f, 0x1b, 0x42, 0xf2, 0x02, 0xf1, 0x04, 0x4f, 0x13, 0x40, 0x4f, 0x10, 0x40,
    0x06, 0x66, 0x0c, 0x40, 0x66, 0x60, 0xc4, 0xf1, 0x0c, 0x44, 0xf1, 0x64, 0x4f, 0x00, 0x64, 0xf1,
    0x06, 0x40, 0xf1, 0x40, 0x1b, 0xb0, 0xbb, 0xb2, 0xf2, 0x02, 0xf2, 0x08, 0xf1, 0x3a, 0xf2, 0xb9,
    0xf2, 0x0c, 0xf2, 0x0c, 0x8f, 0x10, 0xc0, 0x1f, 0x1b, 0x92, 0xf1, 0x0c, 0x2f, 0x20, 0x8f, 0x13,
    0xa0, 0x1b, 0xb6, 0xbb, 0x42, 0x00, 0x5f, 0x20, 0x50, 0x0c, 0x83, 0x36, 0x33, 0x40, 0x40, 0x44,
    0x40, 0x4f, 0x30, 0x4f, 0x10, 0x44, 0x04, 0x04, 0x04, 0xf3, 0x4f, 0x20, 0xc8, 0xf1, 0x0c, 0xf3,
    0x40, 0x4f, 0x10, 0xc2, 0x04, 0x44, 0x0c, 0x20, 0x40, 0x40, 0xc8, 0xf1, 0x0c, 0x44, 0x4b, 0xf2,
    0x40, 0xf2, 0x40, 0xf2, 0x40, 0x44, 0x40, 0x1f, 0x1b, 0x92, 0xf2, 0x02, 0xf2, 0x08, 0xf1, 0x3a,
    0x1f, 0x10, 0xcf, 0x20, 0xcf, 0x30, 0x20, 0x00, 0x66, 0x60, 0xfa, 0x4f, 0x30, 0xf3, 0x40, 0x4b,
    0xb6, 0xbb, 0x42, 0x00, 0x60, 0x04, 0x00, 0x06, 0x00, 0xf4, 0x40, 0x40, 0x40, 0x40, 0x42, 0xf1,
    0x0c, 0x2f, 0x10, 0xcf, 0x34, 0x1f, 0x1b, 0x42, 0xf1, 0x04, 0x2f, 0x20, 0x44, 0xf0, 0x34, 0x4f,
    0x10, 0xc4, 0x40, 0x40, 0x4c, 0x40, 0x04, 0x00, 0xc4, 0x8f, 0x00, 0x40, 0x1f, 0x1b, 0x92, 0xf1,
    0x0c, 0x2f, 0x10, 0xc8, 0x33, 0x03, 0x3a, 0x1b, 0x6f, 0x0b, 0x20, 0x6f, 0x00, 0x20, 0x6f, 0x00,
    0x83, 0x60, 0x33, 0x30, 0xf0, 0x06, 0x66, 0xf0, 0x06, 0x0c, 0xf0, 0x05, 0x0c, 0xf0, 0x35, 0x3a,
    0x44, 0xf0, 0xb4, 0x4f, 0x20, 0x4f, 0x10, 0xf4, 0x40, 0xf4, 0x4f, 0x20, 0x4f, 0x10, 0xf0, 0x40,
    0x44, 0x40, 0x1f, 0x1b, 0x9f, 0x30, 0x4f, 0x20, 0x4f, 0x13, 0x40, 0x44, 0xf0, 0xb4, 0xf2, 0x04,
    0x04, 0xf1, 0x0f, 0x34, 0x4b, 0xf0, 0x04, 0x4f, 0x80, 0x44, 0xf1, 0x34, 0x4f, 0x1b, 0x4f, 0x20,
    0x44, 0xf0, 0x04, 0x44, 0xf0, 0x34, 0x40,
];

// ardynia:src/dungeons.h:1400 dungeons_teleporters
pub const DUNGEONS_TELEPORTERS: [u8; 16] = [4, 5, 6, 0, 0, 2, 0, 0, 3, 3, 2, 5, 6, 1, 4, 3];

// ── Per-room entity defs ─────────────────────────────────────────────
// ardynia:src/dungeons.h dungeons_room{X}_{Y}

pub const DUNGEONS_ROOM_0_0: [u8; 7] = [
    3,
    misc_and_entity_type(0, POT),
    xy(16, 40),
    misc_and_entity_type(0, POT),
    xy(24, 16),
    misc_and_entity_type(0, LOCK),
    xy(48, 48),
];

pub const DUNGEONS_ROOM_0_1: [u8; 13] = [
    6,
    misc_and_entity_type(0, TRIGGER_DOOR),
    xy(48, 0),
    misc_and_entity_type(0, TRIGGER_DOOR),
    xy(48, 60),
    misc_and_entity_type(SLAM_SHUT, SNAKE),
    xy(80, 36),
    misc_and_entity_type(SLAM_SHUT, SNAKE),
    xy(16, 20),
    misc_and_entity_type(SLAM_SHUT, SNAKE),
    xy(32, 36),
    misc_and_entity_type(SLAM_SHUT, SNAKE),
    xy(64, 44),
];

pub const DUNGEONS_ROOM_0_2: [u8; 3] = [1, misc_and_entity_type(0, BOSS_LOCK), xy(96, 20)];

pub const DUNGEONS_ROOM_0_3: [u8; 9] = [
    4,
    misc_and_entity_type(0, CHEST),
    xy(48, 20),
    misc_and_entity_type(0, CHEST),
    xy(80, 20),
    misc_and_entity_type(0, CHEST),
    xy(16, 20),
    misc_and_entity_type(OPEN_CHESTS_IN_RIGHT_ORDER, SUNKEN_BRIDGE),
    xy(8, 40),
];

pub const DUNGEONS_ROOM_0_4: [u8; 15] = [
    7,
    misc_and_entity_type(0, TRIGGER_DOOR),
    xy(48, 56),
    misc_and_entity_type(0, TRIGGER_DOOR),
    xy(48, 0),
    misc_and_entity_type(0, BAT),
    xy(88, 24),
    misc_and_entity_type(SLAM_SHUT, BAT),
    xy(24, 24),
    misc_and_entity_type(0, BAT),
    xy(88, 36),
    misc_and_entity_type(0, BAT),
    xy(16, 36),
    misc_and_entity_type(0, BAT),
    xy(96, 44),
];

pub const DUNGEONS_ROOM_0_5: [u8; 3] = [1, misc_and_entity_type(0, POT), xy(16, 36)];

pub const DUNGEONS_ROOM_0_6: [u8; 7] = [
    3,
    misc_and_entity_type(KEY, POT),
    xy(16, 28),
    misc_and_entity_type(0, SNAKE),
    xy(48, 52),
    misc_and_entity_type(0, SNAKE),
    xy(32, 8),
];

pub const DUNGEONS_ROOM_0_7: [u8; 11] = [
    5,
    misc_and_entity_type(0, TELEPORTER),
    xy(48, 60),
    misc_and_entity_type(KEY, CHEST),
    xy(16, 16),
    misc_and_entity_type(0, SWITCH),
    xy(16, 44),
    misc_and_entity_type(0, SUNKEN_BRIDGE),
    xy(32, 32),
    misc_and_entity_type(0, POT),
    xy(72, 48),
];

pub const DUNGEONS_ROOM_1_0: [u8; 15] = [
    7,
    misc_and_entity_type(0, LOCK),
    xy(0, 32),
    misc_and_entity_type(0, POT),
    xy(64, 16),
    misc_and_entity_type(0, BAT),
    xy(24, 12),
    misc_and_entity_type(0, BAT),
    xy(48, 52),
    misc_and_entity_type(0, BAT),
    xy(32, 28),
    misc_and_entity_type(0, BAT),
    xy(88, 8),
    misc_and_entity_type(0, BAT),
    xy(56, 12),
];

pub const DUNGEONS_ROOM_1_1: [u8; 7] = [
    3,
    misc_and_entity_type(HEART, CHEST),
    xy(16, 16),
    misc_and_entity_type(0, SUNKEN_BRIDGE),
    xy(48, 16),
    misc_and_entity_type(0, SWITCH),
    xy(32, 32),
];

pub const DUNGEONS_ROOM_1_2: [u8; 5] = [
    2,
    misc_and_entity_type(SLAM_SHUT, NEMESIS),
    xy(80, 20),
    misc_and_entity_type(VERTICAL, TRIGGER_DOOR),
    xy(0, 16),
];

pub const DUNGEONS_ROOM_1_3: [u8; 5] = [
    2,
    misc_and_entity_type(0, LOCK),
    xy(96, 16),
    misc_and_entity_type(0, SKELETON),
    xy(48, 36),
];

pub const DUNGEONS_ROOM_1_4: [u8; 11] = [
    5,
    misc_and_entity_type(2, TELEPORTER),
    xy(48, 60),
    misc_and_entity_type(LAST_ENEMY_HAS_HEART_CONTAINER, SKELETON),
    xy(16, 8),
    misc_and_entity_type(LAST_ENEMY_HAS_HEART_CONTAINER, SKELETON),
    xy(32, 8),
    misc_and_entity_type(LAST_ENEMY_HAS_HEART_CONTAINER, SKELETON),
    xy(64, 8),
    misc_and_entity_type(LAST_ENEMY_HAS_HEART_CONTAINER, SKELETON),
    xy(80, 8),
];

pub const DUNGEONS_ROOM_1_5: [u8; 11] = [
    5,
    misc_and_entity_type(0, POT),
    xy(96, 20),
    misc_and_entity_type(0, BAT),
    xy(48, 8),
    misc_and_entity_type(0, BAT),
    xy(80, 20),
    misc_and_entity_type(LAST_ENEMY_HAS_KEY, BAT),
    xy(96, 36),
    misc_and_entity_type(0, BAT),
    xy(0, 60),
];

pub const DUNGEONS_ROOM_1_6: [u8; 7] = [
    3,
    misc_and_entity_type(0, LOCK),
    xy(96, 32),
    misc_and_entity_type(0, BLOB),
    xy(48, 32),
    misc_and_entity_type(0, BLOB),
    xy(64, 32),
];

pub const DUNGEONS_ROOM_1_7: [u8; 7] = [
    3,
    misc_and_entity_type(0, BLOB),
    xy(96, 36),
    misc_and_entity_type(0, BLOB),
    xy(96, 44),
    misc_and_entity_type(KEY, CHEST),
    xy(80, 24),
];

pub const DUNGEONS_ROOM_2_0: [u8; 9] = [
    4,
    misc_and_entity_type(0, SECRET_WALL),
    xy(0, 32),
    misc_and_entity_type(0, BLOB),
    xy(32, 20),
    misc_and_entity_type(0, BLOB),
    xy(48, 20),
    misc_and_entity_type(0, BLOB),
    xy(64, 20),
];

pub const DUNGEONS_ROOM_2_1: [u8; 9] = [
    4,
    misc_and_entity_type(0, TRIGGER_DOOR),
    xy(48, 60),
    misc_and_entity_type(SLAM_SHUT, GIANT_BAT),
    xy(48, 16),
    misc_and_entity_type(0, SUNKEN_BRIDGE),
    xy(80, 32),
    misc_and_entity_type(0, SUNKEN_BRIDGE),
    xy(16, 32),
];

pub const DUNGEONS_ROOM_2_2: [u8; 9] = [
    4,
    misc_and_entity_type(0, BOSS_LOCK),
    xy(48, 0),
    misc_and_entity_type(0, SUNKEN_BRIDGE),
    xy(32, 36),
    misc_and_entity_type(0, SUNKEN_BRIDGE),
    xy(16, 32),
    misc_and_entity_type(0, SWITCH),
    xy(32, 8),
];

pub const DUNGEONS_ROOM_2_3: [u8; 5] = [
    2,
    misc_and_entity_type(0, SWITCH),
    xy(96, 20),
    misc_and_entity_type(0, SUNKEN_BRIDGE),
    xy(16, 36),
];

pub const DUNGEONS_ROOM_2_4: [u8; 7] = [
    3,
    misc_and_entity_type(0, LOCK),
    xy(96, 32),
    misc_and_entity_type(0, SNAKE),
    xy(16, 12),
    misc_and_entity_type(0, SNAKE),
    xy(40, 52),
];

pub const DUNGEONS_ROOM_2_5: [u8; 15] = [
    7,
    misc_and_entity_type(LAST_ENEMY_HAS_BOSS_KEY, SKELETON),
    xy(16, 8),
    misc_and_entity_type(LAST_ENEMY_HAS_BOSS_KEY, SKELETON),
    xy(16, 52),
    misc_and_entity_type(LAST_ENEMY_HAS_BOSS_KEY, SNAKE),
    xy(48, 12),
    misc_and_entity_type(LAST_ENEMY_HAS_BOSS_KEY, BLOB),
    xy(56, 52),
    misc_and_entity_type(LAST_ENEMY_HAS_BOSS_KEY, SNAKE),
    xy(48, 24),
    misc_and_entity_type(LAST_ENEMY_HAS_BOSS_KEY, SNAKE),
    xy(32, 40),
    misc_and_entity_type(LAST_ENEMY_HAS_BOSS_KEY, SKELETON),
    xy(32, 52),
];

pub const DUNGEONS_ROOM_2_6: [u8; 5] = [
    2,
    misc_and_entity_type(0, LOCK),
    xy(96, 32),
    misc_and_entity_type(0, BLOB),
    xy(56, 36),
];

pub const DUNGEONS_ROOM_2_7: [u8; 7] = [
    3,
    misc_and_entity_type(LAST_ENEMY_HAS_BOSS_KEY, SNAKE),
    xy(48, 32),
    misc_and_entity_type(0, SNAKE),
    xy(48, 44),
    misc_and_entity_type(0, SNAKE),
    xy(32, 36),
];

pub const DUNGEONS_ROOM_3_0: [u8; 13] = [
    6,
    misc_and_entity_type(LAST_TORCH_OPENS_DOORS, SPIKE),
    xy(32, 8),
    misc_and_entity_type(LAST_TORCH_OPENS_DOORS, SPIKE),
    xy(32, 48),
    misc_and_entity_type(LAST_TORCH_OPENS_DOORS, SPIKE),
    xy(40, 8),
    misc_and_entity_type(LAST_TORCH_OPENS_DOORS, SPIKE),
    xy(40, 48),
    misc_and_entity_type(LAST_TORCH_OPENS_DOORS, SPIKE),
    xy(56, 8),
    misc_and_entity_type(LAST_TORCH_OPENS_DOORS, SPIKE),
    xy(56, 48),
];

pub const DUNGEONS_ROOM_3_1: [u8; 3] = [1, misc_and_entity_type(SLAM_SHUT, GIANT_BAT), xy(16, 20)];

pub const DUNGEONS_ROOM_3_2: [u8; 9] = [
    4,
    misc_and_entity_type(LAST_ENEMY_HAS_KEY, BAT),
    xy(16, 36),
    misc_and_entity_type(LAST_ENEMY_HAS_KEY, SKELETON),
    xy(48, 20),
    misc_and_entity_type(LAST_ENEMY_HAS_KEY, SKELETON),
    xy(32, 52),
    misc_and_entity_type(LAST_ENEMY_HAS_KEY, BLOB),
    xy(40, 28),
];

pub const DUNGEONS_ROOM_3_3: [u8; 7] = [
    3,
    misc_and_entity_type(LAST_ENEMY_HAS_BOSS_KEY, SKELETON),
    xy(16, 20),
    misc_and_entity_type(0, SNAKE),
    xy(16, 32),
    misc_and_entity_type(0, BLOB),
    xy(88, 20),
];

pub const DUNGEONS_ROOM_3_4: [u8; 3] = [1, misc_and_entity_type(0, LOCK), xy(48, 0)];

pub const DUNGEONS_ROOM_3_5: [u8; 7] = [
    3,
    misc_and_entity_type(VERTICAL, TRIGGER_DOOR),
    xy(0, 32),
    misc_and_entity_type(VERTICAL, TRIGGER_DOOR),
    xy(104, 16),
    misc_and_entity_type(SLAM_SHUT, BLOB_MOTHER),
    xy(16, 36),
];

pub const DUNGEONS_ROOM_3_6: [u8; 7] = [
    3,
    misc_and_entity_type(BOOMERANG, CHEST),
    xy(32, 24),
    misc_and_entity_type(VERTICAL, TRIGGER_DOOR),
    xy(0, 32),
    misc_and_entity_type(0, SWITCH),
    xy(80, 16),
];

pub const DUNGEONS_ROOM_3_7: [u8; 9] = [
    4,
    misc_and_entity_type(1, TELEPORTER),
    xy(48, 60),
    misc_and_entity_type(0, SECRET_WALL),
    xy(0, 16),
    misc_and_entity_type(0, POT),
    xy(88, 36),
    misc_and_entity_type(0, POT),
    xy(24, 36),
];

pub const DUNGEONS_ROOM_4_0: [u8; 7] = [
    3,
    misc_and_entity_type(VERTICAL, TRIGGER_DOOR),
    xy(32, 32),
    misc_and_entity_type(LAST_TORCH_OPENS_DOORS, TORCH),
    xy(16, 24),
    misc_and_entity_type(0, TORCH),
    xy(48, 52),
];

pub const DUNGEONS_ROOM_4_1: [u8; 3] = [1, misc_and_entity_type(KEY, CHEST), xy(48, 12)];

pub const DUNGEONS_ROOM_4_2: [u8; 5] = [
    2,
    misc_and_entity_type(3, TELEPORTER),
    xy(48, 0),
    misc_and_entity_type(RING, CHEST),
    xy(80, 28),
];

pub const DUNGEONS_ROOM_4_3: [u8; 11] = [
    5,
    misc_and_entity_type(0, LOCK),
    xy(48, 52),
    misc_and_entity_type(0, POT),
    xy(16, 20),
    misc_and_entity_type(0, POT),
    xy(16, 36),
    misc_and_entity_type(0, BAT),
    xy(16, 52),
    misc_and_entity_type(0, BAT),
    xy(32, 24),
];

pub const DUNGEONS_ROOM_4_4: [u8; 9] = [
    4,
    misc_and_entity_type(0, SNAKE),
    xy(16, 28),
    misc_and_entity_type(0, SNAKE),
    xy(80, 28),
    misc_and_entity_type(0, SNAKE),
    xy(96, 36),
    misc_and_entity_type(0, SNAKE),
    xy(32, 32),
];

pub const DUNGEONS_ROOM_4_5: [u8; 11] = [
    5,
    misc_and_entity_type(0, LOCK),
    xy(0, 16),
    misc_and_entity_type(0, LOCK),
    xy(48, 48),
    misc_and_entity_type(0, LOCK),
    xy(96, 16),
    misc_and_entity_type(0, LOCK),
    xy(16, 48),
    misc_and_entity_type(0, LOCK),
    xy(80, 48),
];

pub const DUNGEONS_ROOM_4_6: [u8; 11] = [
    5,
    misc_and_entity_type(0, CHEST),
    xy(80, 28),
    misc_and_entity_type(0, CHEST),
    xy(64, 28),
    misc_and_entity_type(0, CHEST),
    xy(16, 28),
    misc_and_entity_type(OPEN_CHESTS_IN_RIGHT_ORDER, SUNKEN_BRIDGE),
    xy(96, 44),
    misc_and_entity_type(0, CHEST),
    xy(32, 28),
];

pub const DUNGEONS_ROOM_4_7: [u8; 9] = [
    4,
    misc_and_entity_type(0, SWITCH),
    xy(64, 44),
    misc_and_entity_type(THREE_SWITCHES_ONE_BOOMERANG, SWITCH),
    xy(64, 16),
    misc_and_entity_type(0, SWITCH),
    xy(32, 16),
    misc_and_entity_type(0, SWITCH),
    xy(48, 44),
];

pub const DUNGEONS_ROOM_5_0: [u8; 7] = [
    3,
    misc_and_entity_type(0, TORCH),
    xy(24, 20),
    misc_and_entity_type(0, SNAKE),
    xy(32, 12),
    misc_and_entity_type(0, SNAKE),
    xy(8, 28),
];

pub const DUNGEONS_ROOM_5_1: [u8; 5] = [
    2,
    misc_and_entity_type(0, SNAKE),
    xy(40, 24),
    misc_and_entity_type(0, SNAKE),
    xy(32, 36),
];

pub const DUNGEONS_ROOM_5_2: [u8; 9] = [
    4,
    misc_and_entity_type(0, LOCK),
    xy(96, 32),
    misc_and_entity_type(0, SKELETON),
    xy(48, 36),
    misc_and_entity_type(0, SKELETON),
    xy(40, 36),
    misc_and_entity_type(0, SKELETON),
    xy(16, 40),
];

pub const DUNGEONS_ROOM_5_3: [u8; 11] = [
    5,
    misc_and_entity_type(VERTICAL, TRIGGER_DOOR),
    xy(0, 16),
    misc_and_entity_type(0, TORCH),
    xy(24, 48),
    misc_and_entity_type(LAST_TORCH_OPENS_DOORS, TORCH),
    xy(80, 48),
    misc_and_entity_type(KEY, POT),
    xy(80, 20),
    misc_and_entity_type(0, SKELETON),
    xy(96, 48),
];

pub const DUNGEONS_ROOM_5_4: [u8; 11] = [
    5,
    misc_and_entity_type(BOMB, CHEST),
    xy(16, 28),
    misc_and_entity_type(0, SPIKE),
    xy(40, 8),
    misc_and_entity_type(0, SPIKE),
    xy(40, 48),
    misc_and_entity_type(0, SPIKE),
    xy(56, 8),
    misc_and_entity_type(0, SPIKE),
    xy(56, 48),
];

pub const DUNGEONS_ROOM_5_5: [u8; 13] = [
    6,
    misc_and_entity_type(0, SWITCH),
    xy(88, 16),
    misc_and_entity_type(0, SWITCH),
    xy(88, 36),
    misc_and_entity_type(0, SWITCH),
    xy(56, 36),
    misc_and_entity_type(THREE_SWITCHES_ONE_BOOMERANG, HEART),
    xy(96, 44),
    misc_and_entity_type(0, SNAKE),
    xy(80, 44),
    misc_and_entity_type(0, SNAKE),
    xy(40, 44),
];

pub const DUNGEONS_ROOM_5_6: [u8; 11] = [
    5,
    misc_and_entity_type(KEY, POT),
    xy(16, 20),
    misc_and_entity_type(0, POT),
    xy(32, 20),
    misc_and_entity_type(0, POT),
    xy(64, 20),
    misc_and_entity_type(0, SKELETON),
    xy(16, 36),
    misc_and_entity_type(0, SKELETON),
    xy(48, 48),
];

pub const DUNGEONS_ROOM_5_7: [u8; 7] = [
    3,
    misc_and_entity_type(0, POT),
    xy(40, 8),
    misc_and_entity_type(0, BLOB),
    xy(48, 36),
    misc_and_entity_type(0, LOCK),
    xy(96, 32),
];

pub const DUNGEONS_ROOM_6_0: [u8; 11] = [
    5,
    misc_and_entity_type(7, TELEPORTER),
    xy(48, 60),
    misc_and_entity_type(0, TORCH),
    xy(80, 36),
    misc_and_entity_type(VERTICAL, TRIGGER_DOOR),
    xy(0, 32),
    misc_and_entity_type(VERTICAL, TRIGGER_DOOR),
    xy(104, 16),
    misc_and_entity_type(0, SWITCH),
    xy(24, 44),
];

pub const DUNGEONS_ROOM_6_1: [u8; 3] = [1, misc_and_entity_type(HEART, CHEST), xy(32, 20)];

pub const DUNGEONS_ROOM_6_2: [u8; 5] = [
    2,
    misc_and_entity_type(0, SECRET_WALL),
    xy(64, 32),
    misc_and_entity_type(KEY, CHEST),
    xy(80, 20),
];

pub const DUNGEONS_ROOM_6_3: [u8; 3] = [1, misc_and_entity_type(0, SECRET_WALL), xy(96, 16)];

pub const DUNGEONS_ROOM_6_4: [u8; 9] = [
    4,
    misc_and_entity_type(0, LOCK),
    xy(0, 16),
    misc_and_entity_type(0, BAT),
    xy(56, 32),
    misc_and_entity_type(0, BAT),
    xy(64, 40),
    misc_and_entity_type(0, BAT),
    xy(48, 44),
];

pub const DUNGEONS_ROOM_6_5: [u8; 7] = [
    3,
    misc_and_entity_type(LAST_ENEMY_HAS_KEY, SNAKE),
    xy(16, 32),
    misc_and_entity_type(0, SNAKE),
    xy(80, 20),
    misc_and_entity_type(0, SNAKE),
    xy(96, 32),
];

pub const DUNGEONS_ROOM_6_6: [u8; 9] = [
    4,
    misc_and_entity_type(0, SECRET_WALL),
    xy(0, 32),
    misc_and_entity_type(0, BAT),
    xy(56, 24),
    misc_and_entity_type(0, BAT),
    xy(24, 24),
    misc_and_entity_type(0, BAT),
    xy(88, 24),
];

pub const DUNGEONS_ROOM_6_7: [u8; 3] = [1, misc_and_entity_type(0, LOCK), xy(96, 16)];

pub const DUNGEONS_ROOM_7_0: [u8; 5] = [
    2,
    misc_and_entity_type(0, TORCH),
    xy(24, 12),
    misc_and_entity_type(KEY, CHEST),
    xy(64, 32),
];

pub const DUNGEONS_ROOM_7_1: [u8; 7] = [
    3,
    misc_and_entity_type(SLAM_SHUT, BLOB_MOTHER),
    xy(48, 20),
    misc_and_entity_type(VERTICAL, TRIGGER_DOOR),
    xy(0, 16),
    misc_and_entity_type(0, TRIGGER_DOOR),
    xy(48, 60),
];

pub const DUNGEONS_ROOM_7_2: [u8; 7] = [
    3,
    misc_and_entity_type(0, BOSS_LOCK),
    xy(48, 4),
    misc_and_entity_type(BOMB, POT),
    xy(24, 28),
    misc_and_entity_type(BOMB, POT),
    xy(80, 28),
];

pub const DUNGEONS_ROOM_7_3: [u8; 7] = [
    3,
    misc_and_entity_type(0, LOCK),
    xy(48, 0),
    misc_and_entity_type(0, SNAKE),
    xy(80, 44),
    misc_and_entity_type(0, SNAKE),
    xy(16, 48),
];

pub const DUNGEONS_ROOM_7_4: [u8; 5] = [
    2,
    misc_and_entity_type(4, TELEPORTER),
    xy(16, 60),
    misc_and_entity_type(HEART, CHEST),
    xy(80, 24),
];

pub const DUNGEONS_ROOM_7_5: [u8; 5] = [
    2,
    misc_and_entity_type(0, BLOB),
    xy(48, 20),
    misc_and_entity_type(5, TELEPORTER),
    xy(48, 60),
];

pub const DUNGEONS_ROOM_7_6: [u8; 7] = [
    3,
    misc_and_entity_type(0, BOMB),
    xy(32, 16),
    misc_and_entity_type(0, HEART),
    xy(72, 16),
    misc_and_entity_type(6, TELEPORTER),
    xy(48, 60),
];

pub const DUNGEONS_ROOM_7_7: [u8; 7] = [
    3,
    misc_and_entity_type(0, KEY),
    xy(80, 20),
    misc_and_entity_type(0, SPIKE),
    xy(48, 48),
    misc_and_entity_type(0, SPIKE),
    xy(48, 8),
];
// ── Entity-defs lookup table ─────────────────────────────────────────
// ardynia:src/dungeons.h:1416-1521 dungeons_row0..7, dungeons_entities
pub const DUNGEONS_ENTITY_DEFS: [[&[u8]; 8]; 8] = [
    [
        &DUNGEONS_ROOM_0_0,
        &DUNGEONS_ROOM_1_0,
        &DUNGEONS_ROOM_2_0,
        &DUNGEONS_ROOM_3_0,
        &DUNGEONS_ROOM_4_0,
        &DUNGEONS_ROOM_5_0,
        &DUNGEONS_ROOM_6_0,
        &DUNGEONS_ROOM_7_0,
    ],
    [
        &DUNGEONS_ROOM_0_1,
        &DUNGEONS_ROOM_1_1,
        &DUNGEONS_ROOM_2_1,
        &DUNGEONS_ROOM_3_1,
        &DUNGEONS_ROOM_4_1,
        &DUNGEONS_ROOM_5_1,
        &DUNGEONS_ROOM_6_1,
        &DUNGEONS_ROOM_7_1,
    ],
    [
        &DUNGEONS_ROOM_0_2,
        &DUNGEONS_ROOM_1_2,
        &DUNGEONS_ROOM_2_2,
        &DUNGEONS_ROOM_3_2,
        &DUNGEONS_ROOM_4_2,
        &DUNGEONS_ROOM_5_2,
        &DUNGEONS_ROOM_6_2,
        &DUNGEONS_ROOM_7_2,
    ],
    [
        &DUNGEONS_ROOM_0_3,
        &DUNGEONS_ROOM_1_3,
        &DUNGEONS_ROOM_2_3,
        &DUNGEONS_ROOM_3_3,
        &DUNGEONS_ROOM_4_3,
        &DUNGEONS_ROOM_5_3,
        &DUNGEONS_ROOM_6_3,
        &DUNGEONS_ROOM_7_3,
    ],
    [
        &DUNGEONS_ROOM_0_4,
        &DUNGEONS_ROOM_1_4,
        &DUNGEONS_ROOM_2_4,
        &DUNGEONS_ROOM_3_4,
        &DUNGEONS_ROOM_4_4,
        &DUNGEONS_ROOM_5_4,
        &DUNGEONS_ROOM_6_4,
        &DUNGEONS_ROOM_7_4,
    ],
    [
        &DUNGEONS_ROOM_0_5,
        &DUNGEONS_ROOM_1_5,
        &DUNGEONS_ROOM_2_5,
        &DUNGEONS_ROOM_3_5,
        &DUNGEONS_ROOM_4_5,
        &DUNGEONS_ROOM_5_5,
        &DUNGEONS_ROOM_6_5,
        &DUNGEONS_ROOM_7_5,
    ],
    [
        &DUNGEONS_ROOM_0_6,
        &DUNGEONS_ROOM_1_6,
        &DUNGEONS_ROOM_2_6,
        &DUNGEONS_ROOM_3_6,
        &DUNGEONS_ROOM_4_6,
        &DUNGEONS_ROOM_5_6,
        &DUNGEONS_ROOM_6_6,
        &DUNGEONS_ROOM_7_6,
    ],
    [
        &DUNGEONS_ROOM_0_7,
        &DUNGEONS_ROOM_1_7,
        &DUNGEONS_ROOM_2_7,
        &DUNGEONS_ROOM_3_7,
        &DUNGEONS_ROOM_4_7,
        &DUNGEONS_ROOM_5_7,
        &DUNGEONS_ROOM_6_7,
        &DUNGEONS_ROOM_7_7,
    ],
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_header_matches_declared_dims() {
        assert_eq!(DUNGEONS_MAP[2], 8); // width in rooms
        assert_eq!(DUNGEONS_MAP[3], 8); // height in rooms
    }

    #[test]
    fn teleporters_are_room_coordinate_pairs() {
        assert_eq!(DUNGEONS_TELEPORTERS.len() % 2, 0);
        assert_eq!(DUNGEONS_TELEPORTERS.len() / 2, 8);
    }

    #[test]
    fn entity_defs_room_count_matches_first_byte() {
        for row in DUNGEONS_ENTITY_DEFS {
            for room in row {
                let count = room[0] as usize;
                assert_eq!(room.len(), 1 + count * 2);
            }
        }
    }

    #[test]
    fn all_64_rooms_populated() {
        // Unlike the overworld, no dungeon room is empty.
        for row in DUNGEONS_ENTITY_DEFS {
            for room in row {
                assert!(!room.is_empty());
            }
        }
    }
}
