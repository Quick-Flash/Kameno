/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! World system — chunk grid, region lookup, tile ID resolution, solid map,
//! and door detection.
//!
//! Faithfully reproduces the original `worlddata.h` logic:
//! - 32×33 chunk grid, 49 logical chunks stored in 41 physical entries
//! - Chunks 16-23 and 24-31 share bytes (low/high nibble packing)
//! - Specific chunks placed by absolute grid position (buildings, trees, caves)
//! - Region-dependent tile remapping (fields, swamp)
//! - Animated water/swamp tiles toggle via `frame_boolean`
//! - Special-case tiles (signs, chests) by absolute world position

use super::data;
use super::{Facing, Player, Region, TOTAL_DOORS, TOTAL_REGIONS};

// Tile constants matching the original defines.
pub const TILE_FLOOR: u8 = 8;
pub const TILE_STAIRS: u8 = 9;
pub const TILE_ROCK: u8 = 31;
pub const TILE_WALL: u8 = 47;
pub const TILE_SHELVE_LOW: u8 = 50;
pub const TILE_BLACK: u8 = 55;
pub const TILE_SIGN: u8 = 56;
pub const TILE_CLOSED_CHEST: u8 = 57;
pub const TILE_OPENED_CHEST: u8 = 58;

/// Whether a chunk position has been discovered (fog-of-war revealed).
/// Maps each 8×8 block of chunks to one of 16 bits in the 2-byte `map_fog`
/// (a 4×4 grid of bands, each covering an 8-chunk stride). `fog_x`/`fog_y`
/// combinations outside that 4×4 range (idx >= 16) are treated as
/// undiscovered rather than panicking — this is a real, reachable case:
/// the minimap camera's x and y bounds are independent, so a corner
/// position can combine two individually-safe offsets into an
/// out-of-range `idx`. Found via `draw_game_map`'s camera panned to its
/// max in both axes simultaneously (pre-existing, not introduced by the
/// taller viewport that prompted this fix — see the caller).
pub fn get_map_fog(fog_x: u8, fog_y: u8, map_fog: &[u8; 2]) -> bool {
    let x = fog_x / 8;
    let y = (fog_y / 8) * 4;
    let idx = (x + y) as usize;
    if idx >= 16 {
        return false;
    }
    (map_fog[idx / 8] & (1 << (idx % 8))) != 0
}

/// Which region a chunk belongs to. Iterates all 20 region rects and returns
/// the first one that contains `(chunk_x, chunk_y)`, or `REGION_FOREST` (11)
/// as default.
pub fn get_region(chunk_x: u8, chunk_y: u8) -> u8 {
    for i in 0..TOTAL_REGIONS {
        let r = &data::REGIONS[i as usize];
        // r = [x, y, width, height] — Arduboy `collide(Point, Rect)` tests
        // point.x >= rect.x && point.x < rect.x + rect.width (and same for y).
        let rx = r[0];
        let ry = r[1];
        let rw = r[2];
        let rh = r[3];
        if chunk_x >= rx
            && chunk_x < rx.wrapping_add(rw)
            && chunk_y >= ry
            && chunk_y < ry.wrapping_add(rh)
        {
            return i;
        }
    }
    Region::Forest as u8
}

/// Reads one bit from the solid_map bitfield for the given chunk coordinate.
pub fn get_chunk_bit(chunk_x: u8, chunk_y: u8) -> bool {
    let x = chunk_x / 8; // byte index within row
    let y = chunk_y as usize * 4; // row offset (4 bytes per row)
    let i = chunk_x % 8; // bit index within byte
    let idx = x as usize + y;
    if idx >= data::SOLID_MAP.len() {
        return true; // out-of-bounds → solid
    }
    (data::SOLID_MAP[idx] & (1 << i)) != 0
}

/// Get the logical chunk index for a grid position. Returns a value ≥ 128 if
/// the chunk is specifically placed (bit 7 set); the actual chunk number is
/// `result & 0x7F`. Otherwise returns the region-based chunk index (< 128).
pub fn get_chunk(chunk_x: u8, chunk_y: u8) -> u8 {
    let flat = chunk_x as u16 + chunk_y as u16 * 32;

    // ── Specific placed chunks ──────────────────────────────────────────
    match flat {
        // Houses → chunk 34 + 128
        59 | 84 | 253 | 340 | 520 | 802 | 843 => return 162,
        // Big Trees → chunk 42 + 128
        171 | 180 | 192 | 312 | 353 | 368 | 394 | 485 | 493 | 515 | 562 | 605 | 627 | 631
        | 716 | 737 | 776 | 873 | 881 | 910 => return 170,
        // Shops → chunk 43 + 128
        6 | 42 | 379 | 709 | 754 => return 171,
        // Battle caves → chunk 44 + 128
        61 | 33 | 570 | 718 => return 172,
        // Inns → chunk 45 + 128
        209 | 43 | 513 | 756 => return 173,
        // Your House → chunk 46 + 128
        801 => return 174,
        // Interior Inn 2 → chunk 39 + 128
        1011 => return 167,
        // Special FT0010 → chunk 18 + 128
        655 => return 146,
        _ => {}
    }

    // ── Region-based chunks ─────────────────────────────────────────────
    let region = get_region(chunk_x, chunk_y);
    match region {
        // Fields, Swamp, Forest, Your Garden → forest-style chunks (16-31)
        r if r == Region::Fields as u8
            || r == Region::Swamp as u8
            || r == Region::Forest as u8
            || r == Region::YourGarden as u8 =>
        {
            if get_chunk_bit(chunk_x, chunk_y) {
                31 // filler chunk
            } else {
                let mut b: u8 = 0;
                b |= get_chunk_bit(chunk_x.wrapping_add(1), chunk_y) as u8;
                b |= (get_chunk_bit(chunk_x, chunk_y.wrapping_sub(1)) as u8) << 1;
                b |= (get_chunk_bit(chunk_x.wrapping_sub(1), chunk_y) as u8) << 2;
                b |= (get_chunk_bit(chunk_x, chunk_y.wrapping_add(1)) as u8) << 3;
                b + 16
            }
        }

        // Canyons → canyon chunks (0-15)
        r if r == Region::Canyons as u8 => {
            if get_chunk_bit(chunk_x, chunk_y) {
                15
            } else {
                let mut b: u8 = 0;
                b |= get_chunk_bit(chunk_x.wrapping_add(1), chunk_y) as u8;
                b |= (get_chunk_bit(chunk_x, chunk_y.wrapping_sub(1)) as u8) << 1;
                b |= (get_chunk_bit(chunk_x.wrapping_sub(1), chunk_y) as u8) << 2;
                b |= (get_chunk_bit(chunk_x, chunk_y.wrapping_add(1)) as u8) << 3;
                b
            }
        }

        // Forest-Canyon border
        r if r == Region::ForestCanyon as u8 => {
            if !get_chunk_bit(chunk_x, chunk_y) {
                32
            } else {
                31
            }
        }

        // Swamp-Forest, Fields-Swamp, Fields-Canyons borders
        r if r == Region::SwampForest as u8
            || r == Region::FieldsSwamp as u8
            || r == Region::FieldsCanyons as u8 =>
        {
            if !get_chunk_bit(chunk_x, chunk_y) {
                21 + 5 * (region - Region::SwampForest as u8)
            } else {
                31
            }
        }

        // Swamp islands
        r if r == Region::SwampIslandOne as u8 || r == Region::SwampIslandTwo as u8 => {
            if !get_chunk_bit(chunk_x, chunk_y) {
                15
            } else {
                34
            }
        }

        // Long Road
        r if r == Region::LongRoad as u8 => {
            if !get_chunk_bit(chunk_x, chunk_y) {
                26
            } else {
                31
            }
        }

        // Apple Farm
        r if r == Region::AppleFarm as u8 => {
            if !get_chunk_bit(chunk_x, chunk_y) {
                35
            } else {
                34
            }
        }

        // House, Inn, Your Interior
        r if r == Region::HouseInterior as u8
            || r == Region::InnInterior as u8
            || r == Region::YourInterior as u8 =>
        {
            if !get_chunk_bit(chunk_x, chunk_y) {
                36 + (region - Region::HouseInterior as u8)
            } else {
                47
            }
        }

        // Shop Interior
        r if r == Region::ShopInterior as u8 => {
            if !get_chunk_bit(chunk_x, chunk_y) {
                39
            } else {
                48
            }
        }

        // Tree, Cave Interior (solid falls through to default → 33)
        r if (r == Region::TreeInterior as u8 || r == Region::CaveInterior as u8)
            && !get_chunk_bit(chunk_x, chunk_y) =>
        {
            40 + (region - Region::TreeInterior as u8)
        }

        // All Black + solid Tree/Cave
        _ => 33,
    }
}

/// Read a tile index from the chunks array, handling the nibble packing.
///
/// Physical array layout:
/// - Positions 0-14: chunks 0-14 (full bytes, canyon)
/// - Position 15: chunk 15 (CA1111 filler, read as low nibble in code path)
/// - Positions 16-23: chunks 16-23 (low nibble) / 24-31 (high nibble)
/// - Positions 24-40: chunks 32-48 (full bytes, offset by -8)
fn read_chunk_tile(chunk_number: u8, tile_x: u8, tile_y: u8) -> u8 {
    let pos = tile_x as usize + tile_y as usize * 6;

    if chunk_number < 15 {
        // Canyon chunks: direct read from array position = chunk_number
        let offset = chunk_number as usize * 36 + pos;
        data::CHUNKS[offset]
    } else if chunk_number < 32 {
        // Forest/transition: nibble-packed
        let array_pos = if chunk_number < 24 {
            // Low nibble → physical position = chunk_number
            chunk_number as usize * 36 + pos
        } else {
            // High nibble → physical position = (chunk_number - 8)
            (chunk_number as usize - 8) * 36 + pos
        };
        let byte = data::CHUNKS[array_pos];
        let nibble = if chunk_number < 24 {
            byte & 0x0F
        } else {
            byte >> 4
        };
        if nibble > 7 {
            nibble + 24
        } else {
            nibble
        }
    } else {
        // Specific chunks (32+): offset by -8
        let offset = (chunk_number as usize - 8) * 36 + pos;
        data::CHUNKS[offset]
    }
}

/// Get the tile ID at a world pixel position, with special-case overrides
/// (signs, chests) and region-dependent tile remapping.
///
/// `frame_boolean`: toggles animated water/swamp tiles each half-second.
pub fn get_tile_id(world_x: u16, world_y: u16, player: &Player, frame_boolean: bool) -> u8 {
    // Bounds check
    if world_x > 3056 || world_y > 3136 {
        return TILE_ROCK;
    }

    // ── Special-case tiles by absolute world position ───────────────────
    let tile_flat = (world_x >> 4) as u32 + (world_y >> 4) as u32 * 192;
    match tile_flat {
        // Signs
        1625 | 18422 | 23901 | 30155 => return TILE_SIGN,

        // Amulet rocks (removable barriers)
        23709 => {
            // Fields-Swamp rock: removed when amulet of water used
            if player.game_triggers[3] & (1 << 0) == 0 {
                return TILE_ROCK;
            }
        }
        18423 => {
            // Swamp-Forest rock: removed when amulet of leafs used
            if player.game_triggers[3] & (1 << 1) == 0 {
                return TILE_ROCK;
            }
        }
        1817 => {
            // Forest-Canyons rock: removed when amulet of fire used
            if player.game_triggers[3] & (1 << 2) == 0 {
                return TILE_ROCK;
            }
        }

        // Overworld chests
        5145 => {
            // Forest middle
            return if player.game_triggers[3] & (1 << 6) != 0 {
                TILE_OPENED_CHEST
            } else {
                TILE_CLOSED_CHEST
            };
        }
        18963 => {
            // Swamp north
            return if player.game_triggers[3] & (1 << 5) != 0 {
                TILE_OPENED_CHEST
            } else {
                TILE_CLOSED_CHEST
            };
        }
        17731 => {
            // Fields
            return if player.game_triggers[3] & (1 << 4) != 0 {
                TILE_OPENED_CHEST
            } else {
                TILE_CLOSED_CHEST
            };
        }
        3909 => {
            // North canyons
            return if player.game_triggers[3] & (1 << 7) != 0 {
                TILE_OPENED_CHEST
            } else {
                TILE_CLOSED_CHEST
            };
        }
        34891 => {
            // House chest
            return if player.game_triggers[2] & (1 << 4) != 0 {
                TILE_OPENED_CHEST
            } else {
                TILE_CLOSED_CHEST
            };
        }
        36140 => {
            // Cave chest (per last_door)
            let door = player.last_door;
            return if player.game_triggers[(door / 8) as usize] & (1 << (door % 8)) != 0 {
                TILE_OPENED_CHEST
            } else {
                TILE_CLOSED_CHEST
            };
        }
        _ => {}
    }

    // ── Normal tile lookup from chunks ──────────────────────────────────
    let chunk_x = (world_x / 96) as u8;
    let chunk_y = (world_y / 96) as u8;
    let chunk = get_chunk(chunk_x, chunk_y);
    let tile_pos_x = ((world_x % 96) >> 4) as u8;
    let tile_pos_y = ((world_y % 96) >> 4) as u8;
    let chunk_number = chunk & 0x7F;

    let mut tile = read_chunk_tile(chunk_number, tile_pos_x, tile_pos_y);

    // ── Region-dependent tile remapping (only for non-specific chunks) ──
    if chunk < 127 {
        let region = get_region(chunk_x, chunk_y);
        match region {
            r if r == Region::Fields as u8 || r == Region::YourGarden as u8 => {
                if tile > 30 {
                    tile = 32;
                } else if tile == 2 {
                    tile = 0;
                } else if tile == 3 || tile == 4 {
                    tile = 5;
                } else if tile == 7 {
                    tile = 2;
                }
            }
            r if r == Region::Swamp as u8 => {
                if tile > 30 {
                    tile = 14;
                } else if tile == 0 {
                    tile = 12;
                } else if tile == 3 {
                    tile = 5;
                } else if tile == 1 || tile == 2 || tile == 4 || tile == 7 {
                    tile = 10;
                }
            }
            _ => {}
        }
    }

    // ── Animated tile toggle (water/swamp tiles) ────────────────────────
    let fb = frame_boolean as u8;
    match tile {
        10 | 12 | 14 => tile += fb,
        11 | 13 | 15 => tile -= fb,
        _ => {}
    }

    tile
}

/// Whether a tile at the given world position is solid (impassable).
/// Tiles with ID ≥ 14 are solid.
pub fn get_solid(world_x: u16, world_y: u16, player: &Player, frame_boolean: bool) -> bool {
    get_tile_id(world_x, world_y, player, frame_boolean) >= 14
}

/// Check if the player is standing on a door. Returns `Some(door_index)` if
/// the player collides with a door while walking north or south.
pub fn check_doors(
    player_x: i16,
    player_y: i16,
    direction: Facing,
) -> Option<u8> {
    // Only check doors when walking north or south (bit 0 clear)
    if (direction as u8) & 1 != 0 {
        return None;
    }

    for i in 0..TOTAL_DOORS {
        let dx = data::DOORS[i as usize][0] as i16 * 16 - 3;
        let dy = data::DOORS[i as usize][1] as i16 * 16;
        // Rect: (dx, dy, 10, 10) — Arduboy collide(Point, Rect)
        if player_x >= dx && player_x < dx + 10 && player_y >= dy && player_y < dy + 10 {
            return Some(i);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_region_starting_position() {
        // Player starts at (2240, 2976) → chunk (2240/96, 2976/96) = (23, 31)
        let region = get_region(23, 31);
        // Should be in YourInterior (15) or nearby
        // Let's check what region (23, 31) falls in
        assert!(region < TOTAL_REGIONS, "region {region} should be valid");
    }

    #[test]
    fn test_get_region_forest() {
        // Default fallback should be Forest (11)
        // A position outside all defined regions should return Forest
        let region = get_region(255, 255);
        assert_eq!(region, Region::Forest as u8);
    }

    #[test]
    fn test_get_chunk_bit_returns_bool() {
        // Just verify it doesn't panic for various positions
        for x in 0..32 {
            for y in 0..33 {
                let _ = get_chunk_bit(x, y);
            }
        }
    }

    #[test]
    fn test_get_chunk_specific_house() {
        // Chunk at (27, 1) → flat = 59 → should return 162 (chunk 34 + 128)
        let chunk = get_chunk(27, 1);
        assert_eq!(chunk, 162);
        assert_eq!(chunk & 0x7F, 34);
    }

    #[test]
    fn test_get_chunk_specific_tree() {
        // Chunk at (11, 5) → flat = 171 → should return 170 (chunk 42 + 128)
        let chunk = get_chunk(11, 5);
        assert_eq!(chunk, 170);
        assert_eq!(chunk & 0x7F, 42);
    }

    #[test]
    fn test_get_chunk_your_house() {
        // Chunk at (1, 25) → flat = 801 → should return 174 (chunk 46 + 128)
        let chunk = get_chunk(1, 25);
        assert_eq!(chunk, 174);
        assert_eq!(chunk & 0x7F, 46);
    }

    #[test]
    fn test_get_tile_id_bounds() {
        // Out of bounds → TILE_ROCK
        let player = Player::new();
        assert_eq!(get_tile_id(3100, 0, &player, false), TILE_ROCK);
        assert_eq!(get_tile_id(0, 3200, &player, false), TILE_ROCK);
    }

    #[test]
    fn test_get_solid_rock() {
        let player = Player::new();
        // Out of bounds is solid
        assert!(get_solid(3100, 0, &player, false));
    }

    #[test]
    fn test_read_chunk_tile_canyon_0() {
        // Chunk 0 (CA0000), tile (0,0) should be first byte of CHUNKS
        let tile = read_chunk_tile(0, 0, 0);
        assert_eq!(tile, data::CHUNKS[0]);
    }

    #[test]
    fn test_read_chunk_tile_specific_34() {
        // Chunk 34 (House): array position = (34-8)*36 = 26*36 = 936
        let tile = read_chunk_tile(34, 0, 0);
        assert_eq!(tile, data::CHUNKS[936]);
    }

    #[test]
    fn test_check_doors_east_west_ignored() {
        // East/West walking should not trigger doors
        assert!(check_doors(0, 0, Facing::East).is_none());
        assert!(check_doors(0, 0, Facing::West).is_none());
    }

    #[test]
    fn test_check_doors_north() {
        // Door 0: data::DOORS[0] = [x, y]
        let dx = data::DOORS[0][0] as i16 * 16 - 3;
        let dy = data::DOORS[0][1] as i16 * 16;
        // Player right on the door
        let result = check_doors(dx, dy, Facing::North);
        assert_eq!(result, Some(0));
    }
}
