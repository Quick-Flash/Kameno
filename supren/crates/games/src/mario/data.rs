/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Static cart data for the Mario PICO-8 port.
//!
//! - `GFX_DATA` — sprite sheet extracted from the `__gfx__` section of
//!   `smbp8.p8.png`, 128×128 pixels, 4bpp packed (2px/byte = 8192 bytes).
//! - `DG` — PX9 Huffman-compressed level tile blob (`dg` string in Lua).
//! - `DX` — level offset table (`dx` split-string in Lua), one entry per
//!   level giving the byte offset into `DG` where that level's data starts.
//!
//! GFX extraction: decoded from `smbp8.p8.png` (160×205 RGBA, 2 LSBs/channel,
//! B→G→R→A channel order), then nibble-swapped to high-nibble-left to match
//! the shared `Pico8Screen` renderer convention.  `dg` extracted from the raw
//! binary string literal in `mario.p8`.

/// Sprite sheet — 128×128 pixels, 4bpp packed, 8192 bytes.
/// High nibble = left pixel, low nibble = right pixel (Pico8Screen convention).
/// Extracted from `smbp8.p8.png` by `extract_cart.py`.
pub static GFX_DATA: &[u8; 8192] = include_bytes!("data/gfx.bin");

/// Sprite flags — 256 entries, one flag byte per sprite index.
/// Extracted from `smbp8.p8.png` cart address 0x3000–0x30ff.
pub static SPRITE_FLAGS: &[u8; 256] = include_bytes!("data/sprite_flags.bin");

/// Compressed tile lookup table (`dg` in Lua) — 613 bytes.
/// Binary string extracted verbatim from `mario.p8`.
/// Indexed as `dg[ne*4+4..ne*4+7]` for tile-type `ne`'s map record,
/// and `dg[1..3]` for the header fields `(i0, i1, fa)`.
pub static DG: &[u8; 613] = include_bytes!("data/dg.bin");

/// Pre-decompressed tile lookup map — 109 cols × 14 rows = 1526 bytes.
/// Produced offline by running the PX9 `dh()` decompressor on cart[0x30D5..].
/// Row-major layout: `tile_id = MAP_DATA[row * MAP_COLS + col]`.
/// Used by `mget(col, row)` in `dc()` to resolve tile sprite indices.
pub static MAP_DATA: &[u8; 1526] = include_bytes!("data/map.bin");

/// Number of columns in the pre-decompressed tile map (PX9 header width+1).
pub const MAP_COLS: usize = 109;

/// Number of rows in the pre-decompressed tile map (PX9 header height+1).
pub const MAP_ROWS: usize = 14;

/// Source bytes for building the `el` nibble array at runtime — 4310 bytes.
/// Cart addresses 0x2000–0x30D5 (map rows 0-31 + first 214 sprite-flag bytes).
/// Each byte yields two nibbles: high nibble first, then low nibble.
/// Result: 8620 nibbles; `dc()` indexes them as el[1..=8619] (1-indexed).
pub static EL_SRC: &[u8; 4310] = include_bytes!("data/el_src.bin");

/// Level nibble-offset table (`dx` in Lua) — 44 entries (1-indexed, Lua style).
/// `dx[d]` = start nibble index in `el` for level `d`; `dx[d+1]-1` = end.
/// Entry [0] is a padding zero (Lua tables are 1-indexed).
/// Sentinel entry [44] (= 8619) is the end of the last level's data.
pub static DX: &[u16] = &[
    0,    // [0] padding — Lua is 1-indexed
    1, 245, 619, 865, 1089, 1375, 1825, 2089, 2365, 2661,
    2829, 3103, 3357, 3549, 3949, 4211, 4579, 4769, 5055, 5303,
    5615, 5881, 6109, 6457, 6843, 7169, 7419, 7713, 7735, 7761,
    7793, 7813, 7845, 7877, 7923, 8019, 8127, 8341, 8449, 8453,
    8505, 8551, 8595, 8619,  // [43] sentinel for last level
];
