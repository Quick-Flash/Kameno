/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Room tile storage, RLE decompression, and entity-def decoding —
//! verbatim port of `src/tileRoom.h`/`src/tileRoom.cpp`.
//!
//! The original's `TileRoom` is a singleton (all `static` class members
//! — there's only ever one tile room in the whole game). This port
//! makes that a plain struct instead (owned by the game state, port
//! phase 6) since Rust doesn't reach for mutable statics the way
//! embedded C++ does; behavior is identical.
//!
//! `TileRoom::loadCurrentRoom`/`loadNextRoom` (declared in
//! `tileRoom.h`) are dead code in the original — never defined or
//! called anywhere (`Game::goToNextRoom` calls `loadRoom` directly) —
//! not ported, same as `src/rooms.h`/`src/tinyfontSprite.h`.
//!
//! `renderTile`'s actual pixel-drawing is deferred to the port's
//! rendering phase (needs `Renderer`), but its *decision* logic (which
//! tile/mirror/draw-mode to use, including the blank-tile flower
//! decoration) is pure and ported here as `resolve_tile_render`.
//!
//! Entity-def decoding here is only the raw byte-stream → `(type, misc,
//! x, y)` unpacking — the per-type special handling (teleporter dest
//! lookup, already-triggered removal, room-type resolution) needs
//! `Game`/`ArdyniaSaveData` and lands in the port's state-machine phase.
//!
//! ardynia:src/tileRoom.h ardynia:src/tileRoom.cpp

use super::entity::{HEIGHT, MirrorMode, WIDTH};
use super::entity_types::{self, EntityType};
use supren_no_panic::no_panic;

pub const TILE_SIZE: u8 = 16;
pub const TILES_PER_ROW: u8 = (WIDTH as u8 - 16) / TILE_SIZE;
pub const TILES_PER_COLUMN: u8 = HEIGHT as u8 / TILE_SIZE;
pub const TILES_PER_ROOM: usize = (TILES_PER_ROW as usize) * (TILES_PER_COLUMN as usize);

/// ardynia:src/tileRoom.h:8 TileDef
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum TileDef {
    Blank = 0,
    UpperLeftCorner = 1,
    LeftWall = 2,
    LowerWall = 3,
    Stone = 4,
    Ladder = 5,
    Water = 6,
    Door = 7,
    // Mirrored renditions of the above — see `MIRRORED_TILES`.
    LowerLeftCorner = 8,
    UpperRightCorner = 9,
    LowerRightCorner = 10,
    UpperWall = 11,
    RightWall = 12,
    // 13, 14 unused/reserved.
    Compression = 15,
}

impl TileDef {
    /// A raw nibble (0-15) is always a valid `TileDef` — every value in
    /// range is a declared variant (13/14 are reserved but still
    /// round-trip through `from_nibble`/`as u8`, matching the original,
    /// which never validates this either).
    #[no_panic]
    pub fn from_nibble(n: u8) -> TileDef {
        // SAFETY: `TileDef` is `#[repr(u8)]` and every value 0-15 that
        // isn't an explicit variant (13, 14) is never constructed by
        // `loadRoom`'s decompression in practice — but to stay total
        // (matching the original's unchecked `static_cast`) rather than
        // partial, reserved nibbles map to `Blank` rather than
        // panicking or being UB.
        match n {
            0 => TileDef::Blank,
            1 => TileDef::UpperLeftCorner,
            2 => TileDef::LeftWall,
            3 => TileDef::LowerWall,
            4 => TileDef::Stone,
            5 => TileDef::Ladder,
            6 => TileDef::Water,
            7 => TileDef::Door,
            8 => TileDef::LowerLeftCorner,
            9 => TileDef::UpperRightCorner,
            10 => TileDef::LowerRightCorner,
            11 => TileDef::UpperWall,
            12 => TileDef::RightWall,
            15 => TileDef::Compression,
            _ => TileDef::Blank,
        }
    }
}

/// `(base_tile, mirror)` pairs for tile ids 8-12 (`LowerLeftCorner` ..
/// `RightWall`), indexed by `(tile_id - 8)` — mirrored renditions of
/// tiles 0-4's corner/wall shapes, so the tile bitmap set only needs 7
/// unique 16×16 tiles. ardynia:src/tileRoom.cpp:24 mirroredTiles
const MIRRORED_TILES: [(TileDef, MirrorMode); 5] = [
    (TileDef::UpperLeftCorner, super::entity::MIRROR_VERTICAL),
    (TileDef::UpperLeftCorner, super::entity::MIRROR_HORIZONTAL),
    (
        TileDef::UpperLeftCorner,
        super::entity::MIRROR_HORIZONTAL | super::entity::MIRROR_VERTICAL,
    ),
    (TileDef::LowerWall, super::entity::MIRROR_VERTICAL),
    (TileDef::LeftWall, super::entity::MIRROR_HORIZONTAL),
];

/// What `renderTile` decided to draw — the actual pixel-writing
/// (`renderer.drawOverwrite`) is the rendering phase's job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileRenderOp {
    /// Blank-tile "flavor" decoration (flowers etc., overworld only) —
    /// `map_tiles` frame 8, mirrored by `seed`.
    Decoration { mirror_seed: u8 },
    /// A real tile, resolved from `tile_id` through the mirrored-tile
    /// lookup if needed.
    Tile {
        tile: TileDef,
        mirror: MirrorMode,
        /// Whether to invert the draw (dungeons darken most tiles for
        /// atmosphere, except ladder/water/door which stay normal).
        invert: bool,
    },
}

/// ardynia:src/tileRoom.cpp:37 TileRoom::renderTile (decision logic only)
#[no_panic]
pub fn resolve_tile_render(tile_id: TileDef, seed: u8, is_in_dungeon: bool) -> TileRenderOp {
    // Algorithmically draws "flavor" in blank spots — flowers in the
    // overworld — without spending a dedicated tile. Skipped in
    // dungeons; flavor there doesn't look good.
    if tile_id == TileDef::Blank && !is_in_dungeon && seed % 7 == 1 {
        return TileRenderOp::Decoration { mirror_seed: seed };
    }

    let raw = tile_id as u8;
    let (tile, mirror) = if raw < 8 {
        (tile_id, 0)
    } else {
        MIRRORED_TILES
            .get((raw - TileDef::LowerLeftCorner as u8) as usize)
            .copied()
            .unwrap_or((tile_id, 0))
    };
    let dont_invert = !is_in_dungeon || (5..=7).contains(&raw);

    TileRenderOp::Tile {
        tile,
        mirror,
        invert: !dont_invert,
    }
}

// ── Entity-def decoding ──────────────────────────────────────────────

/// One entity placement decoded from a room's raw byte stream — see
/// `entity_types::misc_and_entity_type`/`xy` for the packing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodedEntityDef {
    /// Raw entity type byte (0-24 — map data never places `UNSET`/
    /// `PLAYER`/`ITEM_DROP`), not yet resolved to `EntityKind`; the
    /// state-machine phase does per-type special handling before that
    /// matters.
    pub entity_type: EntityType,
    pub misc: u8,
    pub x: u8,
    pub y: u8,
}

/// Decodes a room's raw entity-def stream (`[count, (type_byte, xy_byte)
/// * count]`, see `overworld_data`/`dungeons_data`) into placements.
/// `EMPTY_ROOM`'s `[0]` naturally yields zero items.
///
/// ardynia:src/game.cpp `Game::loadEntitiesInRoom`'s decode step only —
/// the per-type special handling (teleporter dest lookup,
/// already-triggered removal, room-type resolution) isn't ported here,
/// see the module doc.
#[no_panic]
pub fn decode_room_entities(room: &[u8]) -> impl Iterator<Item = DecodedEntityDef> + '_ {
    let count = room.first().copied().unwrap_or(0) as usize;
    (0..count).map(move |i| {
        let raw = room.get(1 + i * 2).copied().unwrap_or(0);
        let xy_byte = room.get(1 + i * 2 + 1).copied().unwrap_or(0);
        DecodedEntityDef {
            entity_type: raw & entity_types::ENTITY_MASK,
            misc: (raw >> 5) & entity_types::ENTITY_MISC_MASK,
            x: ((xy_byte & 0xF0) >> 4) * 8,
            y: (xy_byte & 0x0F) * 4,
        }
    })
}

// ── TileRoom ──────────────────────────────────────────────────────────

const MAP_HEADER_SIZE: u16 = 4;

/// Room tile storage — double-buffered (`current`/`next`) so the
/// incoming room can be decoded while the outgoing one is still being
/// rendered mid-scroll-transition. Owns the active map's compressed
/// blob (`OVERWORLD_MAP` or `DUNGEONS_MAP`) so `load_room` can decode
/// from it directly.
///
/// ardynia:src/tileRoom.h:32 struct TileRoom
pub struct TileRoom {
    pub map: &'static [u8],
    pub rooms: [TileDef; TILES_PER_ROOM * 2],
    pub x: u8,
    pub y: u8,
    pub current_room_offset: usize,
    pub next_room_offset: usize,
}

impl Default for TileRoom {
    #[no_panic]
    fn default() -> Self {
        TileRoom {
            map: &super::overworld_data::OVERWORLD_MAP,
            rooms: [TileDef::Blank; TILES_PER_ROOM * 2],
            x: 0,
            y: 0,
            current_room_offset: 0,
            next_room_offset: TILES_PER_ROOM,
        }
    }
}

impl TileRoom {
    /// `map[index]`, or 0 past its end.
    #[no_panic]
    pub fn map_byte(&self, index: usize) -> u8 {
        self.map.get(index).copied().unwrap_or(0)
    }

    /// ardynia:src/tileRoom.cpp:53 TileRoom::getRoomIndex
    #[no_panic]
    pub fn get_room_index(&self, rx: u8, ry: u8) -> u8 {
        let map_width = self.map_byte(2);
        map_width * ry + rx
    }

    /// ardynia:src/tileRoom.cpp:59 TileRoom::getTileAt
    #[no_panic]
    pub fn get_tile_at(&self, px: u8, py: u8) -> TileDef {
        let col = (px / TILE_SIZE) as usize;
        let row = (py / TILE_SIZE) as usize;
        if col >= TILES_PER_ROW as usize || row >= TILES_PER_COLUMN as usize {
            return TileDef::Stone;
        }
        let target = row * TILES_PER_ROW as usize + col;
        self.rooms
            .get(self.current_room_offset + target)
            .copied()
            .unwrap_or(TileDef::Stone)
    }

    /// ardynia:src/tileRoom.cpp:64 TileRoom::setTileAt
    #[no_panic]
    pub fn set_tile_at(&mut self, px: u8, py: u8, offset: usize, tile: TileDef) {
        let col = (px / TILE_SIZE) as usize;
        let row = (py / TILE_SIZE) as usize;
        if col >= TILES_PER_ROW as usize || row >= TILES_PER_COLUMN as usize {
            return;
        }
        let target = row * TILES_PER_ROW as usize + col;
        if let Some(slot) = self.rooms.get_mut(offset + target) {
            *slot = tile;
        }
    }

    /// Load a compressed room from `self.map` into `self.rooms` starting
    /// at `offset` — see the original's own doc comment (reproduced
    /// below) for the two-tiles-per-byte + per-room RLE format.
    ///
    /// maps are compressed in two ways:
    /// * two tiles per byte, as there are fewer than 16 tiles
    /// * run-length encoding removes long runs of the same tile
    ///
    /// The RLE is done per room, with a header section containing each
    /// room's starting index — necessary because RLE gives each room a
    /// different compressed size.
    ///
    /// Decompression: turn `(room_x, room_y)` into a linear room number;
    /// look up that room's starting byte offset (and the next room's,
    /// to know how many bytes belong to this one) in the header's index
    /// table; walk the room's bytes one nibble at a time — a plain
    /// nibble is a tile id, a `Compression` (0xF) nibble starts a
    /// 3-nibble run `[0xF][count][tile]` expanding to `count+4` repeats.
    ///
    /// ardynia:src/tileRoom.cpp:108 TileRoom::loadRoom
    #[no_panic]
    pub fn load_room(&mut self, room_x: u8, room_y: u8, offset: usize) {
        let map = self.map;
        let byte = |i: usize| map.get(i).copied().unwrap_or(0);
        let length_of_map = u16::from_le_bytes([byte(0), byte(1)]);
        let map_width = byte(2);
        let map_height = byte(3);
        let num_rooms = map_width as u16 * map_height as u16;

        let room_number = self.get_room_index(room_x, room_y) as u16;

        let read_u16_at = |i: u16| -> u16 {
            let base = i as usize;
            u16::from_le_bytes([byte(base), byte(base + 1)])
        };

        let room_index =
            read_u16_at(MAP_HEADER_SIZE + room_number * 2) + num_rooms * 2 + MAP_HEADER_SIZE;
        let next_room_index = if room_number < num_rooms - 1 {
            read_u16_at(MAP_HEADER_SIZE + room_number * 2 + 2) + num_rooms * 2 + MAP_HEADER_SIZE
        } else {
            length_of_map
        };

        let num_nibbles = (next_room_index - room_index) * 2;
        let mut cur_nibble_index: u16 = 0;
        let mut offset = offset;
        let max_offset = offset + TILES_PER_ROOM;

        let nibble_at = |n: u16| -> u8 {
            let raw = byte(room_index as usize + (n >> 1) as usize);
            if n & 1 != 0 { raw & 0xF } else { raw >> 4 }
        };

        while cur_nibble_index < num_nibbles {
            let nibble = nibble_at(cur_nibble_index);

            if nibble == TileDef::Compression as u8 {
                let count = nibble_at(cur_nibble_index + 1);
                let tile_id = TileDef::from_nibble(nibble_at(cur_nibble_index + 2));

                for _ in 0..(count + 4) {
                    // Same guard as the plain-nibble branch below: an
                    // over-long compressed run must not clobber the next
                    // room's slot (or, worse, index past `self.rooms`
                    // entirely — a device-crashing panic under
                    // panic = "immediate-abort" over a single malformed
                    // asset byte).
                    if offset < max_offset
                        && let Some(slot) = self.rooms.get_mut(offset)
                    {
                        *slot = tile_id;
                        offset += 1;
                    }
                }
                cur_nibble_index += 3;
            } else {
                // A compression run can leave a dead nibble at the end
                // of the room's data — don't let it clobber the next
                // room's slot.
                if offset < max_offset
                    && let Some(slot) = self.rooms.get_mut(offset)
                {
                    *slot = TileDef::from_nibble(nibble);
                    offset += 1;
                }
                cur_nibble_index += 1;
            }
        }
    }

    /// ardynia:src/tileRoom.cpp:165 TileRoom::swapRooms
    #[no_panic]
    pub fn swap_rooms(&mut self) {
        core::mem::swap(&mut self.current_room_offset, &mut self.next_room_offset);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_per_room_matches_original() {
        // (128-16)/16 = 7 columns, 64/16 = 4 rows.
        assert_eq!(TILES_PER_ROW, 7);
        assert_eq!(TILES_PER_COLUMN, 4);
        assert_eq!(TILES_PER_ROOM, 28);
    }

    #[test]
    fn mirrored_tile_lookup_matches_source_table() {
        assert_eq!(
            resolve_tile_render(TileDef::LowerLeftCorner, 0, true),
            TileRenderOp::Tile {
                tile: TileDef::UpperLeftCorner,
                mirror: super::super::entity::MIRROR_VERTICAL,
                invert: true,
            }
        );
        assert_eq!(
            resolve_tile_render(TileDef::RightWall, 0, true),
            TileRenderOp::Tile {
                tile: TileDef::LeftWall,
                mirror: super::super::entity::MIRROR_HORIZONTAL,
                invert: true,
            }
        );
    }

    #[test]
    fn blank_tile_decorates_only_in_overworld_on_seed_match() {
        // seed % 7 == 1
        assert_eq!(
            resolve_tile_render(TileDef::Blank, 1, false),
            TileRenderOp::Decoration { mirror_seed: 1 }
        );
        // Wrong seed, still overworld: plain blank tile.
        assert_eq!(
            resolve_tile_render(TileDef::Blank, 2, false),
            TileRenderOp::Tile {
                tile: TileDef::Blank,
                mirror: 0,
                invert: false,
            }
        );
        // Matching seed, but in a dungeon: no decoration.
        assert_eq!(
            resolve_tile_render(TileDef::Blank, 1, true),
            TileRenderOp::Tile {
                tile: TileDef::Blank,
                mirror: 0,
                invert: true,
            }
        );
    }

    #[test]
    fn ladder_water_door_never_invert_in_dungeons() {
        for tile in [TileDef::Ladder, TileDef::Water, TileDef::Door] {
            match resolve_tile_render(tile, 0, true) {
                TileRenderOp::Tile { invert, .. } => assert!(!invert),
                other => panic!("expected Tile, got {other:?}"),
            }
        }
    }

    #[test]
    fn decode_room_entities_unpacks_type_misc_and_position() {
        let room = &super::super::overworld_data::OVERWORLD_ROOM_0_0;
        let mut decoded = decode_room_entities(room);
        // room0_0: 2 entities — misc=0 SECRET_WALL @ xy(16,16), misc=2
        // TELEPORTER @ xy(16,16).
        let first = decoded.next().unwrap();
        assert_eq!(first.entity_type, entity_types::SECRET_WALL);
        assert_eq!(first.misc, 0);
        assert_eq!(first.x, 16);
        assert_eq!(first.y, 16);

        let second = decoded.next().unwrap();
        assert_eq!(second.entity_type, entity_types::TELEPORTER);
        assert_eq!(second.misc, 2);

        assert!(decoded.next().is_none());
    }

    #[test]
    fn decode_empty_room_yields_nothing() {
        let mut decoded = decode_room_entities(&super::super::overworld_data::EMPTY_ROOM);
        assert!(decoded.next().is_none());
    }

    #[test]
    fn load_room_decodes_first_overworld_room() {
        let mut tr = TileRoom::default();
        tr.load_room(0, 0, 0);
        // Every decoded tile must be a real tile id 0-12 (no stray
        // Compression markers or reserved 13/14 leaking through).
        for i in 0..TILES_PER_ROOM {
            let tile = tr.rooms[i];
            assert_ne!(tile, TileDef::Compression);
        }
    }

    /// Bit-exact cross-check against an independent Python
    /// reimplementation of the same nibble-walk/RLE algorithm, run
    /// directly against `overworld_map`'s source bytes (not through this
    /// port at all) — not just "doesn't panic and produces valid enum
    /// values," but the literal expected tile sequence for 4 rooms
    /// spread across the map (corners and an interior room).
    #[test]
    fn load_room_matches_independent_reference_decoder() {
        let cases: [(u8, u8, [u8; TILES_PER_ROOM]); 4] = [
            (
                0,
                0,
                [
                    4, 4, 4, 6, 6, 6, 6, 4, 4, 4, 6, 6, 6, 6, 2, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0,
                    0, 0,
                ],
            ),
            (
                1,
                0,
                [
                    6, 6, 11, 11, 11, 11, 11, 6, 6, 0, 0, 0, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 6, 0, 0,
                    0, 0, 0,
                ],
            ),
            (
                3,
                3,
                [
                    4, 7, 4, 4, 4, 4, 4, 0, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 6, 0, 0, 4, 4, 4, 4, 4,
                    4, 4,
                ],
            ),
            (
                6,
                5,
                [
                    4, 0, 0, 4, 4, 4, 4, 0, 0, 0, 4, 4, 4, 4, 0, 0, 0, 0, 0, 4, 4, 6, 6, 6, 6, 6,
                    6, 6,
                ],
            ),
        ];

        for (rx, ry, expected) in cases {
            let mut tr = TileRoom::default();
            tr.load_room(rx, ry, 0);
            for i in 0..TILES_PER_ROOM {
                assert_eq!(
                    tr.rooms[i] as u8, expected[i],
                    "room({rx},{ry}) tile {i} mismatch"
                );
            }
        }
    }

    #[test]
    fn swap_rooms_exchanges_offsets() {
        let mut tr = TileRoom::default();
        let (a, b) = (tr.current_room_offset, tr.next_room_offset);
        tr.swap_rooms();
        assert_eq!(tr.current_room_offset, b);
        assert_eq!(tr.next_room_offset, a);
    }
}
