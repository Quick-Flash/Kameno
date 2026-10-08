/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Static game data — sprite sheet, tile flags, and per-level tile maps.
//!
//! Sprite data comes from the PICO-8 `core.p8` `__gfx__` section.
//! Level tile maps extracted from the packed `celeste2.p8` cartridge
//! via px9 decompression (done offline by a Python script).

// ── Sprite sheet ────────────────────────────────────────────────────────
//
// PICO-8 sprite sheet: 128×64 pixels, 4-bit packed (high nibble = left).
// Sprites are 8×8 px, 16 per row, 8 rows = 128 sprites total.

/// Sprite sheet dimensions.
pub const GFX_W: usize = 128;
pub const GFX_H: usize = 64;
pub const GFX_ROW_BYTES: usize = GFX_W / 2; // 64

pub static GFX_DATA: &[u8; 4096] = include_bytes!("data/gfx.bin");

#[no_panic]
pub fn audio_bank(bank: u8) -> (&'static [u8; 256], &'static [u8; 4352]) {
    const MUSIC: [&[u8; 256]; 9] = [
        include_bytes!("data/music0.bin"),
        include_bytes!("data/music1.bin"),
        include_bytes!("data/music2.bin"),
        include_bytes!("data/music3.bin"),
        include_bytes!("data/music4.bin"),
        include_bytes!("data/music5.bin"),
        include_bytes!("data/music6.bin"),
        include_bytes!("data/music7.bin"),
        include_bytes!("data/music8.bin"),
    ];
    const SFX: [&[u8; 4352]; 9] = [
        include_bytes!("data/sfx0.bin"),
        include_bytes!("data/sfx1.bin"),
        include_bytes!("data/sfx2.bin"),
        include_bytes!("data/sfx3.bin"),
        include_bytes!("data/sfx4.bin"),
        include_bytes!("data/sfx5.bin"),
        include_bytes!("data/sfx6.bin"),
        include_bytes!("data/sfx7.bin"),
        include_bytes!("data/sfx8.bin"),
    ];
    let index = bank.min(8) as usize;
    (MUSIC[index], SFX[index])
}

/// Read a single pixel from the sprite sheet.
/// Returns a 4-bit color index (0–15), or 0 if out of range / no data.
#[inline]
#[no_panic]
pub fn gfx_pixel(x: usize, y: usize) -> u8 {
    if x >= GFX_W || y >= GFX_H {
        return 0;
    }
    let byte = GFX_DATA[y * GFX_ROW_BYTES + x / 2];
    if x & 1 == 0 { byte >> 4 } else { byte & 0x0F }
}

// ── Tile flags ──────────────────────────────────────────────────────────
//
// Per-tile flags, indexed by sprite/tile index (0–127).
// Celeste 2 uses:
//   bit 0: visible (draw this tile)
//   bit 1: solid (blocks movement)
//   bit 7: needs palette swap when drawing

static TILE_FLAGS: &[u8] = include_bytes!("data/tile_flags.bin");

/// Return whether `flag` bit is set on `tile`.
#[inline]
#[no_panic]
pub fn fget(tile: i32, flag: i32) -> bool {
    let idx = tile as usize;
    if idx >= TILE_FLAGS.len() {
        return false;
    }
    (TILE_FLAGS[idx] >> flag as u32) & 1 != 0
}

// ── Level tile maps ─────────────────────────────────────────────────────
//
// Each level has a flat tile array of `width × height` bytes.
// `tile_at(x, y)` reads from the current level's data.
//
// Level dimensions (from gamestate.lua):
//   1: 96×16 = 1536    5: 128×16 = 2048
//   2: 32×32 = 1024    6: 128×16 = 2048
//   3: 128×22 = 2816   7: 128×16 = 2048
//   4: 128×32 = 4096   8: 16×62  = 992
//
// Total: ~16608 bytes across all levels.

/// Maximum tile map size (level 4: 128×32).
pub const MAX_MAP_SIZE: usize = 128 * 32;

static LEVEL_DATA: [&[u8]; 8] = [
    include_bytes!("data/level1.bin"),
    include_bytes!("data/level2.bin"),
    include_bytes!("data/level3.bin"),
    include_bytes!("data/level4.bin"),
    include_bytes!("data/level5.bin"),
    include_bytes!("data/level6.bin"),
    include_bytes!("data/level7.bin"),
    include_bytes!("data/level8.bin"),
];

/// Get the static tile map data for a level (1-indexed).
#[inline]
#[no_panic]
pub fn level_map(level_index: i32) -> &'static [u8] {
    if (1..=8).contains(&level_index) {
        LEVEL_DATA[(level_index - 1) as usize]
    } else {
        &[]
    }
}

/// Get the tile index at position `(x, y)` in the current level.
/// Returns 0 if out of bounds or data not yet loaded.
#[inline]
#[no_panic]
pub fn tile_at(x: i32, y: i32, width: i32, height: i32, map: &[u8]) -> i32 {
    if x < 0 || y < 0 || x >= width || y >= height {
        return 0;
    }
    let idx = (x + y * width) as usize;
    if idx < map.len() { map[idx] as i32 } else { 0 }
}

// ── Palette ─────────────────────────────────────────────────────────────

pub use crate::pico8::data::PALETTE_RGB565;
/// Re-export the standard PICO-8 16-color palette from the shared platform.
use supren_no_panic::no_panic;
