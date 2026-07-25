/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Static game data — tilemap, tile flags, sprite sheet, font, and
//! PICO-8 palette. Binary blobs were extracted from the ccleste source
//! assets (tilemap.h, gfx.bmp, font.bmp) and are embedded at compile time.

// ── Raw binary data (embedded at compile time) ─────────────────────────

/// 128×64 tilemap — one byte per tile. Row-major, 128 tiles wide.
/// Rooms are 16×16 tiles; room (rx, ry) starts at tile (rx*16, ry*16).
/// Layout: 8 rooms wide × 4 rooms tall = 32 slots (31 levels + title).
pub static TILEMAP_DATA: &[u8; 8192] = include_bytes!("data/tilemap.bin");

/// Per-tile flags, indexed by tile sprite index (0..127).
/// Bit 0 = solid, bit 1 = ice, bit 2 = spike-related, bit 3 = unused,
/// bit 4 = spikes (combined with bit 0 & 1 → value 19 for spike tiles).
pub static TILE_FLAGS: &[u8; 128] = include_bytes!("data/tile_flags.bin");

/// Sprite sheet — 128×64 pixels, 4-bit packed (high nibble = left pixel).
/// 16 sprites per row, each 8×8 px. Sprites 0–127 (8 rows of 16).
pub static GFX_DATA: &[u8; 4096] = include_bytes!("data/gfx.bin");

/// Font bitmap — 128×85 pixels, 1-bit packed (MSB = leftmost pixel).
/// 16 characters per row, each 8×8 px. Indexed by ASCII value.
pub static FONT_DATA: &[u8; 1360] = include_bytes!("data/font.bin");

// ── Dimensions ─────────────────────────────────────────────────────────

pub const GFX_W: usize = 128;
pub const GFX_H: usize = 64;
pub const GFX_ROW_BYTES: usize = GFX_W / 2; // 64

pub const FONT_W: usize = 128;
pub const FONT_H: usize = 85;
pub const FONT_ROW_BYTES: usize = FONT_W / 8; // 16

pub const MAP_W: usize = 128;
pub const MAP_H: usize = 64;

// ── PICO-8 palette (RGB565) ────────────────────────────────────────────

/// PICO-8 16-color palette in RGB565 format. Index matches PICO-8 color
/// number. Computed from the canonical PICO-8 palette RGB888 values.
///
/// ```text
///  0: #000000  black        8: #FF004D  red
///  1: #1D2B53  dark_blue    9: #FFA300  orange
///  2: #7E2553  dark_purple 10: #FFEC27  yellow
///  3: #008751  dark_green  11: #00E436  green
///  4: #AB5236  brown       12: #29ADFF  blue
///  5: #5F574F  dark_grey   13: #83769C  lavender
///  6: #C2C3C7  light_grey  14: #FF77A8  pink
///  7: #FFF1E8  white       15: #FFCCAA  peach
/// ```
pub const PALETTE_RGB565: [u16; 16] = [
    0x0000, // 0  black       (0, 0, 0)
    0x194A, // 1  dark_blue   (29, 43, 83)
    0x792A, // 2  dark_purple (126, 37, 83)
    0x042A, // 3  dark_green  (0, 135, 81)
    0xAA86, // 4  brown       (171, 82, 54)
    0x5AA9, // 5  dark_grey   (95, 87, 79)
    0xC618, // 6  light_grey  (194, 195, 199)
    0xFF9D, // 7  white       (255, 241, 232)
    0xF809, // 8  red         (255, 0, 77)
    0xFD00, // 9  orange      (255, 163, 0)
    0xFF64, // 10 yellow      (255, 236, 39)
    0x0726, // 11 green       (0, 228, 54)
    0x2D7F, // 12 blue        (41, 173, 255)
    0x83B3, // 13 lavender    (131, 118, 156)
    0xFBB5, // 14 pink        (255, 119, 168)
    0xFE75, // 15 peach       (255, 204, 170)
];

/// PICO-8's built-in *secondary/hidden* palette (system palette indices
/// 128-143, accessed via `pal(c0, c1+128, 1)` — the *screen*-palette
/// remap mode, which applies to the whole already-drawn frame rather
/// than remapping at draw time). Used by games for whole-screen dimming
/// effects (e.g. PicoZelda's dungeon `darken()`) without needing 16
/// separate `poke()` calls. Not simple uniform darkening — PICO-8's
/// actual secondary palette is a hand-designed alternate 16-color set,
/// so some entries shift hue as well as brightness. Cross-checked
/// against two independently-sourced references (lospec.com's
/// "PICO-8 Secret Palette" and a Wikimedia Commons palette chart) that
/// agree on all 16 values, since this isn't derivable or documented in
/// PICO-8's own official manual.
pub const PALETTE_RGB565_DARK: [u16; 16] = [
    0x28C2, // 0  (41, 24, 20)    darker black/brown
    0x10E6, // 1  (17, 29, 53)    darker dark_blue
    0x4106, // 2  (66, 33, 54)    darker dark_purple
    0x128B, // 3  (18, 83, 89)    darker dark_green (teal-shifted)
    0x7165, // 4  (116, 47, 41)   darker brown
    0x4987, // 5  (73, 51, 59)    darker dark_grey
    0xA44F, // 6  (162, 136, 121) darker light_grey
    0xF76F, // 7  (243, 239, 125) darker white (yellow-shifted)
    0xB88A, // 8  (190, 18, 80)   darker red
    0xFB64, // 9  (255, 108, 36)  darker orange
    0xAF25, // 10 (168, 231, 46)  darker yellow (green-shifted)
    0x05A8, // 11 (0, 181, 67)    darker green
    0x02D6, // 12 (6, 90, 181)    darker blue
    0x722C, // 13 (117, 70, 101)  darker lavender
    0xFB6B, // 14 (255, 110, 89)  darker pink
    0xFCF0, // 15 (255, 157, 129) darker peach
];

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
pub fn gfx_pixel(x: usize, y: usize) -> u8 {
    let byte = GFX_DATA[y * GFX_ROW_BYTES + x / 2];
    if x & 1 == 0 { byte >> 4 } else { byte & 0x0F }
}

/// Read a single pixel from the font bitmap. Returns `true` if the pixel
/// is foreground (should be drawn). `x` must be in 0..128, `y` in 0..85.
#[inline]
pub fn font_pixel(x: usize, y: usize) -> bool {
    let byte = FONT_DATA[y * FONT_ROW_BYTES + x / 8];
    (byte >> (7 - (x & 7))) & 1 != 0
}

// ── Map / flag accessors ───────────────────────────────────────────────

/// `mget(x, y)` — return the tile sprite index at map cell `(x, y)`.
/// Out-of-bounds reads return 0.
#[inline]
pub fn mget(x: i32, y: i32) -> i32 {
    if x < 0 || y < 0 || x >= MAP_W as i32 || y >= MAP_H as i32 {
        return 0;
    }
    TILEMAP_DATA[y as usize * MAP_W + x as usize] as i32
}

/// `fget(tile, flag)` — return whether bit `flag` is set in the tile's flags.
/// Out-of-range tile indices return `false`.
#[inline]
pub fn fget(tile: i32, flag: i32) -> bool {
    if tile < 0 || tile >= TILE_FLAGS.len() as i32 {
        return false;
    }
    TILE_FLAGS[tile as usize] & (1 << flag) != 0
}

/// `fget_raw(tile)` — return all 8 flag bits for a tile as a raw byte.
/// Out-of-range tile indices return 0.
#[inline]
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
    fn font_data_size() {
        assert_eq!(FONT_DATA.len(), 1360);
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

    #[test]
    fn palette_rgb565_black_and_white() {
        assert_eq!(PALETTE_RGB565[0], 0x0000); // black
        // White should have high bits set
        assert!(PALETTE_RGB565[7] > 0xF000);
    }
}
