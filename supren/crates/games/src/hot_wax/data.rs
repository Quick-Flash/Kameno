/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Cart data extracted from `hot_wax.p8.png` by
//! `FOSS-games-source/todo/hot-wax-master/extract_cart.py`. See that
//! script's doc comment for the recovery story — the `.p8` text file that
//! shipped alongside this cart was not Hot Wax.
//!
//! `MAP_ROM` is the cart's original map memory, rows 0–31 (0x2000–0x2fff),
//!128 bytes/row. Rows 0–3 hold the 32 piece definitions (`init_pieces`);
//! rows 12–31 seed the mutable board `MapRam` at session start — this
//! game keeps its live board in map memory, not a Lua table, so unlike
//! every other PICO-8 port here this data is a RAM *seed*, not a
//! read-only asset.

pub static GFX_DATA: &[u8; 8192] = include_bytes!("data/gfx.bin");
pub static MAP_ROM: &[u8; 4096] = include_bytes!("data/map.bin");
pub static SPRITE_FLAGS: &[u8; 256] = include_bytes!("data/sprite_flags.bin");
pub static SFX_DATA: &[u8; 4352] = include_bytes!("data/sfx.bin");
pub static MUSIC_DATA: &[u8; 256] = include_bytes!("data/music.bin");
