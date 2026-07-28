/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Level tile decoder — faithful port of `dc()` from the mario PICO-8 source.
//!
//! ## What `dc()` does
//!
//! `dc(d, t)` decodes one level's tile layout into `nq[layer][col]`:
//! - Reads a header (world `w`, `tb`, end-frame `ef`) from the `el` nibble
//!   stream at the offset given by `dx[d]`.
//! - Iterates compressed tile records until `dx[d+1]-1`.
//! - Each record describes a rectangular block of tiles sourced from the
//!   pre-decompressed `MAP_DATA` and written to a range of `nq` cells.
//!
//! ## Simplification vs. the Lua source
//!
//! The Lua source contains a general 6-parameter tile-sampling engine
//! (variables eq,ez,db,dj,dv,dm) guarded by an opaque string-table lookup.
//! Analysis of the string `",,,,,,,,_,,,,_,,,"` shows that every possible
//! `fi` value resolves to either `""` or `"_"`, causing every parameter to
//! select `table[0]` or `table[95]` — both out-of-bounds, both nil in
//! PICO-8 Lua (treated as 0).  With all six params zero, `dv = dm = 0` and
//! PICO-8's `x % 0 = 0` rule makes the coordinate expression collapse to
//! the simple rectangular copy: `mget(r + col_t, l + row_n)`.
//! One exception: when `fi == 8 || fi == 12`, 13 nibbles are consumed from
//! `el` as a side effect of evaluating `n(13)` (whose result is discarded).
//!
//! The `dh()` Huffman step is skipped: the tile map is pre-decompressed
//! offline by `decomp_map.py` and stored in `data::MAP_DATA`.

use super::{NQ_COLS, NQ_LAYERS, data};
use super::spawn::{SpawnEntry, SpawnQueue};

// ── Tile-type remap table for ne >= 128 ──────────────────────────────────
// split"21,45,83,9,24,25,28,15" — 1-indexed Lua table.
// Index 0 = unused padding; indices 1-8 map ne//16-7 → actual tile type.
const NE_REMAP: [u8; 9] = [0, 21, 45, 83, 9, 24, 25, 28, 15];

// ── Public API ────────────────────────────────────────────────────────────

/// Output of one `dc()` call — values that update global game state.
pub struct DcOutput {
    /// `w` in Lua — world index read from the level header nibbles.
    pub w: i32,
    /// `tb` in Lua — second header nibble.
    pub tb: i32,
    /// `ef` in Lua — end-frame: `n(2)*16+16`.
    pub ef: i32,
}

/// Build the `el` nibble array from `EL_SRC` bytes.
///
/// Mirrors the Lua `_init()` loop:
/// ```text
/// for n=8192,12501 do add(el,@n\16) add(el,@n%16) end
/// ```
/// The result is placed at `el[1..=8619]`; `el[0]` stays 0 (Lua is 1-indexed).
pub fn build_el(src: &[u8; 4310], el: &mut [u8; 8620]) {
    el[0] = 0;
    for (i, &byte) in src.iter().enumerate() {
        let hi = 2 * i + 1;
        let lo = 2 * i + 2;
        el[hi] = byte >> 4;
        // lo = 8620 on the last iteration (i=4309) — out of bounds, skip.
        if lo < 8620 {
            el[lo] = byte & 0xF;
        }
    }
}

/// Port of `dc(d, t)` — decode level `d` (1-indexed) into `nq`.
///
/// # Arguments
/// * `level`       — Lua's `d`: 1-based level index into `DX`.
/// * `tile_param`  — Lua's `t`: 0 = single pass; 8 = 9 repetitions (world tiles).
/// * `el`          — nibble array built by `build_el()`.
/// * `nq`          — tile cache to write into.
/// * `spawn_queue` — receives `ie()` spawn entries for entities in the level.
/// * `np`          — Luigi mode flag (shifts entnum +20 for the first 4 slots).
///
/// Returns the global state updated by reading the level header.
pub fn decode_level(
    level: usize,
    tile_param: usize,
    el: &[u8; 8620],
    nq: &mut [[u8; NQ_COLS]; NQ_LAYERS],
    spawn_queue: &mut SpawnQueue,
    np: bool,
) -> DcOutput {
    // Clear nq when tile_param > 0 (mirrors `if t>0 do for n=0,13 do nq[n]={} end end`).
    if tile_param > 0 {
        for layer in nq.iter_mut() {
            layer.fill(0);
        }
    }

    // Column-phase accumulator (dp) — reset each dc() call.
    let mut dp: i32 = 0;

    // Nibble cursor (e) — 1-indexed matching Lua; DX is padded at [0].
    let mut e = data::DX[level] as usize;

    // Helper: read k nibbles big-endian from el (1-indexed), advance e.
    // Mirrors `local function n(k) local d=0 for t=1,k do d+=el[e]<<4*(k-t) e+=1 end return d end`
    macro_rules! read_nibs {
        ($k:expr, $e:expr) => {{
            let mut acc: u32 = 0;
            for t in 1..=($k as u32) {
                if $e < 8620 {
                    acc |= (el[$e] as u32) << (4 * ($k as u32 - t));
                    $e += 1;
                }
            }
            acc
        }};
    }

    // Read level header: w, tb, ef.
    let w = read_nibs!(1, e) as i32;
    let tb = read_nibs!(1, e) as i32;
    let ef = read_nibs!(2, e) as i32 * 16 + 16;

    // End sentinel: dx[d+1]-1 (Lua; same in Rust since DX uses same values).
    let end = data::DX[level + 1] as usize - 1;

    while e < end {
        // Read tile type (2 nibbles, 0–255).
        let mut ne = read_nibs!(2, e) as usize;
        let col_off_nibs: u32;
        let ns: u32;

        if ne >= 128 {
            // Packed high-byte format: low nibble = column offset, next nibble = layer.
            col_off_nibs = (ne & 0xF) as u32;
            let ns_raw = read_nibs!(1, e);
            // Remap ne: split"21,45,83,9,24,25,28,15"[ne\16-7]
            let remap_idx = ne / 16 - 7; // 1..=8
            ne = NE_REMAP[remap_idx] as usize;
            ns = ns_raw;
        } else {
            col_off_nibs = read_nibs!(1, e);
            ns = read_nibs!(1, e);
        }

        // Extended column-phase: if ns>12, accumulate dp and re-read ns.
        let ns = if ns > 12 {
            dp += ns as i32 - 12;
            read_nibs!(1, e)
        } else {
            ns
        };

        // Final column offset (nibble units).
        let e4 = (col_off_nibs as i32 + dp * 16) as usize;

        // Read 4-byte tile record from DG at ne*4+4 (1-indexed) → ne*4+3 (0-indexed).
        let dg_base = ne * 4 + 3;
        let r = data::DG[dg_base] as usize;     // map col base
        let l = data::DG[dg_base + 1] as usize; // map row base
        let dg_e = data::DG[dg_base + 2];       // packed tile dimensions
        let dg_d = data::DG[dg_base + 3];       // flags byte

        // Decode tile width/height base (tw, th) and flags index (fi).
        // `local e,d,i=e\16+1,e%16+1,d\16`
        let tw = (dg_e / 16 + 1) as usize;  // tile template width
        let th = (dg_e % 16 + 1) as usize;  // tile template height
        let fi = (dg_d / 16) as usize;      // flags index (0–15)

        // Side effect: when fi==8 or fi==12, the encoding consumes 13 extra nibbles
        // (from evaluating `n(95\7)=n(13)` as part of the 6-param lookup, whose
        // result is discarded because table[95]=nil in PICO-8 Lua).
        // We advance e directly to avoid a u32 shift-by-48 overflow.
        if fi == 8 || fi == 12 {
            e = e.saturating_add(13).min(8620);
        }

        // Tile sprite-index offset `o`: only non-zero for ne 65–74.
        // `if ne>=65 and ne<=74 do o=(ne-64)/16 end`
        // In fixed-point PICO-8, (ne-64)/16 is fractional (e.g. 0.0625 for ne=65).
        // When cast to u8 it becomes 0, so o effectively doesn't change tile IDs.
        let o: u8 = 0;

        // ne >= 75 and ne <= 122: ie() — entity spawn.
        // Port of `function ie()`: push a SpawnEntry into ej.
        // x = e4*8, y = ns*8, entnum = ne-74 (adjusted by +20 if np and n<4).
        if (75..=122).contains(&ne) {
            let mut entnum = (ne - 74) as u8;
            if np && entnum < 4 {
                entnum += 20;
            }
            spawn_queue.push(SpawnEntry {
                entnum,
                x: (e4 as f32) * 8.0,
                y: (ns as f32) * 8.0,
                ents: 0,
                xv: 0.0,
                yv: 0.0,
            });
        }

        // ── Rectangular tile copy ─────────────────────────────────────────
        // With all 6 params = 0 the general formula simplifies to:
        //   for mid_t in 0..tw:  for inner_n in 0..th:
        //     tile = mget(r + mid_t, l + inner_n)
        //     if fget(tile) < 128 and ns+inner_n < NQ_LAYERS:
        //       nq[ns+inner_n][e4 + mid_t + outer_n*48] = tile + o
        for outer_n in 0..=tile_param {
            let col_base = e4 + outer_n * 48;
            for mid_t in 0..tw {
                let map_col = r + mid_t;
                for inner_n in 0..th {
                    let map_row = l + inner_n;
                    let tile = mget(map_col, map_row);
                    let layer = ns as usize + inner_n;
                    let col = col_base + mid_t;
                    if fget(tile) < 128 && layer < NQ_LAYERS && col < NQ_COLS {
                        nq[layer][col] = tile.wrapping_add(o);
                    }
                }
            }
        }
    }

    DcOutput { w, tb, ef }
}

// ── Map helpers ───────────────────────────────────────────────────────────

/// `mget(col, row)` — read tile ID from the pre-decompressed map.
#[inline]
fn mget(col: usize, row: usize) -> u8 {
    if row >= data::MAP_ROWS || col >= data::MAP_COLS {
        return 0;
    }
    data::MAP_DATA[row * data::MAP_COLS + col]
}

/// `fget(tile)` — read sprite flag byte for tile sprite index.
#[inline]
fn fget(tile: u8) -> u8 {
    data::SPRITE_FLAGS[tile as usize]
}

// ── Tests ─────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_el_basic() {
        let src = [0xABu8; 4310];
        let mut el = [0u8; 8620];
        build_el(&src, &mut el);
        assert_eq!(el[0], 0, "el[0] must remain zero (Lua padding)");
        assert_eq!(el[1], 0xA, "el[1] = high nibble of src[0]");
        assert_eq!(el[2], 0xB, "el[2] = low nibble of src[0]");
        // el[8619] is the HIGH nibble of src[4309] (lo nibble would be el[8620], out of bounds).
        assert_eq!(el[8619], 0xA, "el[8619] = high nibble of last src byte");
    }

    #[test]
    fn mget_out_of_bounds_returns_zero() {
        assert_eq!(mget(data::MAP_COLS, 0), 0);
        assert_eq!(mget(0, data::MAP_ROWS), 0);
    }

    #[test]
    fn decode_level_1_runs_without_panic() {
        let mut el = [0u8; 8620];
        build_el(data::EL_SRC, &mut el);
        let mut nq = [[0u8; NQ_COLS]; NQ_LAYERS];
        let mut ej = SpawnQueue::new();
        let out = decode_level(1, 0, &el, &mut nq, &mut ej, false);
        // Level 1 header should decode world 1.
        assert_eq!(out.w, 1, "level 1 world should be 1");
    }

    #[test]
    fn decode_level_1_populates_nq() {
        let mut el = [0u8; 8620];
        build_el(data::EL_SRC, &mut el);
        let mut nq = [[0u8; NQ_COLS]; NQ_LAYERS];
        let mut ej = SpawnQueue::new();
        decode_level(1, 0, &el, &mut nq, &mut ej, false);
        let nonzero = nq.iter().flatten().filter(|&&x| x != 0).count();
        assert!(nonzero > 0, "level 1 should have some non-zero tiles, got 0");
    }

    #[test]
    fn decode_level_1_populates_spawn_queue() {
        let mut el = [0u8; 8620];
        build_el(data::EL_SRC, &mut el);
        let mut nq = [[0u8; NQ_COLS]; NQ_LAYERS];
        let mut ej = SpawnQueue::new();
        decode_level(1, 0, &el, &mut nq, &mut ej, false);
        assert!(ej.len > 0, "level 1 should produce spawn queue entries");
    }
}
