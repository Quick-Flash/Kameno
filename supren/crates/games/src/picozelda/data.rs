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
//! routed through) `crate::pico8::Pico8`'s trait methods of the same
//! name — those are hardwired to Celeste 1's own tilemap/flags, per
//! `PICOZELDA_PORT_PLAN.md`'s platform-reuse research. PicoZelda reads
//! its own map/flags through the free functions below and draws tiles
//! via the trait's `spr()`, the same way `celeste2` already does.

// ── Raw binary data (embedded at compile time) ─────────────────────────

/// Full 128×128 sprite sheet, 4-bit packed (2px/byte). Derived from raw
/// cart bytes `0x0000..0x2000`, but **nibble-swapped from the cart's own
/// packing**: on disk here, **high nibble = left (even-x) pixel, low
/// nibble = right (odd-x) pixel**.
///
/// The raw PNG cart itself packs the *opposite* way (low-nibble-left —
/// confirmed against `picotool`, <https://github.com/dansanderson/picotool>,
/// whose `pico8/gfx/gfx.py` module doc states "the RAM representation
/// uses the most significant nibble for the right pixel of each pixel
/// pair"). But this data is consumed by
/// `crate::pico8::renderer::Pico8Screen`'s `sspr`/`spr`, which is **shared,
/// unmodified** by Celeste/Celeste2/JustOneBoss/PicoZelda and hardcodes
/// high-nibble-left — because those other three games' own `GFX_DATA`
/// came from a `.p8` cart's *text* `__gfx__` hex section, a genuinely
/// different serialization that really is nibble-swapped relative to
/// raw cart memory/PNG bytes. Shipping this data in the raw cart's own
/// (low-nibble-left) order, as an earlier pass here did — reasoning
/// correctly about the *cart's* format but not checking what the
/// *shared renderer* expects — silently swapped every horizontally
/// adjacent pixel pair on screen for every sprite in the game (reported
/// as "the 8x8 texture is shifted 1 to the left and it overflows to the
/// right"). `extract_cart.py` now nibble-swaps during extraction (see
/// its own `main()` comment) specifically so this file matches the
/// renderer, not the cart. Caught by rendering a room through the real
/// `Pico8Screen`/`sspr` path and diffing against an independent
/// from-scratch Python renderer built directly off the (pre-swap) source
/// bytes — visual inspection alone missed it twice (rounds 4 and 6),
/// same lesson as the R/B channel swap and the original nibble-order
/// bug: a wrong byte-packing convention still renders a *plausible*
/// picture at a glance.
///
/// Separately: the PNG channel-to-byte decode itself (in
/// `extract_cart.py`, not this file) also had a real bug fixed in an
/// earlier investigation — an R/B channel swap that corrupted the actual
/// byte *values*, not just their interpretation. `gfx.bin`/`map.bin`/
/// `tile_flags.bin` were all regenerated and verified byte-for-byte
/// identical to `picotool`'s independently-parsed output (before the
/// nibble-swap step above, which is a pure repacking of already-correct
/// byte values, not a re-decode).
use supren_no_panic::no_panic;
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
pub static SFX_DATA: &[u8; 4352] = include_bytes!("data/sfx.bin");

// ── Dimensions ─────────────────────────────────────────────────────────

pub const GFX_W: usize = 128;
pub const GFX_H: usize = 128;
pub const GFX_ROW_BYTES: usize = GFX_W / 2; // 64

pub const MAP_W: usize = 128;
pub const MAP_H: usize = 64;

// ── Pixel / tile accessors ──────────────────────────────────────────────

/// Read a single pixel from the sprite sheet. Returns a color index 0–15.
/// `x` must be in 0..128, `y` in 0..128. Matches `GFX_DATA`'s on-disk
/// convention (high nibble = left/even-x) — see `GFX_DATA`'s own doc
/// comment for why this is the opposite of the raw cart's packing.
#[inline]
#[no_panic]
pub fn gfx_pixel(x: usize, y: usize) -> u8 {
    let byte = GFX_DATA
        .get(y * GFX_ROW_BYTES + x / 2)
        .copied()
        .unwrap_or(0);
    if x & 1 == 0 { byte >> 4 } else { byte & 0x0F }
}

/// `mget(x, y)` — return the tile sprite index at map cell `(x, y)`.
/// Out-of-bounds reads return 0 (PICO-8's own `mget` behavior).
#[inline]
#[no_panic]
pub fn mget(x: i32, y: i32) -> i32 {
    if x < 0 || y < 0 || x >= MAP_W as i32 || y >= MAP_H as i32 {
        return 0;
    }
    MAP_DATA[y as usize * MAP_W + x as usize] as i32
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
    /// bytes, matching `crate::pico8::renderer::Pico8Screen`'s hardcoded
    /// unpacking (high nibble = even x) — the convention `GFX_DATA` is
    /// stored in on disk (post nibble-swap, see its own doc comment),
    /// NOT the raw cart's native packing. This test exists so a future
    /// accidental flip back to `byte & 0x0F` for even `x` fails loudly
    /// instead of silently reintroducing the "shifted texture" bug.
    #[test]
    fn gfx_pixel_uses_high_nibble_for_even_x() {
        // GFX_DATA[11] = 0xba (hi=0xb, lo=0xa) -- a byte with distinct
        // nibbles, so this actually discriminates the two orderings
        // (byte 0 is 0x00, which can't: both nibbles are equal, so a test
        // built from it can't tell low-nibble-left from high-nibble-left
        // apart). Pixel (22,0)/(23,0) is byte index 11 (11 = row*64 +
        // col_pair, row=0, col_pair=11 -> x=22,23).
        assert_eq!(GFX_DATA[11], 0xba);
        assert_eq!(gfx_pixel(22, 0), 0xb, "even x reads the high nibble");
        assert_eq!(gfx_pixel(23, 0), 0xa, "odd x reads the low nibble");
    }

    /// Regression test for a real bug: an earlier extraction pass had
    /// the PNG cart's R/B color channels swapped in
    /// `extract_cart.py`'s decode formula, which corrupted the actual
    /// byte *values* of every extracted section (not just their
    /// interpretation) in a scrambled, non-constant way — some byte
    /// values happened to survive unchanged (when a pixel's R and B
    /// values were equal), others silently became a different tile id
    /// entirely. This produced a map that still *rendered* (so the bug
    /// wasn't a crash or an obviously-blank screen) but was structurally
    /// wrong. Caught by diffing against `picotool`
    /// (<https://github.com/dansanderson/picotool>), an independently-
    /// written PICO-8 cart parser — this pins the starting room's actual
    /// tile ids (map coords x=0..8, y=24..32) against that ground truth.
    #[test]
    fn starting_room_tiles_match_independently_parsed_ground_truth() {
        #[rustfmt::skip]
        const EXPECTED: [[i32; 8]; 8] = [
            [68, 14, 14, 14, 14, 14, 14, 68],
            [71, 14, 14, 64, 44, 14, 14, 68],
            [64, 65, 65, 78, 14, 14, 14, 68],
            [67, 73, 73, 76, 14, 14, 14, 77],
            [67, 14, 14, 14, 14, 14, 14, 72],
            [67, 14, 14, 14, 14, 14, 14, 72],
            [60, 14, 14, 14, 14, 14, 14, 75],
            [25, 25, 25, 25, 25, 25, 25, 25],
        ];
        for (dy, row) in EXPECTED.iter().enumerate() {
            for (dx, &expected) in row.iter().enumerate() {
                let (x, y) = (dx as i32, 24 + dy as i32);
                assert_eq!(mget(x, y), expected, "tile at ({x},{y})");
            }
        }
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
