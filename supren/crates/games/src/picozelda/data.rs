/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Static game data — sprite sheet, tilemap, and per-tile flags,
//! extracted from `picozelda.p8.png` (the real PICO-8 cart PNG) by the
//! offline script at
//! `FOSS-games-source/picozelda-master/extract_cart.py`. Embedded at
//! compile time.
//!
//! Palette and system font are **not** duplicated here — reuse
//! `celeste::data::{PALETTE_RGB565, FONT_DATA, font_pixel}` directly,
//! since both are the same PICO-8 built-ins, not game-specific assets.
//!
//! This module's `mget`/`fget` are intentionally separate from (not
//! routed through) `celeste::pico8::Pico8`'s trait methods of the same
//! name — those are hardwired to Celeste 1's own tilemap/flags, per
//! `PICOZELDA_PORT_PLAN.md`'s platform-reuse research. PicoZelda reads
//! its own map/flags through the free functions below and draws tiles
//! via the trait's `spr()`, the same way `celeste2` already does.

// ── Raw binary data (embedded at compile time) ─────────────────────────

/// Full 128×128 sprite sheet, 4-bit packed (2px/byte). Raw cart bytes
/// `0x0000..0x2000` verbatim — **high nibble = left (even-x) pixel, low
/// nibble = right (odd-x) pixel**, matching `celeste::data`/`celeste2::data`/
/// `just_one_boss::data`'s identical convention (all three independently
/// extracted from real `.p8` carts' text `__gfx__` hex section, where the
/// first — leftmost — hex digit of a pair naturally packs into the high
/// nibble). An initial extraction pass here assumed the opposite order
/// from a cursory visual check of the decoded PNG bytes (plausible-looking
/// tile art doesn't actually distinguish the two orderings — a
/// same-byte-pairing diff against the correct order showed 51% of pixels
/// differed, yet both renders looked like coherent sprite sheets at a
/// glance); this was caught and corrected before any drawing code shipped,
/// by deferring to this codebase's own 3-for-3 precedent instead. The raw
/// bytes in `gfx.bin` did not need to change, only this accessor's nibble
/// selection.
pub static GFX_DATA: &[u8; 8192] = include_bytes!("data/gfx.bin");

/// 128×64 tilemap, one byte per tile, row-major. Rows 0-31 are cart
/// bytes `0x2000..0x3000`; rows 32-63 are cart bytes `0x1000..0x2000`
/// (PICO-8's documented map/gfx address-space overlap — this cart
/// genuinely uses both interpretations of that shared range: `spr()`
/// with ids up to 177 (which live there as sprite pixels), and
/// `mget`/`mset` on map rows up to 49 (which live there as map tiles).
/// No `reload()`/bank-swap trick exists in the source, so both
/// readings are simply extracted once, statically).
pub static MAP_DATA: &[u8; 8192] = include_bytes!("data/map.bin");

/// Per-tile flags (`fget`), indexed by sprite id 0..255. Raw cart bytes
/// `0x3000..0x3100` verbatim. Known bits (cross-checked against the
/// Lua source's own semantics, see `PICOZELDA_PORT_PLAN.md`): bit 0 =
/// solid, bit 1 = cuttable grass, bit 2 = water, bit 3 = hazard, bit 6 =
/// interact-trigger (pushable rock / keydoor / NPC), bit 7 = animated
/// hflip.
pub static TILE_FLAGS: &[u8; 256] = include_bytes!("data/tile_flags.bin");

// ── Dimensions ─────────────────────────────────────────────────────────

pub const GFX_W: usize = 128;
pub const GFX_H: usize = 128;
pub const GFX_ROW_BYTES: usize = GFX_W / 2; // 64

pub const MAP_W: usize = 128;
pub const MAP_H: usize = 64;

// ── Pixel / tile accessors ──────────────────────────────────────────────

/// Read a single pixel from the sprite sheet. Returns a color index 0–15.
/// `x` must be in 0..128, `y` in 0..128.
#[inline]
pub fn gfx_pixel(x: usize, y: usize) -> u8 {
    let byte = GFX_DATA[y * GFX_ROW_BYTES + x / 2];
    if x & 1 == 0 { byte >> 4 } else { byte & 0x0F }
}

/// `mget(x, y)` — return the tile sprite index at map cell `(x, y)`.
/// Out-of-bounds reads return 0 (PICO-8's own `mget` behavior).
#[inline]
pub fn mget(x: i32, y: i32) -> i32 {
    if x < 0 || y < 0 || x >= MAP_W as i32 || y >= MAP_H as i32 {
        return 0;
    }
    MAP_DATA[y as usize * MAP_W + x as usize] as i32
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
    fn blob_sizes_match_extracted_cart_sections() {
        assert_eq!(GFX_DATA.len(), 8192);
        assert_eq!(MAP_DATA.len(), 8192);
        assert_eq!(TILE_FLAGS.len(), 256);
    }

    #[test]
    fn gfx_pixel_is_in_bounds_for_the_full_sheet() {
        // Every pixel of the full 128x128 sheet must be readable without
        // panicking (spr ids up to 177 live in the upper half).
        for y in 0..GFX_H {
            for x in 0..GFX_W {
                let c = gfx_pixel(x, y);
                assert!(c <= 15);
            }
        }
    }

    /// Pins the nibble convention against a direct decode of the raw
    /// bytes, matching `celeste::data::gfx_pixel`'s exact shape (high
    /// nibble = even x). This is the fact that was initially gotten
    /// backwards (see `GFX_DATA`'s doc comment) — this test exists so a
    /// future accidental flip back to `byte & 0x0F` for even `x` fails
    /// loudly instead of silently reintroducing the bug.
    #[test]
    fn gfx_pixel_uses_high_nibble_for_even_x() {
        let byte = GFX_DATA[0];
        let expect_even = byte >> 4;
        let expect_odd = byte & 0x0F;
        assert_eq!(gfx_pixel(0, 0), expect_even);
        assert_eq!(gfx_pixel(1, 0), expect_odd);
    }

    /// Tile 21 (a specific hazard/deep-water tile per `movestate`'s own
    /// `fget` checks in the Lua source) must have water (bit 2), hazard
    /// (bit 3), and animated-hflip (bit 7) all set.
    #[test]
    fn tile_21_is_hazard_water_animated() {
        assert!(fget(21, 2), "water bit");
        assert!(fget(21, 3), "hazard bit");
        assert!(fget(21, 7), "animated-hflip bit");
        assert!(!fget(21, 0), "not solid");
    }

    /// Tiles 28/30/31 (liftable rock), 101 (keydoor), and 169 (NPC
    /// trigger) all gate their `interaction()` dispatch on fget bit 6 in
    /// the Lua source.
    #[test]
    fn interact_tiles_have_the_interact_bit_set() {
        for &tile in &[28, 30, 31, 101, 169] {
            assert!(
                fget(tile, 6),
                "tile {tile} should have the interact bit set"
            );
        }
    }

    #[test]
    fn out_of_range_accessors_return_zero_or_false() {
        assert_eq!(mget(-1, 0), 0);
        assert_eq!(mget(0, -1), 0);
        assert_eq!(mget(MAP_W as i32, 0), 0);
        assert_eq!(mget(0, MAP_H as i32), 0);
        assert!(!fget(-1, 0));
        assert!(!fget(256, 0));
        assert_eq!(fget_raw(-1), 0);
        assert_eq!(fget_raw(256), 0);
    }
}
