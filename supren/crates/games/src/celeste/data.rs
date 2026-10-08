/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Celeste's own cart data — tilemap, tile flags, and sprite sheet.
//! Binary blobs were extracted from the ccleste source assets
//! (tilemap.h, gfx.bmp) and are embedded at compile time. The PICO-8
//! *system* font and standard/secondary palettes are shared platform
//! data, not Celeste's own — see `crate::pico8::data`.

// ── Raw binary data (embedded at compile time) ─────────────────────────

/// 128×64 tilemap — one byte per tile. Row-major, 128 tiles wide.
/// Rooms are 16×16 tiles; room (rx, ry) starts at tile (rx*16, ry*16).
/// Layout: 8 rooms wide × 4 rooms tall = 32 slots (31 levels + title).
use supren_no_panic::no_panic;
pub static TILEMAP_DATA: &[u8; 8192] = include_bytes!("data/tilemap.bin");

/// Per-tile flags, indexed by tile sprite index (0..127).
/// Bit 0 = solid, bit 1 = ice, bit 2 = spike-related, bit 3 = unused,
/// bit 4 = spikes (combined with bit 0 & 1 → value 19 for spike tiles).
pub static TILE_FLAGS: &[u8; 128] = include_bytes!("data/tile_flags.bin");

/// Sprite sheet — 128×64 pixels, 4-bit packed (high nibble = left pixel).
/// 16 sprites per row, each 8×8 px. Sprites 0–127 (8 rows of 16).
pub static GFX_DATA: &[u8; 4096] = include_bytes!("data/gfx.bin");
pub static MUSIC_DATA: &[u8; 256] = include_bytes!("data/music.bin");
pub static SFX_DATA: &[u8; 4352] = include_bytes!("data/sfx.bin");

// ── Dimensions ─────────────────────────────────────────────────────────

pub const GFX_W: usize = 128;
pub const GFX_H: usize = 64;
pub const GFX_ROW_BYTES: usize = GFX_W / 2; // 64

pub const MAP_W: usize = 128;
pub const MAP_H: usize = 64;

/// PICO-8 palette in RGB888 (r, g, b) for reference / host-side rendering.
pub const PALETTE_RGB888: [(u8, u8, u8); 16] = [
    (0, 0, 0),
    (29, 43, 83),
    (126, 37, 83),
    (0, 135, 81),
    (171, 82, 54),
    (95, 87, 79),
    (194, 195, 199),
    (255, 241, 232),
    (255, 0, 77),
    (255, 163, 0),
    (255, 236, 39),
    (0, 228, 54),
    (41, 173, 255),
    (131, 118, 156),
    (255, 119, 168),
    (255, 204, 170),
];

// ── Pixel accessors ────────────────────────────────────────────────────

/// Read a single pixel from the sprite sheet. Returns a color index 0–15.
/// `x` must be in 0..128, `y` in 0..64.
#[inline]
#[no_panic]
pub fn gfx_pixel(x: usize, y: usize) -> u8 {
    let byte = GFX_DATA[y * GFX_ROW_BYTES + x / 2];
    if x & 1 == 0 { byte >> 4 } else { byte & 0x0F }
}

// ── Map / flag accessors ───────────────────────────────────────────────

/// `mget(x, y)` — return the tile sprite index at map cell `(x, y)`.
/// Out-of-bounds reads return 0.
#[inline]
#[no_panic]
pub fn mget(x: i32, y: i32) -> i32 {
    if x < 0 || y < 0 || x >= MAP_W as i32 || y >= MAP_H as i32 {
        return 0;
    }
    TILEMAP_DATA[y as usize * MAP_W + x as usize] as i32
}

/// `fget(tile, flag)` — return whether bit `flag` is set in the tile's flags.
/// Out-of-range tile indices return `false`.
#[inline]
#[no_panic]
pub fn fget(tile: i32, flag: i32) -> bool {
    if tile < 0 || tile >= TILE_FLAGS.len() as i32 {
        return false;
    }
    TILE_FLAGS[tile as usize] & (1 << flag) != 0
}

/// `fget_raw(tile)` — return all 8 flag bits for a tile as a raw byte.
/// Out-of-range tile indices return 0.
#[inline]
#[no_panic]
pub fn fget_raw(tile: i32) -> u8 {
    if tile < 0 || tile >= TILE_FLAGS.len() as i32 {
        return 0;
    }
    TILE_FLAGS[tile as usize]
}

// ── Tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tilemap_data_size() {
        assert_eq!(TILEMAP_DATA.len(), 8192);
    }

    #[test]
    fn tile_flags_size() {
        assert_eq!(TILE_FLAGS.len(), 128);
    }

    #[test]
    fn gfx_data_size() {
        assert_eq!(GFX_DATA.len(), 4096);
    }

    #[test]
    fn tilemap_first_bytes() {
        // First 4 bytes should match the C source: 0x23, 0x31, 0x25, 0x25
        assert_eq!(TILEMAP_DATA[0], 0x23);
        assert_eq!(TILEMAP_DATA[1], 0x31);
        assert_eq!(TILEMAP_DATA[2], 0x25);
        assert_eq!(TILEMAP_DATA[3], 0x25);
    }

    #[test]
    fn tile_flags_known_values() {
        // Row 0: all zeros
        assert_eq!(TILE_FLAGS[0], 0);
        // Tile 16 (0x10) = spike flag 2 = 4
        assert_eq!(TILE_FLAGS[16], 4);
        // Tile 17 (0x11) has value 2
        assert_eq!(TILE_FLAGS[17], 2);
        // Tile 32 (row 2 start) = 3 (solid + ice)
        assert_eq!(TILE_FLAGS[32], 3);
    }

    #[test]
    fn fget_solid_check() {
        // Tile 32 has flags = 3 → bit 0 (solid) set
        assert!(fget(32, 0));
        // Tile 32 has flags = 3 → bit 1 (ice) set
        assert!(fget(32, 1));
        // Tile 0 has flags = 0 → nothing set
        assert!(!fget(0, 0));
        // Out of range
        assert!(!fget(-1, 0));
        assert!(!fget(200, 0));
    }

    #[test]
    fn mget_bounds() {
        // Valid read
        assert_eq!(mget(0, 0), 0x23);
        // Out of bounds
        assert_eq!(mget(-1, 0), 0);
        assert_eq!(mget(0, -1), 0);
        assert_eq!(mget(128, 0), 0);
        assert_eq!(mget(0, 64), 0);
    }

    #[test]
    fn gfx_pixel_range() {
        // Every pixel should be 0..15
        for y in 0..GFX_H {
            for x in 0..GFX_W {
                assert!(gfx_pixel(x, y) < 16);
            }
        }
    }

    #[test]
    fn tilemap_no_sprites_above_127() {
        // Sprites >= 128 would access y >= 64 in gfx_pixel → out of bounds.
        // GFX_DATA only covers sprites 0–127 (8 rows of 16, 128×64 px).
        let max = TILEMAP_DATA.iter().copied().max().unwrap_or(0);
        assert!(max < 128, "Tilemap has tile value {max} >= 128");
    }
}
