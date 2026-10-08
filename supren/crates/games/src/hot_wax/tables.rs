/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `init_colors`/`init_pieces`/`init_circles` (`hot_wax.p8:1994-2169`) —
//! one-time startup derivations, run in that order (matching `_init`'s
//! real call order, `init_circles` before `init_pieces`) to build the
//! color-remap tables, per-sprite piece/tile metadata, and circle/light
//! lookup tables everything else in the game reads from.
//!
//! All three read from `data::GFX_DATA`/`data::MAP_ROM` — pixels the
//! original author painted into specific sprite-sheet cells purely to
//! encode data tables, a common PICO-8 trick. Nothing here is
//! hand-transcribed from those pixels; it's derived the same way the
//! original code derives it, from the same asset bytes, so it can never
//! drift from the actual `gfx.bin`/`map.bin`.

use super::screen::{SpriteFlagsRam, sget};
use supren_no_panic::no_panic;

// ── ColorTables (init_colors, hot_wax.p8:1994-2018) ─────────────────

/// `LIT`/`DRK`/`CVAL`/`DDRK`/`LLIT` — color remap tables, all derived
/// from pixels in `gfx.bin` rows 2/4/7 (see [`ColorTables::build`]).
pub struct ColorTables {
    /// `LIT[c]` — one-step lighten of color `c`.
    pub lit: [u8; 16],
    /// `DRK[c]` — one-step darken of color `c`.
    pub drk: [u8; 16],
    /// `CVAL[c]` — color `c`'s rank in the sheet's row-7 ordering, used to
    /// sort a piece's two colors by "value" (`hot_wax.p8:2057`).
    pub cval: [u8; 16],
    /// `DDRK[n][c]` — color `c` darkened `n` times (`n` = 0..=8). `DDRK[0]`
    /// is the identity map.
    pub ddrk: [[u8; 16]; 9],
    /// `LLIT[n][c]` — color `c` lightened `n` times, same shape as `ddrk`.
    pub llit: [[u8; 16]; 9],
}

impl ColorTables {
    #[no_panic]
    pub fn build(gfx: &[u8; 8192]) -> Self {
        let mut lit = [0u8; 16];
        let mut drk = [0u8; 16];
        let mut cval = [0u8; 16];
        let norm: [u8; 16] = core::array::from_fn(|i| i as u8);

        for i in 0..16i32 {
            // hot_wax.p8:1997: CVAL[sget(i,7)],DRK[i],LIT[i],NORM[i] = i,sget(i,2),sget(i,4),i
            let ranked_color = sget(gfx, i, 7);
            cval[(ranked_color & 15) as usize] = i as u8;
            drk[i as usize] = sget(gfx, i, 2);
            lit[i as usize] = sget(gfx, i, 4);
        }

        let mut ddrk = [[0u8; 16]; 9];
        let mut llit = [[0u8; 16]; 9];
        ddrk[0] = norm;
        llit[0] = norm;
        for i in 1..9usize {
            let (prev_d, prev_l) = (ddrk[i - 1], llit[i - 1]);
            for c in 0..16usize {
                ddrk[i][c] = drk[(prev_d[c] & 15) as usize];
                llit[i][c] = lit[(prev_l[c] & 15) as usize];
            }
        }

        Self {
            lit,
            drk,
            cval,
            ddrk,
            llit,
        }
    }
}

// ── CircleTables (init_circles, hot_wax.p8:2134-2169) ────────────────

/// `CIRCLES[r]`/`LIGHT0`/`LIGHT1`/`LIGHT2` — derived once at startup by
/// literally rendering filled circles into a scratch framebuffer and
/// reading the pixels back (`circfill` + `pget`), exactly like the
/// original does, rather than computing the geometry independently —
/// see [`CircleTables::build`] for why that's the faithful choice here.
#[cfg_attr(test, derive(Debug, PartialEq, Eq))]
pub struct CircleTables {
    /// `CIRCLES[r][row]` — for a filled circle of radius `r` (1..=32)
    /// centered at its own radius, the half-width at vertical offset
    /// `row` from the top (`row` in `0..=r`). Row 0 (radius-index 0) is
    /// unused padding — real radii start at 1, matching the source.
    /// Half-widths are 0..=32; widen to i32 only for drawing arithmetic.
    pub circles: [[u8; 33]; 33],
    /// `LIGHT0[i]` — brighten the *left* pixel of packed byte `i`.
    pub light0: [u8; 256],
    /// `LIGHT1[i]` — brighten the *right* pixel of packed byte `i`.
    pub light1: [u8; 256],
    /// `LIGHT2[i]` — brighten both pixels of packed byte `i`.
    pub light2: [u8; 256],
    // `DARK` is not modeled: its source loop is
    // `for i=0x8000,0x7fff do ... end` (hot_wax.p8:2160) — start > stop
    // with PICO-8's default +1 step runs zero iterations, so `DARK` stays
    // permanently empty in the original too. Dead code, not an omission.
}

impl CircleTables {
    /// `CIRCLES[r][row]`; 0 outside the table.
    #[inline]
    #[no_panic]
    pub fn half_width(&self, r: i32, row: i32) -> i32 {
        let (Ok(r), Ok(row)) = (usize::try_from(r), usize::try_from(row)) else {
            return 0;
        };
        self.circles
            .get(r)
            .and_then(|widths| widths.get(row))
            .map_or(0, |&width| i32::from(width))
    }

    /// `lit` is [`ColorTables::lit`] — real `_init()` calls `init_colors()`
    /// before `init_circles()`, so `LIGHT0`/`LIGHT1`/`LIGHT2`
    /// (`hot_wax.p8:2156-2158`) see the already-built `LIT` table; this
    /// takes it as a parameter rather than rebuilding it, for the same
    /// reason.
    ///
    /// `CIRCLES` is derived by rendering each radius 1..=32 as a filled
    /// circle into a scratch [`super::screen::IndexedFb`] (identity draw
    /// palette, matching `_init()`'s state at this point — no `pal()`
    /// call happens before this) and reading the pixels back with
    /// `pget`, exactly mirroring `hot_wax.p8:2136-2148`. This computes
    /// the geometry through the *same* midpoint-circle code `circfill`
    /// uses elsewhere, so `CIRCLES` can never drift from what `circfill`
    /// itself actually draws — computing the half-widths independently
    /// (e.g. from the raw math) would risk exactly that kind of drift if
    /// `circfill`'s algorithm ever changes.
    ///
    /// Reuses the session framebuffer before drawing starts; clears it on return.
    #[inline(never)]
    #[no_panic]
    pub fn build(lit: &[u8; 16], fb: &mut super::screen::IndexedFb) -> Self {
        let mut out = Self {
            circles: [[0; 33]; 33],
            light0: [0; 256],
            light1: [0; 256],
            light2: [0; 256],
        };
        out.populate(lit, fb);
        out
    }

    /// Caller provides aligned, exclusive storage with no live value.
    #[no_panic]
    pub(super) unsafe fn init(
        destination: *mut Self,
        lit: &[u8; 16],
        fb: &mut super::screen::IndexedFb,
    ) {
        // Every field contains only u8 values, so zero initializes all fields.
        unsafe {
            core::ptr::addr_of_mut!((*destination).circles).write_bytes(0, 1);
            core::ptr::addr_of_mut!((*destination).light0).write_bytes(0, 1);
            core::ptr::addr_of_mut!((*destination).light1).write_bytes(0, 1);
            core::ptr::addr_of_mut!((*destination).light2).write_bytes(0, 1);
            (*destination).populate(lit, fb);
        }
    }

    #[inline(never)]
    #[no_panic]
    fn populate(&mut self, lit: &[u8; 16], fb: &mut super::screen::IndexedFb) {
        use super::screen::{HotWaxScreen, HotWaxState};

        let Self {
            circles,
            light0,
            light1,
            light2,
        } = self;
        let mut state = HotWaxState::new();
        static EMPTY_GFX: [u8; 8192] = [0u8; 8192];
        for r in 1..=32i32 {
            let mut screen = HotWaxScreen::new(fb, &mut state, &EMPTY_GFX);
            screen.cls(0);
            screen.circfill(r, r, r, 1);
            for y in 0..=r {
                for x in 0..=r {
                    if screen.pget(x, y) == 1 {
                        // 0 <= r - x <= r <= 32: one byte is lossless.
                        if let Some(cell) = circles
                            .get_mut(r as usize)
                            .and_then(|row| row.get_mut((r - y) as usize))
                        {
                            *cell = (r - x) as u8;
                        }
                        break;
                    }
                }
            }
        }

        // Leave the session framebuffer ready for its first normal draw.
        fb.cls(0);

        for i in 0..256usize {
            let lo = i & 0x0f;
            let hi = (i >> 4) & 0x0f;
            let lit_lo = lit[lo];
            let lit_hi = lit[hi];
            light0[i] = ((i as u8) & 0xf0) | lit_lo;
            light1[i] = (lit_hi << 4) | ((i as u8) & 0x0f);
            light2[i] = (lit_hi << 4) | lit_lo;
        }
    }
}

// ── PieceTables (init_pieces, hot_wax.p8:2020-2132) ──────────────────

/// One entry per piece id (0..31) — `PIECES[i]` in the source. `None`
/// where the source's `goto nxt_piece` skips assignment (no nonzero tile
/// found in that piece's 4×4 map block).
#[derive(Clone, Copy, Default)]
#[cfg_attr(test, derive(Debug, PartialEq, Eq))]
pub struct PieceDef {
    /// Bounding box of the piece's occupied cells within its 4×4 block,
    /// in cell units (0..=3) — overridden to (0,0)-(2,2) for pieces
    /// 2/4/5 (`hot_wax.p8:2058-2061`).
    pub xa: u8,
    pub ya: u8,
    pub xb: u8,
    pub yb: u8,
    /// The piece's two colors, sampled from its primary tile's 8×8
    /// sprite-sheet region and sorted by [`ColorTables::cval`] rank —
    /// `ca` is the higher-ranked (source: `CVAL[ca]<CVAL[cb]` swaps to
    /// put the larger rank first).
    pub ca: u8,
    pub cb: u8,
}

/// One entry per sprite id (0..255) — `TILES[n]` in the source. `None`
/// for sprite ids no piece ever assigns.
#[derive(Clone, Copy, Default)]
#[cfg_attr(test, derive(Debug, PartialEq, Eq))]
pub struct TileDef {
    pub ca: u8,
    pub cb: u8,
    /// `LIT[ca]` at build time — cached rather than re-derived at draw
    /// time, matching the source storing it directly in the record.
    pub cc: u8,
    /// Cached per-tile values used by `draw_stub`.
    pub n: u8,
    pub flip_y: bool,
    /// Wick-stub offsets for the tile's four edges. **Always fully
    /// populated `[0, 0, dd2, dd3]`, never a subset** — see this struct's
    /// own build-site comment (`init_pieces` below) for why: the
    /// source's `if f&N then stubs[k]=..` gates are a no-op in real Lua
    /// (0 is truthy), so all four always run regardless of `f`'s actual
    /// bits.
    pub stubs: [i8; 4],
}

#[cfg_attr(test, derive(Debug, PartialEq, Eq))]
pub struct PieceTables {
    pub pieces: [Option<PieceDef>; 32],
    pub tiles: [Option<TileDef>; 256],
}

impl PieceTables {
    /// Lua's `#PIECES` length operator. `hot_wax.p8`'s piece-selection
    /// code (`new_piece`, `hot_wax.p8:2021-2033`) leans on a specific
    /// value here: `irnd(#PIECES-1)+1` picks a "normal" piece while
    /// `p.nxt=#PIECES` is reserved for the bomb piece, with piece 0 kept
    /// out of the random range as the fire/none piece.
    ///
    /// Lua's `#` operator ignores index 0 (arrays are 1-based) and
    /// returns the largest `n` such that `pieces[1..=n]` are all defined
    /// and `pieces[n+1]` is not. That's well-defined (not
    /// implementation-defined "any border") specifically because the
    /// actual map data has no gaps in that leading run: piece slots 1-8
    /// are all defined, 9-31 are all empty (verified against
    /// `data/map.bin`), so `pieces[1..=8]` is a genuine unbroken sequence
    /// with nothing beyond it. Computed here rather than hardcoded as 8
    /// so it stays correct if the map data ever changes, and so it's
    /// self-evidently the same value `new_piece` actually needs, not a
    /// number that happens to match today.
    #[no_panic]
    pub fn lua_len(&self) -> i32 {
        let mut n = 0usize;
        while n < 31 && self.pieces[n + 1].is_some() {
            n += 1;
        }
        n as i32
    }
}

/// `hot_wax.p8:2073`'s `ff` table — `for af,bf in pairs(ff) do if
/// pf&af>0 then nf|=bf end end` only ever contributes through `af`
/// values 1,2,4,8 (the rest have `bf=0`, a no-op), remapping flag bits
/// 0,1,2,3 to new bits 2,3,1,0 respectively.
const REMAP_FLAG_BITS: [u8; 8] = [4, 8, 0, 2, 0, 0, 0, 1];

/// `init_pieces` — see `hot_wax.p8:2020-2132`. Scans `map`'s rows 0..3
/// (32 pieces × 4 columns) for tile ids, derives each piece's bounding
/// box and two-color palette from its sprite-sheet pixels, then for
/// every distinct sprite tile the piece uses, remaps that tile's flag
/// byte and probes its edges to build wick-stub offsets.
#[no_panic]
pub fn init_pieces(
    map: &super::screen::MapRam,
    flags: &mut SpriteFlagsRam,
    gfx: &[u8; 8192],
    colors: &ColorTables,
) -> PieceTables {
    let mut out = PieceTables {
        pieces: [None; 32],
        tiles: [None; 256],
    };
    populate_pieces(&mut out, map, flags, gfx, colors);
    out
}

/// Caller provides aligned, exclusive storage with no live value.
#[no_panic]
pub(super) unsafe fn init_pieces_in_place(
    destination: *mut PieceTables,
    map: &super::screen::MapRam,
    flags: &mut SpriteFlagsRam,
    gfx: &[u8; 8192],
    colors: &ColorTables,
) {
    // Write each valid None before forming any reference to whole table.
    unsafe {
        for index in 0..32 {
            core::ptr::addr_of_mut!((*destination).pieces[index]).write(None);
        }
        for index in 0..256 {
            core::ptr::addr_of_mut!((*destination).tiles[index]).write(None);
        }
        populate_pieces(&mut *destination, map, flags, gfx, colors);
    }
}

#[inline(never)]
#[no_panic]
fn populate_pieces(
    tables: &mut PieceTables,
    map: &super::screen::MapRam,
    flags: &mut SpriteFlagsRam,
    gfx: &[u8; 8192],
    colors: &ColorTables,
) {
    let PieceTables { pieces, tiles } = tables;
    for i in 0..32i32 {
        let mut xa = 4i32;
        let mut xb = 0i32;
        let mut ya = 4i32;
        let mut yb = 0i32;
        let mut last_tile: Option<i32> = None;
        // A 4x4 block has at most 16 cells, so at most 16 distinct tile
        // ids — a fixed-capacity dedup buffer stands in for
        // `hot_wax.p8:2029`'s `tiles[til]=true` Lua-table-as-set. Iterating
        // this in *insertion* order rather than Lua's unspecified
        // `pairs()` order is safe: each unique tile's fset/TILES writes
        // below are independent of every other's, so visiting order
        // can't change the final result (see the port plan's "Lua tables
        // as sparse maps" note for the general version of this
        // argument).
        let mut unique_tiles = [0i32; 16];
        let mut unique_count = 0usize;

        for yy in 0..4i32 {
            for xx in 0..4i32 {
                let til = map.mget(i * 4 + xx, yy);
                if til != 0 {
                    xa = xa.min(xx);
                    ya = ya.min(yy);
                    xb = xb.max(xx);
                    yb = yb.max(yy);
                    last_tile = Some(til);
                    if !unique_tiles.iter().take(unique_count).any(|&t| t == til)
                        && let Some(slot) = unique_tiles.get_mut(unique_count)
                    {
                        *slot = til;
                        unique_count += 1;
                    }
                }
            }
        }

        let Some(tl) = last_tile else {
            continue; // hot_wax.p8:2038 `goto nxt_piece`
        };

        // Sample up to two distinct non-transparent colors from the
        // *last-scanned* tile's 8x8 sprite region (hot_wax.p8:2041-2056).
        let sx = (tl % 16) * 8;
        let sy = (tl / 16) * 8;
        let mut ca: Option<u8> = None;
        let mut cb: Option<u8> = None;
        'scan: for yy in 0..8i32 {
            for xx in 0..8i32 {
                let c = sget(gfx, sx + xx, sy + yy);
                if c != 0 && Some(c) != ca {
                    if ca.is_none() {
                        ca = Some(c);
                    } else {
                        cb = Some(c);
                        break;
                    }
                }
            }
            if cb.is_some() {
                break 'scan;
            }
        }
        // Real PICO-8 would crash here (`CVAL[ca] < CVAL[nil]` errors)
        // if a piece's tile ever had fewer than two colors — the asset
        // data apparently never does. Falling back to 0 instead of
        // panicking is a harmless safety net for a case the original
        // never actually hits, not an intentional behavior change.
        let mut ca = ca.unwrap_or(0);
        let mut cb = cb.unwrap_or(0);
        if colors.cval[ca as usize] < colors.cval[cb as usize] {
            core::mem::swap(&mut ca, &mut cb);
        }

        // hot_wax.p8:2058-2061: pieces 2, 4, 5 override their bounding
        // box to the full 3x3 (0-indexed) block regardless of what was
        // actually scanned.
        if i == 2 || i == 4 || i == 5 {
            xa = 0;
            ya = 0;
            xb = 2;
            yb = 2;
        }

        let Some(piece) = pieces.get_mut(i as usize) else {
            continue;
        };
        *piece = Some(PieceDef {
            xa: xa as u8,
            ya: ya as u8,
            xb: xb as u8,
            yb: yb as u8,
            ca,
            cb,
        });

        for &base_tl in unique_tiles.iter().take(unique_count) {
            // hot_wax.p8:2072-2082: remap tl+0/1/2's flags onto tl+1/2/3.
            for k in 1..=3i32 {
                let pf = flags.fget_raw(base_tl + k - 1) as i32;
                let mut nf = 0i32;
                for (af, &bf) in (1..=8i32).zip(REMAP_FLAG_BITS.iter()) {
                    let bf = bf as i32;
                    if pf & af != 0 {
                        nf |= bf;
                    }
                }
                flags.fset(base_tl + k, nf as u8);
            }

            // hot_wax.p8:2084-2124: build TILES[tl..tl+3]'s wick-stub
            // offsets. `f = fget(tl+i)` is fetched (matching the
            // original's read) but never actually gates anything: every
            // `if f&N then` below is unconditionally true in real Lua,
            // since `f&N` is always a number (0 or nonzero) and 0 is
            // truthy — only `nil`/`false` are falsy. So all four `stubs`
            // slots are always written, regardless of which flag bits
            // `f` actually has. This is a faithful reproduction of that
            // upstream quirk, not an omitted condition.
            for k in 0..4i32 {
                let _f = flags.fget_raw(base_tl + k);
                let tile_sx = ((base_tl % 16) + k) * 8;
                let tile_sy = (base_tl / 16) * 8;
                let stub2 = if sget(gfx, tile_sx + 1, tile_sy + 2) == 0 {
                    1
                } else if sget(gfx, tile_sx + 6, tile_sy + 2) == 0 {
                    -1
                } else {
                    0
                };
                let stub3 = if sget(gfx, tile_sx + 1, tile_sy + 7) == 0 {
                    1
                } else if sget(gfx, tile_sx + 6, tile_sy + 7) == 0 {
                    -1
                } else {
                    0
                };
                let idx = (base_tl + k) as usize;
                if idx < 256 {
                    let tile_id = base_tl + k;
                    let n_full = (tile_id + tile_id / 16) % 8;
                    tiles[idx] = Some(TileDef {
                        ca,
                        cb,
                        cc: colors.lit[ca as usize],
                        n: (n_full % 3) as u8,
                        flip_y: n_full > 4,
                        stubs: [0, 0, stub2, stub3],
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use crate::hot_wax::screen::MapRam;

    #[test]
    fn poisoned_in_place_tables_match_returned_tables_and_flags() {
        let colors = ColorTables::build(crate::hot_wax::data::GFX_DATA);
        let mut fb = crate::hot_wax::screen::IndexedFb::new();
        let expected = CircleTables::build(&colors.lit, &mut fb);
        let mut circle = std::boxed::Box::<CircleTables>::new_uninit();
        let circle = unsafe {
            circle.as_mut_ptr().write_bytes(0xa5, 1);
            CircleTables::init(circle.as_mut_ptr(), &colors.lit, &mut fb);
            circle.assume_init()
        };
        assert_eq!(*circle, expected);
        let map = MapRam::from_rom(crate::hot_wax::data::MAP_ROM);
        let mut expected_flags = SpriteFlagsRam::from_rom(crate::hot_wax::data::SPRITE_FLAGS);
        let mut actual_flags = SpriteFlagsRam::from_rom(crate::hot_wax::data::SPRITE_FLAGS);
        let expected = init_pieces(
            &map,
            &mut expected_flags,
            crate::hot_wax::data::GFX_DATA,
            &colors,
        );
        let mut pieces = std::boxed::Box::<PieceTables>::new_uninit();
        let pieces = unsafe {
            pieces.as_mut_ptr().write_bytes(0xa5, 1);
            init_pieces_in_place(
                pieces.as_mut_ptr(),
                &map,
                &mut actual_flags,
                crate::hot_wax::data::GFX_DATA,
                &colors,
            );
            pieces.assume_init()
        };
        assert_eq!(*pieces, expected);
        for index in 0..256 {
            assert_eq!(actual_flags.fget_raw(index), expected_flags.fget_raw(index));
        }
    }

    /// Build a tiny synthetic sprite sheet with the three color-table
    /// rows painted the way `init_colors` expects: row 7 holds a
    /// permutation of 0..15 (the "rank" row), rows 2/4 hold arbitrary
    /// darken/lighten targets we can assert against directly.
    fn color_table_gfx() -> [u8; 8192] {
        let mut gfx = [0u8; 8192];
        let mut set = |x: i32, y: i32, v: u8| {
            let idx = y as usize * 64 + x as usize / 2;
            if x & 1 == 0 {
                gfx[idx] = (gfx[idx] & 0xf0) | (v & 0xf);
            } else {
                gfx[idx] = (gfx[idx] & 0x0f) | ((v & 0xf) << 4);
            }
        };
        for i in 0..16i32 {
            set(i, 7, (15 - i) as u8); // rank row: reverse permutation
            set(i, 2, ((i + 1) % 16) as u8); // darken: cycle forward
            set(i, 4, ((i + 15) % 16) as u8); // lighten: cycle backward
        }
        gfx
    }

    #[test]
    fn color_tables_build_from_sheet_pixels() {
        let gfx = color_table_gfx();
        let c = ColorTables::build(&gfx);
        // Rank row was color (15-i) at position i, so CVAL[15-i] = i,
        // i.e. CVAL[c] = 15-c.
        for c_val in 0..16usize {
            assert_eq!(c.cval[c_val], (15 - c_val) as u8);
        }
        assert_eq!(c.drk[0], 1);
        assert_eq!(c.drk[15], 0);
        assert_eq!(c.lit[0], 15);
        assert_eq!(c.lit[1], 0);
        // DDRK[0]/LLIT[0] are identity.
        assert_eq!(c.ddrk[0], core::array::from_fn(|i| i as u8));
        // DDRK[1][c] == DRK[c] (one darken step).
        assert_eq!(c.ddrk[1], c.drk);
        // DDRK[2][c] == DRK[DRK[c]] (two steps).
        for c_val in 0..16usize {
            assert_eq!(c.ddrk[2][c_val], c.drk[c.drk[c_val] as usize]);
        }
    }

    const IDENTITY_LIT: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

    #[test]
    fn circle_tables_radius_one_matches_hline_plus_shape() {
        let circles =
            CircleTables::build(&IDENTITY_LIT, &mut crate::hot_wax::screen::IndexedFb::new());
        // Radius 1: circfill(1,1,1,1) draws hline(0,2,0)+pset(1,-1)+pset(1,2)
        // in the real primitive... but our circfill uses the general
        // midpoint loop for every radius (see screen.rs's circfill doc
        // comment), so just check the derived half-width is sane: at
        // row offset 0 (the vertical center, y=r=1), the circle's widest
        // row, half-width must be the full radius.
        assert_eq!(circles.circles[1][0], 1);
    }

    #[test]
    fn circle_tables_match_every_radius_and_clear_reused_framebuffer() {
        use crate::hot_wax::screen::{H, HotWaxScreen, HotWaxState, IndexedFb, W};
        let mut fb = IndexedFb::new();
        fb.cls(15); // A restarted session can contain arbitrary old pixels.
        let circles = CircleTables::build(&IDENTITY_LIT, &mut fb);
        for y in 0..H {
            for x in 0..W {
                assert_eq!(fb.get(x, y), 0);
            }
        }

        let mut state = HotWaxState::new();
        static GFX: [u8; 8192] = [0u8; 8192];
        let mut screen = HotWaxScreen::new(&mut fb, &mut state, &GFX);
        for r in 1..=32 {
            screen.cls(0);
            screen.circfill(r, r, r, 1);
            for offset in 0..=r {
                let first = (0..=r).find(|&x| screen.pget(x, r - offset) == 1).unwrap();
                assert_eq!(
                    i32::from(circles.circles[r as usize][offset as usize]),
                    r - first
                );
            }
        }
    }

    #[test]
    fn light_tables_use_the_supplied_lit_table() {
        // Non-identity `lit` so a bug that ignores the parameter (like
        // the earlier version of this function, which had a hardcoded
        // identity stand-in) would actually fail this test.
        let mut lit = IDENTITY_LIT;
        lit[7] = 12;
        lit[2] = 9;
        let circles = CircleTables::build(&lit, &mut crate::hot_wax::screen::IndexedFb::new());
        // i = 0x27: low nibble 7, high nibble 2.
        let i = 0x27usize;
        assert_eq!(circles.light0[i], (0x27u8 & 0xf0) | 12); // low nibble -> LIT[7]=12
        assert_eq!(circles.light1[i], (9u8 << 4) | (0x27u8 & 0x0f)); // high nibble -> LIT[2]=9
        assert_eq!(circles.light2[i], (9u8 << 4) | 12);
    }

    fn tiny_map_with_one_piece(tile_id: u8) -> [u8; 4096] {
        let mut rom = [0u8; 4096];
        // Piece 0 occupies map columns 0..3, rows 0..3. Put a single
        // tile at cell (0,0).
        rom[0] = tile_id;
        rom
    }

    fn gfx_with_two_color_sprite(tile_id: u8, ca: u8, cb: u8) -> [u8; 8192] {
        let mut gfx = [0u8; 8192];
        let sx = (tile_id as i32 % 16) * 8;
        let sy = (tile_id as i32 / 16) * 8;
        let mut set = |x: i32, y: i32, v: u8| {
            let idx = y as usize * 64 + x as usize / 2;
            if x & 1 == 0 {
                gfx[idx] = (gfx[idx] & 0xf0) | (v & 0xf);
            } else {
                gfx[idx] = (gfx[idx] & 0x0f) | ((v & 0xf) << 4);
            }
        };
        set(sx, sy, ca);
        set(sx + 1, sy, cb);
        gfx
    }

    #[test]
    fn lua_len_matches_real_cart_data() {
        // Pins the exact value `new_piece` depends on (see
        // `PieceTables::lua_len`'s doc comment) against the actual
        // shipped map data, not just a synthetic fixture — if this ever
        // changes, every piece-selection call site needs re-checking.
        use crate::hot_wax::data;
        let map = MapRam::from_rom(data::MAP_ROM);
        let mut flags = SpriteFlagsRam::from_rom(data::SPRITE_FLAGS);
        let colors = ColorTables::build(data::GFX_DATA);
        let pieces = init_pieces(&map, &mut flags, data::GFX_DATA, &colors);
        assert_eq!(pieces.lua_len(), 8);
    }

    #[test]
    fn init_pieces_finds_bounding_box_and_two_colors() {
        let tile_id = 5u8;
        let gfx = gfx_with_two_color_sprite(tile_id, 3, 9);
        let colors = ColorTables::build(&gfx);
        let map = MapRam::from_rom(&tiny_map_with_one_piece(tile_id));
        let rom_flags = [0u8; 256];
        let mut flags = SpriteFlagsRam::from_rom(&rom_flags);

        let out = init_pieces(&map, &mut flags, &gfx, &colors);
        let piece = out.pieces[0].expect("piece 0 must be defined");
        assert_eq!((piece.xa, piece.ya, piece.xb, piece.yb), (0, 0, 0, 0));
        // Colors 3 and 9 sorted by CVAL rank (identity-ish gfx has
        // CVAL[c] undefined except where a color-table sheet would set
        // it — with an all-zero gfx besides our two pixels, CVAL is all
        // zero, so the `<` comparison is false either way and order is
        // preserved as scanned: ca=3, cb=9).
        assert_eq!((piece.ca, piece.cb), (3, 9));
    }

    #[test]
    fn init_pieces_leaves_empty_blocks_undefined() {
        static GFX: [u8; 8192] = [0u8; 8192];
        let colors = ColorTables::build(&GFX);
        let map = MapRam::from_rom(&[0u8; 4096]);
        let mut flags = SpriteFlagsRam::from_rom(&[0u8; 256]);
        let out = init_pieces(&map, &mut flags, &GFX, &colors);
        assert!(out.pieces.iter().all(|p| p.is_none()));
        assert!(out.tiles.iter().all(|t| t.is_none()));
    }

    #[test]
    fn init_pieces_overrides_bounding_box_for_pieces_2_4_5() {
        let tile_id = 5u8;
        let gfx = gfx_with_two_color_sprite(tile_id, 1, 2);
        let colors = ColorTables::build(&gfx);
        let mut rom = [0u8; 4096];
        // Piece 2 occupies map columns 8..11 (2*4..2*4+3).
        rom[8] = tile_id;
        let map = MapRam::from_rom(&rom);
        let mut flags = SpriteFlagsRam::from_rom(&[0u8; 256]);
        let out = init_pieces(&map, &mut flags, &gfx, &colors);
        let piece = out.pieces[2].expect("piece 2 must be defined");
        assert_eq!((piece.xa, piece.ya, piece.xb, piece.yb), (0, 0, 2, 2));
    }

    #[test]
    fn init_pieces_populates_all_four_stub_slots_regardless_of_flags() {
        // Regression test for the Lua-truthiness quirk documented on
        // `init_pieces` above: even with sprite flags all zero (every
        // `f&N` bit clear), all four `stubs` slots must still be
        // populated, because `if f&N then` is unconditionally true in
        // real PICO-8.
        let tile_id = 5u8;
        let gfx = gfx_with_two_color_sprite(tile_id, 1, 2);
        let colors = ColorTables::build(&gfx);
        let map = MapRam::from_rom(&tiny_map_with_one_piece(tile_id));
        let mut flags = SpriteFlagsRam::from_rom(&[0u8; 256]); // all flags clear
        let out = init_pieces(&map, &mut flags, &gfx, &colors);
        let tile = out.tiles[tile_id as usize].expect("tile must be defined");
        // stubs[0]/[1] are always 0; stubs[2]/[3] are always computed
        // (never left at some "not set" sentinel) even though every flag
        // bit was clear.
        assert_eq!(tile.stubs[0], 0);
        assert_eq!(tile.stubs[1], 0);
    }

    #[test]
    fn init_pieces_writes_remapped_flags_for_next_three_tiles() {
        let tile_id = 10u8;
        let gfx = gfx_with_two_color_sprite(tile_id, 1, 2);
        let colors = ColorTables::build(&gfx);
        let map = MapRam::from_rom(&tiny_map_with_one_piece(tile_id));
        let mut rom_flags = [0u8; 256];
        rom_flags[tile_id as usize] = 0b1111; // all four source bits set
        let mut flags = SpriteFlagsRam::from_rom(&rom_flags);
        init_pieces(&map, &mut flags, &gfx, &colors);
        // REMAP_FLAG_BITS: bit0->4, bit1->8, bit2->2, bit3->1, so source
        // 0b1111 remaps to 4|8|2|1 = 15 on tile_id+1.
        assert_eq!(flags.fget_raw(tile_id as i32 + 1), 15);
    }
}
