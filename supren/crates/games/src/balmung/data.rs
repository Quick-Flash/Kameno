/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Static game data — palette, both sprite banks, map, and the
//! hardcoded tile-ID sets/tables `balmung.lua` uses for collision and
//! one-shot world state. Binary blobs were extracted from the TIC-80
//! cartridge (`~/Downloads/balmung.tic`)'s chunk table and are embedded
//! at compile time; cross-checked byte-for-byte against the
//! already-extracted `map.map` (bit-identical) and `sprites.png`
//! (bit-identical once decoded — it's bank 1, sprite ids 256-511, not
//! bank 0 as its filename might suggest; see below).
//!
//! TIC-80 packs each 8×8 sprite as its own contiguous 32-byte block
//! (4bpp, row-major, low nibble = first/leftmost pixel of the pair) —
//! *not* one flat raster bitmap the way PICO-8's sprite sheet is
//! (compare `celeste::data::gfx_pixel`). Verified empirically: decoding
//! bank 1 this way reproduces `sprites.png` with zero pixel
//! differences (brute-forced against row-major/col-major and
//! nibble-order alternatives, all of which failed).
//!
//! Two sprite banks exist (TIC-80's `TILES`/`SPRITES` chunk types 1/2):
//! bank 0 (ids 0-255) holds the map tileset plus most mob portrait
//! sprites; bank 1 (ids 256-511) holds bosses, the splash logo, and HUD
//! elements. Both are needed — `spr(id, ...)` calls in `balmung.lua`
//! reference ids across the full 0-511 range.

// ── Raw binary data (embedded at compile time) ─────────────────────────

/// Sprite bank 0 (ids 0-255) — the map tileset + most mob sprites.
/// 256 × 32 bytes (8×8 px, 4bpp, per-sprite blocks — see module doc).
use supren_no_panic::no_panic;
pub static TILES_DATA: &[u8; 8192] = include_bytes!("data/tiles.bin");

/// Sprite bank 1 (ids 256-511) — bosses, splash art, HUD elements.
/// Same packing as `TILES_DATA`; matches the pre-existing `sprites.png`
/// asset byte-for-byte once decoded.
pub static SPRITES_DATA: &[u8; 8192] = include_bytes!("data/sprites.bin");

/// The world map — 240×136 tiles, one byte per cell (a tile-bank-0
/// sprite id), row-major. Identical to `FOSS-games-source/balmung/map.map`.
pub static MAP_DATA: &[u8; MAP_W * MAP_H] = include_bytes!("data/map.bin");

pub const MAP_W: usize = 240;
pub const MAP_H: usize = 136;

/// TIC-80's 16-color cartridge palette (RGB444), extracted from the
/// `.tic`'s `PALETTE` chunk. Index matches the `spr`/tile pixel values
/// `sprite_pixel`/`mget` return.
pub const PALETTE_RGB444: supren_render::Palette16 = supren_render::Palette16::new([
    0x101, //  0 (20,12,28)
    0x323, //  1 (56,36,52)
    0x335, //  2 (48,52,80)
    0x444, //  3 (78,74,78)
    0x643, //  4 (105,76,48)
    0x453, //  5 (72,93,60)
    0xa44, //  6 (174,70,72)
    0x776, //  7 (113,113,97)
    0x679, //  8 (101,125,157)
    0x975, //  9 (149,125,85)
    0x799, // 10 (125,153,157)
    0x794, // 11 (121,157,64)
    0xda9, // 12 (210,170,153)
    0x7bb, // 13 (125,186,182)
    0xcc8, // 14 (206,198,141)
    0xeec, // 15 (234,238,206)
]);

/// Same palette in raw RGB888 — `PaletteAdjust`/`Grayscale`'s day-night
/// and curse-effect math (`balmung.lua:113-126`) reads/writes raw 0-255
/// color components via `peek`/`poke`; `PALETTE_RGB444` alone would lose
/// the precision that arithmetic needs to round-trip correctly.
pub const PALETTE_RGB888: [(u8, u8, u8); 16] = [
    (20, 12, 28),
    (56, 36, 52),
    (48, 52, 80),
    (78, 74, 78),
    (105, 76, 48),
    (72, 93, 60),
    (174, 70, 72),
    (113, 113, 97),
    (101, 125, 157),
    (149, 125, 85),
    (125, 153, 157),
    (121, 157, 64),
    (210, 170, 153),
    (125, 186, 182),
    (206, 198, 141),
    (234, 238, 206),
];

// ── Pixel accessors ────────────────────────────────────────────────────

/// `TILES_DATA`/`SPRITES_DATA`, unpacked from 4bpp (2 pixels/byte) to
/// 1 byte/pixel, **at Rust compile time** (a `const fn`, evaluated by
/// the compiler — not a build.rs step, and definitely not per-frame or
/// even per-boot runtime work). `sprite_pixel` used to shift/mask a
/// nibble out of a packed byte on *every single pixel* of every
/// sprite/tile drawn (tens of thousands of times per frame once real
/// gameplay was on screen) — doubling the sprite data's flash
/// footprint (16KB extra total, trivial against the 8MB flash budget)
/// buys back every one of those shift/mask/branch ops, leaving a
/// single array read. Same "precompute once instead of every frame"
/// idea as `Tic80State::palette_rgb444`, just applied to the other
/// per-pixel hot path.
#[no_panic]
const fn unpack_bank(packed: &[u8; 8192]) -> [u8; 16384] {
    let mut out = [0u8; 16384];
    let mut i = 0;
    while i < 8192 {
        out[i * 2] = packed[i] & 0xF;
        out[i * 2 + 1] = (packed[i] >> 4) & 0xF;
        i += 1;
    }
    out
}

pub static TILES_UNPACKED: [u8; 16384] = unpack_bank(TILES_DATA);
pub static SPRITES_UNPACKED: [u8; 16384] = unpack_bank(SPRITES_DATA);

/// Read a pixel from an *unpacked* sprite bank (`TILES_UNPACKED` or
/// `SPRITES_UNPACKED`). `sprite_id` is local to the bank (0..255
/// either way — bank 1's ids 256-511 map to local 0-255 by subtracting
/// 256 first). `x`/`y` in 0..8. Returns a palette index 0-15.
#[inline]
#[no_panic]
pub fn sprite_pixel(bank: &[u8; 16384], sprite_id: usize, x: usize, y: usize) -> u8 {
    bank.get(sprite_id * 64 + y * 8 + x).copied().unwrap_or(0)
}

/// `mget(x, y)` — the tile (bank-0 sprite id) at map cell `(x, y)`.
/// Out-of-range reads return 0, matching TIC-80's own `mget` semantics
/// (`balmung.lua`'s `savelocs`-building scan at boot relies on exactly
/// this: it scans `i` up to 249, 10 columns past the real 240-wide map).
#[inline]
#[no_panic]
pub fn mget(x: i32, y: i32) -> u8 {
    if x < 0 || y < 0 || x >= MAP_W as i32 || y >= MAP_H as i32 {
        return 0;
    }
    MAP_DATA[y as usize * MAP_W + x as usize]
}

// ── Hardcoded tile-ID sets (balmung.lua's SOLID/CLIMB/WATER/GRASS) ─────
//
// Collision here is *not* flag-based (`fget` is never called anywhere in
// the source) — just these hardcoded id sets checked against `mget()`.
// Copied verbatim from balmung.lua:23-32.

/// balmung.lua:23-26 SOLID
pub const SOLID: &[u8] = &[
    14, 15, 16, 18, 20, 21, 22, 26, 27, 30, 31, 33, 34, 37, 38, 41, 42, 43, 46, 47, 48, 49, 50, 57,
    58, 60, 63, 64, 65, 69, 70, 77, 82, 85, 86, 88, 98, 116, 122, 123, 124, 130, 137, 138, 139,
    140, 204, 220,
];

/// balmung.lua:28 CLIMB
pub const CLIMB: &[u8] = &[17, 19, 61, 62];

/// balmung.lua:30 WATER
pub const WATER: &[u8] = &[
    14, 15, 30, 31, 46, 47, 57, 58, 88, 122, 123, 124, 137, 138, 139, 140,
];

/// balmung.lua:32 GRASS
pub const GRASS: &[u8] = &[3, 6, 11, 54, 120];

/// `SOLID`/`CLIMB`/`WATER`/`GRASS` as 256-entry membership tables,
/// computed at compile time. Movement/collision code (`box_solid`,
/// climbing, footstep sound selection, ...) checks these tile sets
/// once or more per moving mob *per axis, every real tick* — a
/// `SOLID.contains(&tile)` linear scan (up to 48 comparisons) run that
/// often, across every active mob, adds up. Same "precompute once
/// instead of every frame" idea as `ANIM_TILE_LUT`/`TILES_UNPACKED`,
/// turning each check into a single array read.
#[no_panic]
const fn build_membership_lut(ids: &[u8]) -> [bool; 256] {
    let mut lut = [false; 256];
    let mut i = 0;
    while i < ids.len() {
        lut[ids[i] as usize] = true;
        i += 1;
    }
    lut
}
static SOLID_LUT: [bool; 256] = build_membership_lut(SOLID);
static CLIMB_LUT: [bool; 256] = build_membership_lut(CLIMB);
static WATER_LUT: [bool; 256] = build_membership_lut(WATER);
static GRASS_LUT: [bool; 256] = build_membership_lut(GRASS);

#[inline]
#[no_panic]
pub fn is_solid(tile: u8) -> bool {
    SOLID_LUT[tile as usize]
}
#[inline]
#[no_panic]
pub fn is_climb(tile: u8) -> bool {
    CLIMB_LUT[tile as usize]
}
#[inline]
#[no_panic]
pub fn is_water(tile: u8) -> bool {
    WATER_LUT[tile as usize]
}
#[inline]
#[no_panic]
pub fn is_grass(tile: u8) -> bool {
    GRASS_LUT[tile as usize]
}

/// balmung.lua:2936 animtiles — animated tile ranges: `(first_id, count)`.
/// A tile in `[first_id, first_id+count)` cycles through that range over
/// time when drawn (water ripple / lava-ish frames), applied by the
/// `map()` remap callback.
pub const ANIM_TILES: &[(u8, u8)] = &[(14, 2), (30, 2), (46, 2), (137, 4)];

/// `ANIM_TILES` as a 256-entry lookup table, keyed by tile id, computed
/// at compile time: `ANIM_TILE_LUT[tile]` is that tile's index into
/// `ANIM_TILES`, or `0xFF` if the tile isn't animated. `map()`'s
/// per-tile remap check (called for every tile of every `map()` blit,
/// every frame) used to linear-scan the 4-entry `ANIM_TILES` doing a
/// range check per entry for every tile, even the overwhelming majority
/// that aren't animated at all — this turns that into a single array
/// read, same "precompute once instead of every frame" idea as
/// `TILES_UNPACKED`/`palette_rgb444`.
#[no_panic]
const fn build_anim_tile_lut() -> [u8; 256] {
    let mut lut = [0xFFu8; 256];
    let mut group = 0;
    while group < ANIM_TILES.len() {
        let (first, count) = ANIM_TILES[group];
        let mut i = 0;
        while i < count {
            lut[(first + i) as usize] = group as u8;
            i += 1;
        }
        group += 1;
    }
    lut
}
pub static ANIM_TILE_LUT: [u8; 256] = build_anim_tile_lut();

/// Whether bank-0 (background) sprite `id` contains **no** pixel equal
/// to `13` — the hardcoded colorkey `draw_game`'s background `map()`
/// call always uses (matching its `cls(13)` — this table's index is
/// coupled to that specific choice, not a general "is this sprite
/// opaque" property). `cls(13)` used to unconditionally fill the
/// entire visible canvas before every `map()` call so that any
/// colorkey-13 pixel in a tile would reveal the flat background (or a
/// water-shimmer sprite drawn between the two) underneath — but `map()`
/// then *immediately, fully overwrites* every pixel of every tile that
/// doesn't happen to use color 13 at all, making that pixel's `cls`
/// fill pure duplicate work. Measured directly against the real
/// extracted tile data: 214 of 256 tiles (~84%) never use color 13 at
/// all — `draw_game` uses this table to skip clearing those tiles'
/// regions individually instead of blindly clearing the whole canvas,
/// while still correctly clearing the ~16% that actually need it (see
/// `draw_game`'s own doc comment for the full reasoning and why this
/// is provably pixel-identical to the old always-`cls`-first
/// behavior).
#[no_panic]
const fn build_tile_opaque_lut() -> [bool; 256] {
    let mut opaque = [true; 256];
    let mut sprite_id = 0;
    while sprite_id < 256 {
        let mut y = 0;
        while y < 8 {
            let mut x = 0;
            while x < 8 {
                if TILES_UNPACKED[sprite_id * 64 + y * 8 + x] == 13 {
                    opaque[sprite_id] = false;
                }
                x += 1;
            }
            y += 1;
        }
        sprite_id += 1;
    }
    opaque
}
pub static TILE_FULLY_OPAQUE_VS_COLORKEY_13: [bool; 256] = build_tile_opaque_lut();

/// balmung.lua:2553-2554 savedtiles — tile ids whose "collected/defeated"
/// state persists across a save/load (bosses, keys, shards/gems).
/// Checkpoints/gates/breakables are deliberately not in this set — they
/// don't persist (see the port plan's Architecture Mapping notes).
pub const SAVED_TILES: &[u8] = &[195, 200, 201, 157, 158, 159, 171, 172, 173, 174, 175];

/// Every map cell whose tile id is in `SAVED_TILES`, in row-major scan
/// order — generated once by scanning `MAP_DATA` (mirrors
/// `balmung.lua:2823-2830`'s own boot-time scan, which builds `savelocs`
/// the same way, just at runtime; ours is precomputed since the map is
/// static). Index into this array is the bit position used by the save
/// data's persistence bitset — order doesn't need to match the original
/// TIC-80 save format, only be internally consistent, since this is a
/// fresh save format for this port, not a binary-compatible one.
pub const NUM_SAVELOCS: usize = 31;
pub const SAVELOCS: [(u8, u8); NUM_SAVELOCS] = [
    (186, 9),
    (64, 10),
    (199, 10),
    (71, 13),
    (73, 13),
    (148, 18),
    (129, 26),
    (131, 26),
    (85, 30),
    (96, 30),
    (164, 31),
    (135, 37),
    (30, 38),
    (73, 49),
    (148, 53),
    (63, 59),
    (165, 67),
    (66, 73),
    (165, 78),
    (125, 81),
    (88, 84),
    (226, 89),
    (165, 90),
    (11, 92),
    (38, 98),
    (232, 102),
    (193, 104),
    (99, 112),
    (219, 122),
    (212, 124),
    (213, 126),
];

// ── Tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_sizes() {
        assert_eq!(TILES_DATA.len(), 8192);
        assert_eq!(SPRITES_DATA.len(), 8192);
        assert_eq!(MAP_DATA.len(), MAP_W * MAP_H);
    }

    #[test]
    fn mget_bounds() {
        assert_eq!(mget(-1, 0), 0);
        assert_eq!(mget(0, -1), 0);
        assert_eq!(mget(MAP_W as i32, 0), 0);
        assert_eq!(mget(0, MAP_H as i32), 0);
        // Out-of-range past the real map width but within the original
        // Lua scan's bound (up to 249) must still read as 0.
        assert_eq!(mget(249, 0), 0);
    }

    #[test]
    fn sprite_pixel_in_range() {
        for sprite_id in 0..256 {
            for y in 0..8 {
                for x in 0..8 {
                    assert!(sprite_pixel(&TILES_UNPACKED, sprite_id, x, y) < 16);
                    assert!(sprite_pixel(&SPRITES_UNPACKED, sprite_id, x, y) < 16);
                }
            }
        }
    }

    #[test]
    fn membership_luts_match_linear_scan_of_id_lists() {
        // Cross-check every one of the 4 compile-time membership tables
        // against a from-scratch `.contains()` scan of the original id
        // list, for all 256 possible tile ids.
        for tile in 0u16..256 {
            let tile = tile as u8;
            assert_eq!(
                is_solid(tile),
                SOLID.contains(&tile),
                "SOLID mismatch at {tile}"
            );
            assert_eq!(
                is_climb(tile),
                CLIMB.contains(&tile),
                "CLIMB mismatch at {tile}"
            );
            assert_eq!(
                is_water(tile),
                WATER.contains(&tile),
                "WATER mismatch at {tile}"
            );
            assert_eq!(
                is_grass(tile),
                GRASS.contains(&tile),
                "GRASS mismatch at {tile}"
            );
        }
    }

    #[test]
    fn anim_tile_lut_matches_linear_scan_of_anim_tiles() {
        // Cross-check the compile-time LUT against a from-scratch linear
        // scan of `ANIM_TILES` (the same logic `map()` used before this
        // LUT existed) for every possible tile id, not just the animated
        // ones — must agree on both which tiles are animated and which
        // group each resolves to.
        for tile in 0u16..256 {
            let mut expected = None;
            for (group, &(first, count)) in ANIM_TILES.iter().enumerate() {
                let first = first as u16;
                let count = count as u16;
                if tile >= first && tile < first + count {
                    expected = Some(group as u8);
                    break;
                }
            }
            let looked_up = ANIM_TILE_LUT[tile as usize];
            match expected {
                Some(g) => assert_eq!(looked_up, g, "tile {tile} should map to group {g}"),
                None => assert_eq!(looked_up, 0xFF, "tile {tile} should not be animated"),
            }
        }
    }

    #[test]
    fn tile_fully_opaque_lut_matches_fresh_scan_for_color_13() {
        // Cross-check against an independent, from-scratch pixel scan
        // of `TILES_UNPACKED` (not the const-fn logic under test) —
        // for every one of the 256 possible tile ids, not spot checks.
        for sprite_id in 0..256usize {
            let has_13 = (0..64).any(|i| TILES_UNPACKED[sprite_id * 64 + i] == 13);
            assert_eq!(
                TILE_FULLY_OPAQUE_VS_COLORKEY_13[sprite_id], !has_13,
                "sprite {sprite_id}: opaque table disagrees with a fresh pixel scan"
            );
        }
    }

    #[test]
    fn most_real_tiles_are_fully_opaque() {
        // Not a correctness test — a guard against silently losing the
        // whole point of this table if the extracted tile data ever
        // changes: the optimization in `draw_game` only pays off
        // because most tiles never use color 13 at all (measured:
        // 214/256, ~84%, against the real extracted data).
        let opaque_count = TILE_FULLY_OPAQUE_VS_COLORKEY_13
            .iter()
            .filter(|&&o| o)
            .count();
        assert!(
            opaque_count > 128,
            "expected most tiles to be fully opaque, only {opaque_count}/256 are"
        );
    }

    #[test]
    fn unpack_bank_matches_packed_nibbles() {
        // Cross-check the compile-time-unpacked arrays against a plain
        // runtime nibble-decode of the original packed data, for every
        // sprite/pixel in both banks — not just a handful of spot
        // checks. This is the correctness guarantee for the whole
        // perf fix: if `unpack_bank` or the new `sprite_pixel` ever
        // disagree with the packed source data, this catches it.
        fn packed_pixel(bank: &[u8; 8192], sprite_id: usize, x: usize, y: usize) -> u8 {
            let base = sprite_id * 32;
            let pixel_num = y * 8 + x;
            let byte = bank[base + pixel_num / 2];
            if pixel_num % 2 == 0 {
                byte & 0xF
            } else {
                (byte >> 4) & 0xF
            }
        }
        for sprite_id in 0..256 {
            for y in 0..8 {
                for x in 0..8 {
                    assert_eq!(
                        sprite_pixel(&TILES_UNPACKED, sprite_id, x, y),
                        packed_pixel(TILES_DATA, sprite_id, x, y),
                        "tiles bank mismatch at sprite {sprite_id} ({x},{y})"
                    );
                    assert_eq!(
                        sprite_pixel(&SPRITES_UNPACKED, sprite_id, x, y),
                        packed_pixel(SPRITES_DATA, sprite_id, x, y),
                        "sprites bank mismatch at sprite {sprite_id} ({x},{y})"
                    );
                }
            }
        }
    }

    #[test]
    fn palette_matches_cart() {
        // Color 0 is the near-black background; color 15 is the near-white
        // brightest palette entry — sanity-checks the extraction picked up
        // real cartridge data, not zeros or garbage.
        assert_eq!(PALETTE_RGB444.get(0), 0x101);
        assert_eq!(PALETTE_RGB444.get(15), 0xeec);
    }

    #[test]
    fn savelocs_all_match_saved_tiles() {
        for &(x, y) in SAVELOCS.iter() {
            let tile = mget(x as i32, y as i32);
            assert!(
                SAVED_TILES.contains(&tile),
                "saveloc ({x},{y}) has tile {tile}, not in SAVED_TILES"
            );
        }
    }

    #[test]
    fn no_saved_tile_missing_from_savelocs() {
        let mut count = 0;
        for y in 0..MAP_H as i32 {
            for x in 0..MAP_W as i32 {
                if SAVED_TILES.contains(&mget(x, y)) {
                    count += 1;
                }
            }
        }
        assert_eq!(count, NUM_SAVELOCS);
    }
}
