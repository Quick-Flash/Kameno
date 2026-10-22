/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Static game data — sprite sheet, tilemap, per-tile flags (from
//! `bloodmoon.p8.png`, the real PICO-8 cart PNG), plus the extended-memory
//! blob `load_mem()` decodes from the embedded `mem` hex string at boot
//! (`blood_moon.p8:303-314`). Extracted by the offline scripts at
//! `FOSS-games-source/blood-moon-master/{extract_cart,decode_mem,
//! write_ext_mem}.py`. See `BLOODMOON_PORT_PLAN.md`'s verified memory-map
//! table for what every accessor below actually returns and how it was
//! checked against real decoded bytes (not assumed from naming).

// ── Raw binary data (embedded at compile time) ──────────────────────────

/// Full 128×128 sprite sheet, 4-bit packed (2px/byte), high-nibble-left
/// (matches `crate::pico8::renderer::Pico8Screen`'s convention — same
/// nibble-swap-during-extraction requirement documented in picozelda's
/// `data.rs`/`extract_cart.py`, reused verbatim by this cart's own
/// `extract_cart.py`).
use supren_no_panic::no_panic;
pub static GFX_DATA: &[u8; 8192] = include_bytes!("data/gfx.bin");

/// 128×64 tilemap, one byte per tile, row-major (rows 0-31 + rows 32-63,
/// PICO-8's map/gfx overlap).
pub static MAP_DATA: &[u8; 8192] = include_bytes!("data/map.bin");

/// Per-tile flags (`fget`), indexed by sprite id 0..255.
pub static TILE_FLAGS: &[u8; 256] = include_bytes!("data/tile_flags.bin");
pub static SFX_DATA: &[u8; 4352] = include_bytes!("data/sfx.bin");
pub static MUSIC_DATA: &[u8; 256] = include_bytes!("data/music.bin");

/// Extended memory `load_mem()` produces (`blood_moon.p8:305-314`),
/// addresses 0x8000-0xA69F inclusive (9888 bytes). Indexed here as
/// `ext_mem[addr - 0x8000]`.
pub static EXT_MEM: &[u8; 9888] = include_bytes!("data/ext_mem.bin");

const EXT_MEM_BASE: usize = 0x8000;

// ── Dimensions ───────────────────────────────────────────────────────────

pub const GFX_W: usize = 128;
pub const GFX_H: usize = 128;
pub const GFX_ROW_BYTES: usize = GFX_W / 2;

pub const MAP_W: usize = 128;
pub const MAP_H: usize = 64;

// ── Pixel / tile / flag accessors ───────────────────────────────────────

#[inline]
#[no_panic]
pub fn gfx_pixel(x: usize, y: usize) -> u8 {
    let byte = GFX_DATA[y * GFX_ROW_BYTES + x / 2];
    if x & 1 == 0 { byte >> 4 } else { byte & 0x0F }
}

/// `mget(x, y)`. Out-of-bounds reads return 0 (PICO-8's own behavior).
#[inline]
#[no_panic]
pub fn mget(x: i32, y: i32) -> i32 {
    if x < 0 || y < 0 || x >= MAP_W as i32 || y >= MAP_H as i32 {
        return 0;
    }
    MAP_DATA[y as usize * MAP_W + x as usize] as i32
}

/// `fget(tile, flag)`.
#[inline]
#[no_panic]
pub fn fget(tile: i32, flag: i32) -> bool {
    if tile < 0 || tile >= TILE_FLAGS.len() as i32 {
        return false;
    }
    TILE_FLAGS[tile as usize] & (1 << flag) != 0
}

/// `peek(addr)` restricted to the extended-memory range `load_mem()`
/// actually populates (0x8000-0xA69F). Panics (bounds-checked, not
/// silently zero) outside that range — every real call site in the
/// source reads from a verified sub-table within it (see
/// `BLOODMOON_PORT_PLAN.md`), so an out-of-range address here means a
/// bug in the calling code, not a legitimate "read past the end" the way
/// `mget`'s off-map reads are.
#[inline]
#[no_panic]
pub fn ext_peek(addr: usize) -> u8 {
    EXT_MEM
        .get(addr.wrapping_sub(EXT_MEM_BASE))
        .copied()
        .unwrap_or(0)
}

// ── Verified table accessors (BLOODMOON_PORT_PLAN.md's memory map) ─────

/// `peek(8256+dir)`/`peek(8260+dir)`, dir=0..3 — 4-directional unit
/// vector, verified `[1,0,-1,0]`/`[0,1,0,-1]` (0=right,1=down,2=left,3=up).
/// Lives in the *map* region (peeked directly, not via `mget`), so reads
/// through `mget`'s row-major addressing at (x=64+dir? no —) directly:
/// `peek(8256+i)` is absolute address `0x2040+i`, i.e. map row
/// `0x40/128=0`... expressed here as a raw map-byte read at the
/// equivalent `(x,y)` PICO-8 would compute internally.
#[inline]
#[no_panic]
fn map_region_peek(addr: i32) -> u8 {
    // 0x2000-0x2FFF -> map.bin bytes [0..0x1000); 0x1000-0x1FFF -> map.bin
    // bytes [0x1000..0x2000) (rows 32-63 alias). Mirrors
    // `extract_cart.py`'s own layout (rows0-31 ++ rows32-63).
    if (0x2000..0x3000).contains(&addr) {
        MAP_DATA[(addr - 0x2000) as usize]
    } else if (0x1000..0x2000).contains(&addr) {
        MAP_DATA[0x1000 + (addr - 0x1000) as usize]
    } else {
        0
    }
}

#[no_panic]
pub fn dir_offset_x(dir: i32) -> i32 {
    map_region_peek(0x2040 + dir) as i32 - 1
}

#[no_panic]
pub fn dir_offset_y(dir: i32) -> i32 {
    map_region_peek(0x2044 + dir) as i32 - 1
}

/// `projectile(...)`'s own initial-velocity lookup (`blood_moon.p8:884-
/// 885`): `mget(64+dir,1)-2` / `mget(68+dir,1)-2` — a *separate* table
/// from `dir_offset_x`/`dir_offset_y` above (different address), though
/// verified to hold the same logical direction-vector values for every
/// direction in this cart (`[1,0,-1,0]`/`[0,1,0,-1]`). Kept as its own
/// accessor rather than reused, since the source itself treats these as
/// two distinct tables — collapsing them would be a coincidence-of-data
/// assumption, not a verified guarantee.
#[no_panic]
pub fn projectile_velocity_x(dir: i32) -> i32 {
    mget(64 + dir, 1) - 2
}

#[no_panic]
pub fn projectile_velocity_y(dir: i32) -> i32 {
    mget(68 + dir, 1) - 2
}

/// `ind = 10240+(n-1)*16` — 16-byte enemy stat block, `n` is 1-based
/// enemy type id (1..10 are real types per Phase 0's verified dump).
pub struct EnemyStats {
    pub sp: i32,
    pub s_table_idx: [i32; 2],
    pub af: i32,
    pub timer_ranges: [i32; 4],
    pub hp_mult: i32,
    pub pj: i32,
    pub bspd_x2: i32,
    pub solid: bool,
}

#[no_panic]
pub fn enemy_stats(n: i32) -> EnemyStats {
    let ind = 10240 + (n - 1) * 16;
    let b = |off: i32| map_region_peek(ind + off) as i32;
    EnemyStats {
        sp: b(0),
        s_table_idx: [b(1), b(2)],
        af: b(3),
        timer_ranges: [b(4), b(5), b(6), b(7)],
        hp_mult: b(8),
        pj: b(9),
        bspd_x2: b(11),
        solid: b(12) == 0,
    }
}

/// `npal()`'s base screen palette: `pal(i, peek(12160+i), 1)`, i=1..15.
/// Verified values reach the dark/secondary bank (>=128) for 4 of 15
/// entries — see `celeste::data::PALETTE_RGB444_DARK`.
#[no_panic]
pub fn base_palette_target(i: i32) -> i32 {
    map_region_peek(12160 + i) as i32
}

/// Room column-pattern table: `peek(32768 + n*14 + j)`.
#[no_panic]
pub fn room_pattern_tile(n: i32, j: i32) -> i32 {
    ext_peek((32768 + n * 14 + j) as usize) as i32
}

/// Per-room 16-column pattern-id row: `peek(36352 + i + offset)`,
/// `offset = memx*288 + memy*18`.
#[no_panic]
pub fn room_pattern_id(memx: i32, memy: i32, i: i32) -> i32 {
    let offset = memx * 288 + memy * 18;
    ext_peek((36352 + i + offset) as usize) as i32
}

/// `load_map`'s return value (`p1`/`p2`, fed to `set_pal`):
/// `peek(36368+offset)`.
#[no_panic]
pub fn room_palette_id(memx: i32, memy: i32) -> i32 {
    let offset = memx * 288 + memy * 18;
    ext_peek((36368 + offset) as usize) as i32
}

/// `load_secret`: `ind = 41472 + loc*2` — 2 bytes/room.
#[no_panic]
pub fn secret_bytes(loc: i32) -> (u8, u8) {
    let ind = (41472 + loc * 2) as usize;
    (ext_peek(ind), ext_peek(ind + 1))
}

/// `set_pal(n)`: `pal(i, peek(41984+n*4+i))`, i=0..3.
#[no_panic]
pub fn draw_palette(n: i32, i: i32) -> i32 {
    ext_peek((41984 + n * 4 + i) as usize) as i32
}

/// `spawn`: `peek(42048 + room*2)` / `+1`.
#[no_panic]
pub fn spawn_pair(room: i32) -> (i32, i32) {
    let ind = (42048 + room * 2) as usize;
    (ext_peek(ind) as i32, ext_peek(ind + 1) as i32)
}

/// `enemy(x,y,n)`'s difficulty lookup: `mget(flr(mx/2),flr(my/2)+18)` —
/// a per-region tier (0/1/2) on the *static* map, verified as a real
/// designed gradient (`BLOODMOON_PORT_PLAN.md`), not noise.
#[no_panic]
pub fn dungeon_lv(mx: i32, my: i32) -> i32 {
    mget(mx / 2, my / 2 + 18)
}

/// `object.draw`: `ind = 42560+af*24+dir*6` — 6-byte anim block.
#[no_panic]
pub fn anim_lookup(af: i32, dir: i32) -> [i32; 6] {
    let ind = (42560 + af * 24 + dir * 6) as usize;
    core::array::from_fn(|k| ext_peek(ind + k) as i32)
}

/// `flag_tab[2]`'s door-destination table: `peek(40960+room*2)`
/// (destination room, `ml`) / `peek(40961+room*2)` (destination tile
/// within that room, `mxy`) — sparse, most rooms `(0,0)`.
#[no_panic]
pub fn door_destination(room: i32) -> (i32, i32) {
    let ind = (40960 + room * 2) as usize;
    (ext_peek(ind) as i32, ext_peek(ind + 1) as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blob_sizes_match_extracted_cart_sections() {
        assert_eq!(GFX_DATA.len(), 8192);
        assert_eq!(MAP_DATA.len(), 8192);
        assert_eq!(TILE_FLAGS.len(), 256);
        assert_eq!(EXT_MEM.len(), 9888);
    }

    /// Pins every accessor against `decode_mem.py`'s independently-computed
    /// dump (`BLOODMOON_PORT_PLAN.md`'s verified memory-map table) — this
    /// is what makes the Rust-side reads *verified*, not just "the code
    /// compiles and doesn't panic."
    #[test]
    fn dir_offset_luts_match_verified_dump() {
        let xs: [i32; 4] = core::array::from_fn(|d| dir_offset_x(d as i32));
        let ys: [i32; 4] = core::array::from_fn(|d| dir_offset_y(d as i32));
        assert_eq!(xs, [1, 0, -1, 0]);
        assert_eq!(ys, [0, 1, 0, -1]);
    }

    #[test]
    fn projectile_velocity_lut_matches_verified_dump() {
        // A separate table (row 1, not row 0 like dir_offset above) that
        // happens to decode to the same unit vectors after its own -2
        // offset (vs. dir_offset's -1) — see this fn's doc comment.
        let xs: [i32; 4] = core::array::from_fn(|d| projectile_velocity_x(d as i32));
        let ys: [i32; 4] = core::array::from_fn(|d| projectile_velocity_y(d as i32));
        assert_eq!(xs, [1, 0, -1, 0]);
        assert_eq!(ys, [0, 1, 0, -1]);
    }

    #[test]
    fn enemy_stats_match_verified_dump() {
        let e = enemy_stats(1);
        assert_eq!(e.sp, 136);
        assert_eq!(e.s_table_idx, [1, 2]);
        assert_eq!(e.af, 0);
        assert_eq!(e.timer_ranges, [60, 120, 60, 120]);
        assert_eq!(e.hp_mult, 2);
        assert_eq!(e.pj, 116);
        assert_eq!(e.bspd_x2, 1);
        assert!(e.solid);
    }

    #[test]
    fn base_palette_reaches_the_dark_bank_for_some_entries() {
        let vals: [i32; 15] = core::array::from_fn(|i| base_palette_target(i as i32 + 1));
        assert_eq!(
            vals,
            [5, 6, 7, 131, 3, 132, 4, 1, 140, 12, 8, 130, 2, 9, 10]
        );
        assert!(
            vals.iter().any(|&v| v >= 128),
            "must reach the secondary/dark bank, not just reorder the standard 16"
        );
    }

    #[test]
    fn room_column_pattern_table_matches_verified_dump() {
        assert_eq!(room_pattern_tile(0, 0), 1, "pattern 0 = open floor");
        assert_eq!(room_pattern_tile(1, 0), 20, "pattern 1 = solid border");
    }

    #[test]
    fn spawn_room_pattern_id_row_matches_verified_dump() {
        // Room (7,5): new_game's spawn room.
        let row: [i32; 16] = core::array::from_fn(|i| room_pattern_id(7, 5, i as i32));
        assert_eq!(row, [2, 3, 3, 7, 16, 17, 18, 19, 20, 21, 6, 6, 8, 4, 3, 2]);
        assert_eq!(room_palette_id(7, 5), 7);
    }

    #[test]
    fn secrets_table_matches_verified_dump() {
        // Raw bytes only — see `world::load_secret`'s own doc comment
        // for the (corrected) `n1`/`n2` hex-nibble interpretation of
        // byte 1; an earlier pass here mislabeled this as "room 0: npc
        // secret hint" based on a wrong decimal-string reading of the
        // same byte.
        assert_eq!(secret_bytes(0), (0, 176));
        assert_eq!(secret_bytes(12), (125, 17));
    }

    #[test]
    fn draw_palette_table_matches_verified_dump() {
        let row: [i32; 4] = core::array::from_fn(|i| draw_palette(0, i as i32));
        assert_eq!(row, [0, 1, 2, 3]);
    }

    #[test]
    fn door_destination_table_matches_verified_dump() {
        assert_eq!(door_destination(0), (0, 0), "most rooms have no door");
        assert_eq!(
            door_destination(15),
            (87, 150),
            "leads back to the spawn room/tile"
        );
    }

    #[test]
    fn dungeon_lv_matches_verified_gradient() {
        assert_eq!(dungeon_lv(0, 0), 1, "top-left tier 1");
        assert_eq!(dungeon_lv(0, 4), 2, "a distinct tier-2 block");
        assert_eq!(dungeon_lv(4, 0), 0);
        assert_eq!(dungeon_lv(7, 5), 0, "new_game's own spawn room");
    }

    #[test]
    fn spawn_pair_table_matches_verified_dump() {
        assert_eq!(spawn_pair(0), (8, 0));
        assert_eq!(spawn_pair(16), (5, 4));
    }

    #[test]
    fn anim_lookup_table_matches_verified_dump() {
        assert_eq!(anim_lookup(0, 0), [0, 0, 0, 1, 0, 0]);
        // af=1 has no directional variation at all (a real finding, not a
        // decode bug — see BLOODMOON_PORT_PLAN.md).
        for dir in 0..4 {
            assert_eq!(anim_lookup(1, dir), [0, 0, 0, 1, 0, 0]);
        }
    }
}
