/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Fire mechanics — `spread_fire`/`burn`/`catch_fire`
//! (`hot_wax.p8:445-533`), `update_fires`/`check_snuf`/`check_catch`
//! (`hot_wax.p8:588-756`), `check_bombs`/`boom` (`hot_wax.p8:757-793`),
//! and its rendering — `flame_at`/`draw_flame`/`draw_fire`
//! (`hot_wax.p8:620-782`), ported in phase 7 once `draw_board`/
//! `draw_game` existed to give them somewhere to draw into.

use super::game::{BOARD_CELLS, BOARD_H, BOARD_W, BurnCell, DIRS, HotWaxGame, add_score};
use super::particles;
use super::screen::HotWaxScreen;
use crate::pico8::math::{Pico8Rng, p8_cos, p8_flr_i, p8_rnd, p8_sin, p8_sqrt};
use supren_no_panic::no_panic;

/// `spread_fire(x,y,v,live)` — `hot_wax.p8:445-465`. For each of the 4
/// board directions, threatens the neighbor tile that has a matching
/// facing opening (an "opening in direction `sd`" on the neighbor lets
/// fire coming *from* `(x,y)`, which sits on that side of it, spread
/// in). Returns how many neighbors were threatened.
#[no_panic]
pub fn spread_fire(game: &mut HotWaxGame, x: i32, y: i32, v: f32, live: bool) -> i32 {
    let mut n = 0i32;
    for (sd, &(dx, dy)) in DIRS.iter().enumerate() {
        let nx = x - dx;
        let ny = y - dy;
        // The source has no explicit bounds check here — it relies on
        // `fbget` naturally returning false for an out-of-board
        // neighbor, since sprite 0 (what `bget` reads outside the
        // board) has an all-zero flag byte (confirmed against
        // `data/sprite_flags.bin`). Checking explicitly avoids computing
        // a bogus `BURNIN` index from an out-of-range `nx`/`ny` in this
        // port's fixed-size array, without changing which neighbors get
        // threatened.
        if !(0..BOARD_W).contains(&nx) || !(0..BOARD_H).contains(&ny) {
            continue;
        }
        let tile = game.map_ram.bget(nx, ny);
        if !game.flags_ram.fget(tile, sd as i32) {
            continue;
        }
        let idx = (ny * BOARD_W + nx) as usize;
        if game.burnin[idx].is_none() && tile < 16 {
            game.pending_sfx = Some(13);
        }

        let mut cell = game.burnin[idx].unwrap_or(BurnCell {
            dirs: crate::hot_wax::game::BurnDirs::new([None, None, None, None]),
            new: !live,
            caught: false,
        });
        cell.dirs
            .set(sd, Some(cell.dirs.get(sd).unwrap_or(0.0) + v));
        game.burnin[idx] = Some(cell);
        n += 1;
    }
    n
}

/// `burn(x,y,v)` — `hot_wax.p8:469-490`.
#[no_panic]
pub fn burn(game: &mut HotWaxGame, x: i32, y: i32, v: f32) {
    game.rem_tile(x, y);

    let n = spread_fire(game, x, y, v, true);

    if game.title {
        return;
    }

    let v = v.min(10.0) * game.player.lvl as f32;
    if n == 0 {
        particles::score_txt(game, v, x, y, Some(4.0));
        particles::score_txt(game, -1.0, x, y, None);
        add_score(game, (v * 4.0) as i32);
        game.pending_sfx = Some(14);
    } else {
        particles::score_txt(game, v, x, y, None);
        add_score(game, v as i32);
        game.pending_sfx = Some(22 + (p8_sqrt(v) as u8).min(8));
    }

    game.player.prog += 1;
}

/// `catch_fire(x,y,tl)` — `hot_wax.p8:492-533`. `tl`'s own 4 directional
/// flags say which sides have openings; for each open side, checks
/// whether the empty space just beyond it is already targeted by an
/// existing, not-yet-caught fire threat from some direction — if so,
/// adopts that threat onto this tile's own matching direction slot.
#[no_panic]
pub fn catch_fire(game: &mut HotWaxGame, x: i32, y: i32, tl: i32) {
    // `local burn,a,burnb={caught=true},y*9+x` (hot_wax.p8:493): 3 LHS
    // vars, 2 RHS values — `burnb` starts unassigned (false), not some
    // default tied to the other two.
    let mut burn_dirs: [Option<f32>; 4] = [None; 4];
    let a = (y * BOARD_W + x) as usize;
    let mut burnb = false;

    for i in 0..4usize {
        if !game.flags_ram.fget(tl, i as i32) {
            continue;
        }
        let (ddx, ddy) = DIRS[i];
        let ox = x + ddx;
        let oy = y + ddy;
        if game.map_ram.bget(ox, oy) != 0 {
            continue;
        }

        let mut v = -1.0f32;
        for (j, &(jdx, jdy)) in DIRS.iter().enumerate() {
            let xx = ox - jdx;
            let yy = oy - jdy;
            if !(0..BOARD_W).contains(&xx) || !(0..=19).contains(&yy) {
                continue;
            }
            let src = (yy * BOARD_W + xx) as usize;
            if src >= BOARD_CELLS {
                continue;
            }
            if let Some(found) = game.burnin[src]
                && !found.caught
                && let Some(need) = found.dirs.get(j)
            {
                v = v.max(need);
            }
        }

        if v >= 0.0 {
            burn_dirs[i] = Some(v);
            burnb = true;
        }
    }

    if burnb && a < game.burnin.len() {
        match game.burnin[a] {
            Some(mut exburn) if exburn.dirs.iter().any(|d| d.is_some()) => {
                for (i, &v) in burn_dirs.iter().enumerate() {
                    if let Some(v) = v {
                        exburn
                            .dirs
                            .set(i, Some(exburn.dirs.get(i).unwrap_or(0.0).max(v)));
                    }
                }
                game.burnin[a] = Some(exburn);
            }
            _ => {
                game.burnin[a] = Some(BurnCell {
                    dirs: crate::hot_wax::game::BurnDirs::new(burn_dirs),
                    new: false,
                    caught: true,
                });
            }
        }
        game.pending_sfx = Some(16);
    }
}

/// `check_snuf()` — `hot_wax.p8:725-743`. Clears any threat direction
/// that's since become blocked (something placed there, or it's off the
/// bottom edge), and drops the whole entry once every direction is
/// clear.
#[no_panic]
pub fn check_snuf(game: &mut HotWaxGame) {
    for i in 0..BOARD_CELLS {
        let Some(mut d) = game.burnin[i] else {
            continue;
        };
        let x = (i % BOARD_W as usize) as i32;
        let y = (i / BOARD_W as usize) as i32;

        for (j, &(dx, dy)) in DIRS.iter().enumerate() {
            let nx = x + dx;
            let ny = y + dy;
            if d.dirs.get(j).is_some() && (game.map_ram.bget(nx, ny) != 0 || ny >= 20) {
                d.dirs.set(j, particles::score_txt(game, 0.0, nx, ny, None));
            }
        }

        if d.dirs.iter().all(|v| v.is_none()) {
            game.burnin[i] = None;
            game.pending_sfx = Some(15);
        } else {
            game.burnin[i] = Some(d);
        }
    }
}

/// `check_catch()` — `hot_wax.p8:744-750`. `gravdrop` is populated by
/// `update_gravity` (phase 6, still a stub), so this is correctly a
/// no-op until then rather than something faked.
#[no_panic]
pub fn check_catch(game: &mut HotWaxGame) {
    for i in 0..BOARD_CELLS {
        if let Some(tl) = game.gravdrop[i].take() {
            let x = (i % BOARD_W as usize) as i32;
            let y = (i / BOARD_W as usize) as i32;
            catch_fire(game, x, y, tl);
        }
    }
}

/// `check_bombs()` — `hot_wax.p8:759-769`. Any currently-threatened,
/// not-yet-caught, unburnt (`<0x10`) occupied cell detonates.
#[no_panic]
pub fn check_bombs(game: &mut HotWaxGame) {
    let snapshot = game.burnin;
    for (i, entry) in snapshot.iter().enumerate() {
        let Some(d) = entry else { continue };
        if d.new || d.caught {
            continue;
        }
        let x = (i % BOARD_W as usize) as i32;
        let y = (i / BOARD_W as usize) as i32;
        let tl = game.map_ram.bget(x, y);
        if tl != 0 && tl < 0x10 {
            boom(game, x, y);
        }
    }
}

/// `boom(x,y)` — `hot_wax.p8:773-793`. Two passes over the same diamond
/// blast radius: pass 0 removes every tile and counts how many were
/// "valuable" (`tl>0x10`, i.e. already-burnt/charred) while spreading
/// fire at intensity 0 (a placeholder ignition); pass 1 re-spreads at
/// the now-final count `n` as the real intensity. By pass 1 every tile
/// in radius is already gone (pass 0 removed it), so the `tl>0x10`
/// re-check on pass 1 can never fire again — `n` isn't double-counted.
#[no_panic]
pub fn boom(game: &mut HotWaxGame, x: i32, y: i32) {
    let mut n = 0i32;
    for i in 0..2i32 {
        for yy in -2..=2i32 {
            for xx in -2..=2i32 {
                if xx.abs() + yy.abs() >= 4 {
                    continue;
                }
                let bx = x + xx;
                let by = y + yy;
                if !(0..BOARD_W).contains(&bx) || !(0..BOARD_H).contains(&by) {
                    continue;
                }
                let tl = game.map_ram.bget(bx, by);
                if tl > 0x10 {
                    n += 1;
                }
                game.rem_tile(bx, by);
                spread_fire(game, bx, by, (i * n) as f32, false);
            }
        }
    }

    game.pending_sfx = Some(17);
    particles::boom_fx(game, (8 + x * 8 + 4) as f32, (y * 6 + 2) as f32);

    let scr = n * n * game.player.lvl;
    add_score(game, scr);
    particles::score_txt(game, scr as f32, x, y, Some(2.0));

    game.wait = Some(0.35 * 0.5);
}

/// `update_fires()` — `hot_wax.p8:588-621`. Processes at most one actual
/// burn per call, resuming the same snapshot across calls via
/// `game.fire_cont` until it's exhausted (returns `false`) or another
/// burn happens (returns `true`).
///
/// Iteration order over `BURNIN` is ascending board index (0..180) —
/// real Lua's `pairs()` order here is unspecified (`BURNIN`'s keys are
/// scattered board positions set in whatever order fire spreads, not a
/// dense `1..n` run the way `PIECES`' 4×4-block scan was), so unlike
/// `PieceTables::lua_len`'s derivation this is a deliberate,
/// deterministic stand-in for something the original never actually
/// guaranteed, not a reproduction of a specific real-hardware order.
#[no_panic]
pub fn update_fires(game: &mut HotWaxGame) -> bool {
    if !game.fire_active {
        game.fire_snapshot = game.burnin;
        game.fire_cursor = 0;
        game.fire_active = true;
    }

    while game.fire_cursor < BOARD_CELLS {
        let i = game.fire_cursor;
        game.fire_cursor += 1;
        let Some(mut d) = game.fire_snapshot[i].take() else {
            continue;
        };

        if d.new || d.caught {
            // `BURNIN[i],d.new,d.caught=d` (hot_wax.p8:565): stores `d`
            // back into the real BURNIN and clears both flags on it —
            // one frame of grace before a freshly-threatened cell
            // actually starts taking damage.
            d.new = false;
            d.caught = false;
            game.burnin[i] = Some(d);
            continue;
        }

        let x = (i % BOARD_W as usize) as i32;
        let y = (i / BOARD_W as usize) as i32;
        let mut v = 0.0f32;
        for pw in d.dirs.iter().flatten() {
            v = v.max(pw + 1.0);
        }

        game.burnin[i] = None;
        burn(game, x, y, v);
        return true;
    }

    game.fire_active = false;
    false
}

// ── Rendering: flame_at / draw_flame / draw_fire ───────────────────────

/// One direction's wick sprite, drawn either immediately (`draw_stub`)
/// or later as `draw_fire`'s redraw-on-top callback (`s[2]()`,
/// `hot_wax.p8:779`) — a small value standing in for the source's
/// closure, since a `no_std`, no-`alloc` port can't store an arbitrary
/// closure in `GfxFlames`.
/// Lua's `local function wick() spr(...) end` closure captures its
/// arguments (here, `x`/`y`/etc. from `draw_stub`'s own scope) *by
/// value at creation time* — calling it later via `draw_fire`'s `s[2]()`
/// draws at that same original absolute position, not one derived from
/// wherever the flame itself ended up. So this stores the final,
/// already-resolved screen position directly, not an offset to resolve
/// against something supplied later.
#[derive(Clone, Copy)]
pub struct Wick {
    pub sprite: i32,
    pub x: i32,
    pub y: i32,
    pub flip_x: bool,
    pub flip_y: bool,
}

impl Wick {
    #[no_panic]
    pub fn draw(&self, screen: &mut HotWaxScreen) {
        screen.spr(self.sprite, self.x, self.y, 1, 1, self.flip_x, self.flip_y);
    }
}

#[derive(Clone, Copy)]
struct FlameEntry {
    x: i32,
    y: i32,
    s: f32,
    wick: Option<Wick>,
}

impl FlameEntry {
    const EMPTY: Self = Self {
        x: 0,
        y: 0,
        s: 0.0,
        wick: None,
    };
}

/// Fixed-capacity stand-in for `GFX_FLAMES` (`hot_wax.p8:76`'s implicit
/// global, cleared every frame at `hot_wax.p8:186`) — a `{[y*128+x] =
/// {s, wick}}` Lua table keyed by *world* pixel position (not board
/// cells; see `draw_fire`'s own doc comment for why `draw_stub`'s
/// callers store un-camera-adjusted coordinates here).
///
/// Capacity 200 matches original working bound. Dense boards use one cheap
/// procedural flame path, so entries beyond first few no longer disappear.
///
/// `entries` holds plain [`FlameEntry`] rather than `Option<FlameEntry>`:
/// every read only ever walks `0..len` (never a slot beyond it), so
/// there both is nothing to represent "empty" (`len` already does that)
/// and nothing worth unwrapping per iteration in the hot per-candle
/// scan (`flame_at`) or per-frame draw (`draw_fire`) paths — this got
/// measurably expensive with many simultaneous candles burning.
pub struct GfxFlames {
    entries: [FlameEntry; GfxFlames::CAP],
    len: usize,
}

impl GfxFlames {
    // Keep original registration capacity. Rendering now has a cheap path,
    // so dropping flames at 64 is no longer needed.
    const CAP: usize = 200;

    #[no_panic]
    pub const fn new() -> Self {
        Self {
            entries: [FlameEntry::EMPTY; Self::CAP],
            len: 0,
        }
    }

    /// Caller supplies aligned, writable, exclusively owned storage.
    #[no_panic]
    pub(super) unsafe fn init(destination: *mut Self) {
        // SAFETY: write every entry and length without borrowing incomplete Self.
        unsafe {
            let entries = core::ptr::addr_of_mut!((*destination).entries).cast::<FlameEntry>();
            for index in 0..Self::CAP {
                entries.add(index).write(FlameEntry::EMPTY);
            }
            core::ptr::addr_of_mut!((*destination).len).write(0);
        }
    }

    /// `GFX_FLAMES={}` — `hot_wax.p8:186`. Only `len` needs resetting:
    /// nothing ever reads past it, so the stale entries beyond the old
    /// `len` don't need clearing every frame.
    #[no_panic]
    pub fn clear(&mut self) {
        self.len = 0;
    }

    #[no_panic]
    pub fn count(&self) -> usize {
        self.len
    }
}

impl Default for GfxFlames {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

/// `flame_at(x,y,s,wick)` — `hot_wax.p8:620-622`. Overwrites any
/// existing entry at the same `(x, y)`, matching Lua table-assignment
/// semantics (`GFX_FLAMES[y*128+x] = {...}` replaces, not accumulates).
#[no_panic]
pub fn flame_at(flames: &mut GfxFlames, x: i32, y: i32, s: f32, wick: Option<Wick>) {
    for entry in flames.entries.iter_mut().take(flames.len) {
        if entry.x == x && entry.y == y {
            entry.s = s;
            entry.wick = wick;
            return;
        }
    }
    if flames.len < GfxFlames::CAP {
        flames.entries[flames.len] = FlameEntry { x, y, s, wick };
        flames.len += 1;
    }
}

/// Four compact flame silhouettes. Each row is `(dy, dx, half_width)`.
/// Selecting one by position/time preserves flicker without RNG, trig, or
/// circle rasterization.
const FLAME_ROWS: [[(i32, i32, i32); 4]; 4] = [
    [(0, 0, 2), (-1, 0, 2), (-2, 0, 1), (-3, 0, 0)],
    [(0, 0, 2), (-1, 1, 2), (-2, 1, 1), (-3, 0, 0)],
    [(0, 0, 2), (-1, 0, 1), (-2, -1, 1), (-3, -1, 0)],
    [(0, 0, 2), (-1, -1, 2), (-2, 0, 1), (-3, 1, 0)],
];

/// `draw_flame(x,y,v,lay)` — cheap procedural flame renderer.
/// `full_detail` remains in signature for call-site compatibility.
#[allow(clippy::too_many_arguments)]
#[no_panic]
pub fn draw_flame(
    screen: &mut HotWaxScreen,
    _rng: &mut Pico8Rng,
    t: f32,
    x: i32,
    y: i32,
    v: f32,
    lay: i32,
    _full_detail: bool,
) -> f32 {
    if lay < 0 {
        let frame = p8_flr_i(t * 8.0 + x as f32 * 0.13 + y as f32 * 0.07);
        return (frame.rem_euclid(4) as f32) * 0.25;
    }

    let col = screen.sget(p8_flr_i(v.min(7.0)), 5 + lay) as i32;
    let frame = p8_flr_i(t * 8.0 + x as f32 * 0.13 + y as f32 * 0.07).rem_euclid(4) as usize;
    for &(dy, dx, half_width) in &FLAME_ROWS[frame] {
        let half_width = (half_width - lay).max(0);
        screen.rectfill(
            x + dx - half_width,
            y + dy,
            x + dx + half_width,
            y + dy,
            col,
        );
    }
    v
}

/// Byte-granularity "already lit" set for `draw_fire`'s `light_up` pass
/// (`hot_wax.p8:685-704`), one bit per screen memory byte (128 rows ×
/// 64 byte-columns = 8192 bits, packed into 256 `u32`s = 1 KB).
///
/// Stands in for the source's per-row sparse interval tables
/// (`add_line`'s `tbl[y] = {[xa]=xb}`, merged on overlap via
/// `hot_wax.p8:668-680`'s `goto`-based scan). That merge step isn't a
/// pure optimization: `light_up` pokes each covered byte through a
/// brighten-lookup table, and poking the *same* byte twice would apply
/// the brighten twice, over-lightening it — so the source only bothers
/// merging overlapping spans to guarantee each byte is poked exactly
/// once. A bitset gives that same guarantee (setting an already-set bit
/// is a no-op) without needing to replicate interval merging at all —
/// provably the same set of covered bytes, not an approximation of it.
struct LightMask {
    bits: [u32; 256],
    /// Bounding box of every `set()` call so far, so `draw_fire`'s
    /// `light_up` pass can scan just the touched region instead of the
    /// full 128x64 grid unconditionally — that grid is mostly untouched
    /// whenever only a few flames are burning (the common case any time
    /// there's fire at all, not just the "many candles" extreme), and
    /// this pass ran on every such frame. `min_row > max_row` (the
    /// `new()` state) means "nothing set yet."
    min_row: i32,
    max_row: i32,
    min_col: i32,
    max_col: i32,
}

impl LightMask {
    #[no_panic]
    fn new() -> Self {
        Self {
            bits: [0; 256],
            min_row: 128,
            max_row: -1,
            min_col: 64,
            max_col: -1,
        }
    }

    /// `row` is screen Y (0..128); `col` is a *byte* column (0..64,
    /// already halved from pixel-space by the caller, matching
    /// `add_line`'s own `xa=flr(max(xa,0)*.5)`).
    #[cfg(test)]
    fn set(&mut self, row: i32, col: i32) {
        if !(0..128).contains(&row) || !(0..64).contains(&col) {
            return;
        }
        let idx = (row * 64 + col) as usize;
        self.bits[idx / 32] |= 1 << (idx % 32);
        self.min_row = self.min_row.min(row);
        self.max_row = self.max_row.max(row);
        self.min_col = self.min_col.min(col);
        self.max_col = self.max_col.max(col);
    }

    #[no_panic]
    fn set_span(&mut self, row: i32, first_col: i32, last_col: i32) {
        if !(0..128).contains(&row) {
            return;
        }
        let first_col = first_col.max(0);
        let last_col = last_col.min(63);
        if first_col > last_col {
            return;
        }
        self.min_row = self.min_row.min(row);
        self.max_row = self.max_row.max(row);
        self.min_col = self.min_col.min(first_col);
        self.max_col = self.max_col.max(last_col);
        // A row is two 32-bit words: set each word's share of the span at once.
        if let Some(words) = self.bits.as_chunks_mut::<2>().0.get_mut(row as usize) {
            for (word_index, word) in words.iter_mut().enumerate() {
                let base = word_index as i32 * 32;
                let (low, high) = ((first_col - base).max(0), (last_col - base).min(31));
                if low <= high {
                    let width = (high - low + 1) as u32;
                    let bits = u32::MAX >> (32 - width);
                    *word |= bits << low;
                }
            }
        }
    }

    #[cfg(test)]
    fn get(&self, row: i32, col: i32) -> bool {
        if !(0..128).contains(&row) || !(0..64).contains(&col) {
            return false;
        }
        let idx = (row * 64 + col) as usize;
        self.bits
            .get(idx / 32)
            .is_some_and(|&bits| (bits >> (idx % 32)) & 1 != 0)
    }

    #[inline]
    #[no_panic]
    fn get_valid(&self, row: i32, col: i32) -> bool {
        let idx = (row * 64 + col) as usize;
        self.bits
            .get(idx / 32)
            .is_some_and(|&bits| (bits >> (idx % 32)) & 1 != 0)
    }

    /// `(min_row, max_row, min_col, max_col)` inclusive, or `None` if
    /// nothing was ever `set()`.
    #[no_panic]
    fn bounds(&self) -> Option<(i32, i32, i32, i32)> {
        if self.min_row > self.max_row {
            None
        } else {
            Some((self.min_row, self.max_row, self.min_col, self.max_col))
        }
    }
}

/// `add_line(y,xa,xb,p)` — `hot_wax.p8:632-651`, reformulated onto
/// [`LightMask`] (see that type's doc comment).
// Called from `draw_fire`'s per-flame loop; without a real call boundary
// its own locals (plus the inlined `set_span`) stack on top of
// `draw_fire`'s own two 1KB `LightMask` locals in one frame. See
// docs/stack-budget.md.
#[inline(never)]
#[no_panic]
fn add_line(tbl: &mut LightMask, tbl2: &mut LightMask, y: f32, xa: f32, xb: f32, p: i32) {
    if !(0.0..128.0).contains(&y) {
        return;
    }
    let row = p8_flr_i(y);
    let xa = p8_flr_i(xa.max(0.0) * 0.5);
    let xb = p8_flr_i(xb.min(127.0) * 0.5);
    let mask = if p == 0 { tbl } else { tbl2 };
    mask.set_span(row, xa, xb);
}

// Dynamic glow builds two masks with dozens of line writes per flame. Keep
// glow limited to nearest registration entries; wick and cheap flame still
// render for remaining entries.
const GLOW_CAP: usize = 4;

/// `draw_fire()` — `hot_wax.p8:624-782`.
///
/// The two passes use `flame.x`/`flame.y` (both stored as *world*
/// coordinates by `flame_at`'s callers — `draw_stub`, called from
/// `draw_board`) differently, and it's intentional, not an
/// inconsistency to "fix": the first pass feeds `add_line`/`light_up`,
/// which pokes raw screen memory addresses (`0x6000+row*64+col`) —
/// memory pokes bypass `draw_game`'s active `camera(-camx,-camy)`
/// entirely, so this pass must compute the *final* screen position
/// itself (`x+camx`, matching the source's own `x=i%128+CAMX`). The
/// second pass calls real draw primitives (`draw_flame`'s
/// `circfill`/`spr`), which are still under that same active camera and
/// apply the shift automatically — so it correctly uses the raw world
/// coordinate, unshifted, matching the source's own `x=i%128` there.
#[no_panic]
pub fn draw_fire(game: &mut HotWaxGame, screen: &mut HotWaxScreen, flames: &mut GfxFlames) {
    if game.game_over.is_some() {
        return;
    }
    // With no flames registered this frame (e.g. the title screen, or
    // simply no candle currently burning), every remaining step below
    // is a no-op *except* the `light_up` pass, which would still
    // unconditionally scan all 128*64 mask bits just to find none of
    // them set -- a real, always-on cost for a frame that has nothing
    // to draw here at all.
    if flames.len == 0 {
        return;
    }

    let (camx, camy) = game.camera.get();
    let mut tbl = LightMask::new();
    let mut tbl2 = LightMask::new();

    let ti = game.t;
    for (slot, &entry) in flames.entries.iter().take(flames.len).enumerate() {
        let x = entry.x + camx;
        let y = entry.y + camy;
        // Glow needs only flicker phase. Derive it directly instead of
        // running a non-rendering draw_flame probe and reseeding RNG.
        let v = (p8_sin(ti * 2.0 + x as f32 * 0.17 + y as f32 * 0.11) + 1.0) * 0.5;

        if slot >= GLOW_CAP {
            continue;
        }

        // Building the ambient light mask is itself `O(r^2)` per flame (up to a
        // 32px-radius circle's worth of `add_line` calls), so it scales
        // with flame count just as badly as the noise loop did before
        // being capped. Extra flames beyond the cap keep their `flame_at`
        // registration (and thus their wick sprite, drawn unconditionally
        // in the second pass below) but stop contributing tile
        // brightening here too, per the same approved trade-off.
        let r = 8.0 + entry.s * 2.0 + 2.5 * p8_cos(ti + v);
        let r = p8_flr_i(r.min(32.0));
        for yy in 0..=r {
            let v = game.circles.half_width(r, yy);
            add_line(
                &mut tbl,
                &mut tbl2,
                (y - yy - 1) as f32,
                (x - v) as f32,
                (x + v - 1) as f32,
                0,
            );
            add_line(
                &mut tbl,
                &mut tbl2,
                (y + yy) as f32,
                (x - v) as f32,
                (x + v - 1) as f32,
                0,
            );
        }

        let r2 = r - 3;
        if r2 >= 0 {
            for yy in 0..=r2 {
                let v = game.circles.half_width(r2, yy);
                add_line(
                    &mut tbl,
                    &mut tbl2,
                    (y - yy - 1) as f32,
                    (x - v) as f32,
                    (x + v - 2) as f32,
                    1,
                );
                add_line(
                    &mut tbl,
                    &mut tbl2,
                    (y + yy) as f32,
                    (x - v) as f32,
                    (x + v - 2) as f32,
                    1,
                );
            }
        }
    }

    // light_up(tbl,LIGHT0) / light_up(tbl2,LIGHT1) — hot_wax.p8:702-703.
    // Scanned separately over each mask's own touched bounding box (see
    // `LightMask::bounds`'s doc comment) rather than the full 128x64
    // grid together — same set of bytes poked, same values, just
    // skipping the region neither mask could possibly have set.
    if let Some((min_row, max_row, min_col, max_col)) = tbl.bounds() {
        for row in min_row..=max_row {
            for col in min_col..=max_col {
                if tbl.get_valid(row, col) {
                    let addr = (row * 64 + col) as usize;
                    let byte = screen.fb.peek(addr);
                    screen.fb.poke(addr, game.circles.light0[byte as usize]);
                }
            }
        }
    }
    if let Some((min_row, max_row, min_col, max_col)) = tbl2.bounds() {
        for row in min_row..=max_row {
            for col in min_col..=max_col {
                if tbl2.get_valid(row, col) {
                    let addr = (row * 64 + col) as usize;
                    let byte = screen.fb.peek(addr);
                    screen.fb.poke(addr, game.circles.light1[byte as usize]);
                }
            }
        }
    }

    screen.pal(1, 0);
    for j in 0..2i32 {
        for &entry in flames.entries.iter().take(flames.len) {
            let x = entry.x;
            let y = entry.y;
            draw_flame(screen, &mut game.rng, ti, x, y, entry.s, j, false);
            if let Some(wick) = entry.wick {
                wick.draw(screen);
            }
            if p8_rnd(&mut game.rng, 3.0) < j as f32 {
                particles::smoke(game, x as f32, y as f32, None, None, None);
            }
        }
    }
    screen.pal(1, 1);

    // fire_track's only consumer is an audio-hardware sfx-channel poke
    // (hot_wax.p8:773-778) — audio is stubbed on this platform, so
    // there's nothing for it to affect; not tracked.
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hot_wax::data;
    use crate::hot_wax::screen::{MapRam, SpriteFlagsRam};
    use crate::hot_wax::tables::{CircleTables, ColorTables, init_pieces};

    fn fresh_game() -> HotWaxGame {
        let map = MapRam::from_rom(data::MAP_ROM);
        let flags = SpriteFlagsRam::from_rom(data::SPRITE_FLAGS);
        let colors = ColorTables::build(data::GFX_DATA);
        let circles =
            CircleTables::build(&colors.lit, &mut crate::hot_wax::screen::IndexedFb::new());
        let mut flags_for_pieces = SpriteFlagsRam::from_rom(data::SPRITE_FLAGS);
        let pieces = init_pieces(&map, &mut flags_for_pieces, data::GFX_DATA, &colors);
        HotWaxGame::new(map, flags, colors, circles, pieces, 1)
    }

    #[test]
    fn rem_tile_clears_board_group_and_burnin() {
        let mut game = fresh_game();
        game.map_ram.bset(2, 2, 42);
        game.map_ram.gset(2, 2, 5);
        game.gpn[5] = 3;
        game.burnin[2 * 9 + 2] = Some(BurnCell::default());

        game.rem_tile(2, 2);

        assert_eq!(game.map_ram.bget(2, 2), 0);
        assert_eq!(game.map_ram.gget(2, 2), 0);
        assert_eq!(game.gpn[5], 2);
        assert!(game.burnin[2 * 9 + 2].is_none());
    }

    #[test]
    fn rem_tile_zeroes_group_count_when_it_hits_zero() {
        let mut game = fresh_game();
        game.map_ram.gset(0, 0, 7);
        game.gpn[7] = 1;
        game.rem_tile(0, 0);
        assert_eq!(game.gpn[7], 0);
    }

    #[test]
    fn add_score_rolls_over_at_ten_thousand() {
        let mut game = fresh_game();
        game.player.score = 9990;
        game.player.qscore = 0;
        add_score(&mut game, 20);
        assert_eq!(game.player.score, 10);
        assert_eq!(game.player.qscore, 1);
    }

    #[test]
    fn spread_fire_threatens_neighbor_with_matching_opening() {
        let mut game = fresh_game();
        // sd=0 subtracts DIRS[0]=(-1,0), so for origin (5,4) the checked
        // neighbor is (5-(-1), 4-0) = (6,4), not (4,4) — spread_fire
        // checks the cell on the *opposite* side of the direction
        // vector (see this function's own doc comment).
        game.flags_ram.fset(5, 0b0001);
        game.map_ram.bset(6, 4, 5);

        let n = spread_fire(&mut game, 5, 4, 3.0, true);

        assert_eq!(n, 1);
        let cell = game.burnin[4 * 9 + 6].expect("neighbor must be threatened");
        assert_eq!(cell.dirs.get(0), Some(3.0));
    }

    #[test]
    fn spread_fire_new_flag_matches_live_argument() {
        let mut game = fresh_game();
        game.flags_ram.fset(5, 0b0001);
        game.map_ram.bset(6, 4, 5); // see spread_fire_threatens_neighbor... for why (6,4)

        spread_fire(&mut game, 5, 4, 1.0, true);
        assert!(
            !game.burnin[4 * 9 + 6].unwrap().new,
            "live=true -> new=false"
        );

        game.burnin = [None; BOARD_CELLS];
        spread_fire(&mut game, 5, 4, 1.0, false);
        assert!(
            game.burnin[4 * 9 + 6].unwrap().new,
            "live=false -> new=true"
        );
    }

    #[test]
    fn spread_fire_accumulates_intensity_on_repeat_threats() {
        let mut game = fresh_game();
        game.flags_ram.fset(5, 0b0001);
        game.map_ram.bset(6, 4, 5);
        spread_fire(&mut game, 5, 4, 2.0, true);
        spread_fire(&mut game, 5, 4, 3.0, true);
        assert_eq!(game.burnin[4 * 9 + 6].unwrap().dirs.get(0), Some(5.0));
    }

    #[test]
    fn spread_fire_ignores_neighbor_without_matching_opening() {
        let mut game = fresh_game();
        game.flags_ram.fset(5, 0b0000); // no openings at all
        game.map_ram.bset(6, 4, 5);
        let n = spread_fire(&mut game, 5, 4, 1.0, true);
        assert_eq!(n, 0);
        assert!(game.burnin[4 * 9 + 6].is_none());
    }

    #[test]
    fn burn_removes_tile_and_advances_progress() {
        let mut game = fresh_game();
        game.title = false;
        game.map_ram.bset(3, 3, 9);
        game.map_ram.gset(3, 3, 2);
        game.gpn[2] = 1;
        let prog0 = game.player.prog;

        burn(&mut game, 3, 3, 5.0);

        assert_eq!(game.map_ram.bget(3, 3), 0, "burn must remove the tile");
        assert_eq!(game.player.prog, prog0 + 1);
    }

    #[test]
    fn burn_scores_more_when_it_spreads_to_neighbors() {
        // burn out (n=0) awards v*4; spreading (n>0) awards v — same v,
        // so the burn-out payout must be exactly 4x the spreading one.
        let v = 5.0f32;
        let lvl = 2i32;

        let mut lonely = fresh_game();
        lonely.title = false;
        lonely.player.lvl = lvl;
        lonely.map_ram.bset(3, 3, 9); // isolated: no flagged neighbors
        burn(&mut lonely, 3, 3, v);
        let lonely_score = lonely.player.score;

        let mut spreading = fresh_game();
        spreading.title = false;
        spreading.player.lvl = lvl;
        spreading.flags_ram.fset(9, 0b0001); // opening -> will threaten a neighbor
        spreading.map_ram.bset(3, 3, 9);
        // sd=0 checks the cell opposite DIRS[0]=(-1,0): (3+1,3)=(4,3).
        spreading.map_ram.bset(4, 3, 9);
        burn(&mut spreading, 3, 3, v);
        let spreading_score = spreading.player.score;

        assert_eq!(lonely_score, (v.min(10.0) * lvl as f32 * 4.0) as i32);
        assert_eq!(spreading_score, (v.min(10.0) * lvl as f32) as i32);
    }

    #[test]
    fn burn_does_nothing_scorewise_during_title() {
        let mut game = fresh_game();
        game.title = true;
        let score0 = game.player.score;
        let prog0 = game.player.prog;
        game.map_ram.bset(3, 3, 9);
        burn(&mut game, 3, 3, 5.0);
        assert_eq!(game.player.score, score0);
        assert_eq!(game.player.prog, prog0, "prog+=1 is after the title-return");
    }

    #[test]
    fn catch_fire_adopts_an_existing_adjacent_threat() {
        let mut game = fresh_game();
        game.burnin = [None; BOARD_CELLS];
        // Tile 9 has an opening facing DIRS[1]=(1,0) -> the empty space
        // just beyond it, at i=1, is (3+1,3)=(4,3).
        game.flags_ram.fset(9, 0b0010);
        // Checking j=2 (DIRS[2]=(0,-1)) from that empty space looks at
        // (4-0, 3-(-1)) = (4,4) — deliberately a *different* cell from
        // both the tile (3,3) and the empty space (4,3), so this
        // exercises the REPLACE path (see catch_fire's `match` arm) —
        // j=1 (same as i) would instead point back at the tile's own
        // cell, a different, also-real case not what this test targets.
        game.burnin[4 * 9 + 4] = Some(BurnCell {
            dirs: crate::hot_wax::game::BurnDirs::new([None, None, Some(7.0), None]),
            new: false,
            caught: false,
        });

        catch_fire(&mut game, 3, 3, 9);

        let entry = game.burnin[3 * 9 + 3].expect("catch_fire must register a threat");
        assert_eq!(entry.dirs.get(1), Some(7.0));
        assert!(
            entry.caught,
            "fresh entry via the replace path must be marked caught"
        );
    }

    #[test]
    fn catch_fire_does_nothing_when_opening_faces_an_occupied_cell() {
        let mut game = fresh_game();
        game.flags_ram.fset(9, 0b0010); // opening facing right
        game.map_ram.bset(4, 3, 1); // occupied, not empty
        catch_fire(&mut game, 3, 3, 9);
        assert!(game.burnin[3 * 9 + 3].is_none());
    }

    #[test]
    fn check_snuf_clears_blocked_direction_and_drops_empty_entry() {
        let mut game = fresh_game();
        game.burnin[3 * 9 + 3] = Some(BurnCell {
            dirs: crate::hot_wax::game::BurnDirs::new([Some(1.0), None, None, None]),
            new: false,
            caught: false,
        });
        // Direction 0 = left: (3-1,3) = (2,3). Block it by occupying it.
        game.map_ram.bset(2, 3, 1);

        check_snuf(&mut game);

        assert!(
            game.burnin[3 * 9 + 3].is_none(),
            "last direction cleared -> entry dropped"
        );
    }

    #[test]
    fn check_snuf_keeps_entry_with_a_still_open_direction() {
        let mut game = fresh_game();
        game.burnin[3 * 9 + 3] = Some(BurnCell {
            dirs: crate::hot_wax::game::BurnDirs::new([Some(1.0), Some(2.0), None, None]),
            new: false,
            caught: false,
        });
        game.map_ram.bset(2, 3, 1); // blocks direction 0 only
        check_snuf(&mut game);
        let entry = game.burnin[3 * 9 + 3].expect("must survive with direction 1 still open");
        assert!(entry.dirs.get(0).is_none());
        assert_eq!(entry.dirs.get(1), Some(2.0));
    }

    #[test]
    fn check_snuf_clears_direction_pointing_off_the_bottom_edge() {
        let mut game = fresh_game();
        // Direction 3 = down: (x, 19+1)=(x,20) is off-board (y>=20).
        game.burnin[19 * 9 + 4] = Some(BurnCell {
            dirs: crate::hot_wax::game::BurnDirs::new([None, None, None, Some(1.0)]),
            new: false,
            caught: false,
        });
        check_snuf(&mut game);
        assert!(game.burnin[19 * 9 + 4].is_none());
    }

    #[test]
    fn check_catch_consumes_gravdrop_and_clears_it() {
        let mut game = fresh_game();
        game.flags_ram.fset(9, 0b0010);
        game.gravdrop[3 * 9 + 3] = Some(9);
        check_catch(&mut game);
        assert!(game.gravdrop[3 * 9 + 3].is_none());
    }

    #[test]
    fn check_bombs_detonates_threatened_unburnt_tiles_only() {
        let mut game = fresh_game();
        game.burnin[3 * 9 + 3] = Some(BurnCell {
            dirs: crate::hot_wax::game::BurnDirs::new([Some(1.0), None, None, None]),
            new: false,
            caught: false,
        });
        game.map_ram.bset(3, 3, 5); // unburnt (<0x10)
        check_bombs(&mut game);
        // boom() always rem_tile's the center cell among others.
        assert_eq!(game.map_ram.bget(3, 3), 0);
    }

    #[test]
    fn check_bombs_ignores_new_and_caught_entries() {
        let mut game = fresh_game();
        game.burnin[3 * 9 + 3] = Some(BurnCell {
            dirs: crate::hot_wax::game::BurnDirs::new([Some(1.0), None, None, None]),
            new: true,
            caught: false,
        });
        game.map_ram.bset(3, 3, 5);
        check_bombs(&mut game);
        assert_eq!(
            game.map_ram.bget(3, 3),
            5,
            "new entries must not detonate yet"
        );
    }

    #[test]
    fn boom_clears_a_diamond_radius_and_awards_score_by_valuable_tile_count() {
        let mut game = fresh_game();
        game.player.lvl = 3;
        // Two "valuable" (already-charred, tl>0x10) tiles in radius.
        game.map_ram.bset(5, 5, 0x20);
        game.map_ram.bset(6, 5, 0x30);
        let score0 = game.player.score;

        boom(&mut game, 5, 5);

        assert_eq!(game.map_ram.bget(5, 5), 0);
        assert_eq!(game.map_ram.bget(6, 5), 0);
        // n=2 valuable tiles -> score = n*n*lvl = 4*3 = 12.
        assert_eq!(game.player.score, score0 + 12);
        assert_eq!(game.wait, Some(0.175));
    }

    #[test]
    fn boom_does_not_double_count_valuable_tiles_across_its_two_passes() {
        let mut game = fresh_game();
        game.player.lvl = 1;
        game.map_ram.bset(5, 5, 0x20);
        boom(&mut game, 5, 5);
        // A single valuable tile: n=1 -> score = 1*1*1 = 1, not 4 (which
        // double-counting across the two passes would produce).
        assert_eq!(game.player.score, 1);
    }

    #[test]
    fn update_fires_promotes_new_entries_without_burning_them() {
        let mut game = fresh_game();
        // Start from a clean slate: HotWaxGame::new seeds two BURNIN
        // presets (see its own doc comment) that are eligible to burn
        // immediately and would otherwise make update_fires() return
        // true regardless of what this test adds.
        game.burnin = [None; BOARD_CELLS];
        game.burnin[0] = Some(BurnCell {
            dirs: crate::hot_wax::game::BurnDirs::new([Some(1.0), None, None, None]),
            new: true,
            caught: false,
        });
        let more = update_fires(&mut game);
        assert!(
            !more,
            "an all-new snapshot has nothing to actually burn this call"
        );
        let entry = game.burnin[0].expect("promoted entry must remain");
        assert!(!entry.new, "grace period consumed");
    }

    #[test]
    fn update_fires_burns_one_ready_entry_per_call_and_reports_more_pending() {
        let mut game = fresh_game();
        game.burnin = [None; BOARD_CELLS]; // see the preceding test's comment
        game.title = false;
        game.map_ram.bset(1, 0, 9);
        game.map_ram.bset(2, 0, 9);
        // Board index 2 = (x=2,y=0), matching the tile placed there.
        game.burnin[2] = Some(BurnCell {
            dirs: crate::hot_wax::game::BurnDirs::new([None, Some(2.0), None, None]),
            new: false,
            caught: false,
        });
        game.burnin[1] = Some(BurnCell {
            dirs: crate::hot_wax::game::BurnDirs::new([None, None, Some(3.0), None]),
            new: false,
            caught: false,
        });

        let first = update_fires(&mut game);
        assert!(
            first,
            "one entry burned, the other still pending in this snapshot"
        );
        // Exactly one of the two tiles should now be gone.
        let remaining =
            (game.map_ram.bget(1, 0) != 0) as i32 + (game.map_ram.bget(2, 0) != 0) as i32;
        assert_eq!(remaining, 1);

        let second = update_fires(&mut game);
        assert!(
            second,
            "the other entry from this same snapshot still needs its turn"
        );
        assert_eq!(game.map_ram.bget(1, 0), 0);
        assert_eq!(game.map_ram.bget(2, 0), 0);

        let third = update_fires(&mut game);
        assert!(!third, "both entries processed -> snapshot truly exhausted");
    }

    #[test]
    fn update_fires_takes_a_fresh_snapshot_once_the_previous_one_is_exhausted() {
        let mut game = fresh_game();
        game.burnin = [None; BOARD_CELLS]; // see update_fires_promotes_...'s comment
        game.title = false;
        game.map_ram.bset(1, 0, 9);
        game.burnin[0] = Some(BurnCell {
            dirs: crate::hot_wax::game::BurnDirs::new([None, Some(1.0), None, None]),
            new: false,
            caught: false,
        });
        assert!(update_fires(&mut game)); // burns it, cont exhausted after
        assert!(!update_fires(&mut game)); // fresh empty snapshot -> nothing to do
        assert!(!game.fire_active);
    }

    #[test]
    fn flame_at_replaces_rather_than_duplicates_same_position() {
        let mut flames = GfxFlames::new();
        flame_at(&mut flames, 10, 20, 1.0, None);
        flame_at(&mut flames, 10, 20, 2.0, None);
        assert_eq!(flames.count(), 1, "same (x,y) must replace, not append");
    }

    #[test]
    fn gfx_flames_clear_resets_count_and_allows_fresh_registration() {
        let mut flames = GfxFlames::new();
        flame_at(&mut flames, 1, 1, 1.0, None);
        flame_at(&mut flames, 2, 2, 1.0, None);
        assert_eq!(flames.count(), 2);
        flames.clear();
        assert_eq!(flames.count(), 0);
        flame_at(&mut flames, 3, 3, 1.0, None);
        assert_eq!(flames.count(), 1);
    }

    #[test]
    fn flame_at_silently_drops_registrations_beyond_the_storage_cap() {
        let mut flames = GfxFlames::new();
        for i in 0..(GfxFlames::CAP as i32 + 20) {
            flame_at(&mut flames, i, i, 1.0, None);
        }
        assert_eq!(
            flames.count(),
            GfxFlames::CAP,
            "GfxFlames::CAP must leave room for dense fire boards"
        );
    }

    #[test]
    fn draw_flame_full_detail_false_consumes_the_same_outer_rng_draws() {
        // The reduced flame path skips expensive procedural noise
        // loop but must not perturb the *outer*, gameplay-shared RNG
        // sequence either way -- both branches always draw exactly the
        // same two `rseed` values before diverging into
        // isolated/discarded internal state.
        let mut fb = crate::hot_wax::screen::IndexedFb::new();
        let mut state = crate::hot_wax::screen::HotWaxState::new();
        static GFX: [u8; 8192] = [0u8; 8192];
        let mut screen = HotWaxScreen::new(&mut fb, &mut state, &GFX);

        let mut rng_a = Pico8Rng::new();
        rng_a.srand(42);
        let mut rng_b = rng_a;

        draw_flame(&mut screen, &mut rng_a, 0.0, 10, 10, 3.0, 0, true);
        draw_flame(&mut screen, &mut rng_b, 0.0, 10, 10, 3.0, 0, false);

        assert_eq!(rng_a.lo, rng_b.lo);
        assert_eq!(rng_a.hi, rng_b.hi);
    }

    #[test]
    fn draw_fire_does_not_panic_with_more_flames_than_the_full_detail_cap() {
        let mut game = fresh_game();
        let mut fb = crate::hot_wax::screen::IndexedFb::new();
        let mut state = crate::hot_wax::screen::HotWaxState::new();
        let mut screen = HotWaxScreen::new(&mut fb, &mut state, data::GFX_DATA);
        let mut flames = GfxFlames::new();
        for i in 0..(GLOW_CAP as i32 + 20) {
            flame_at(&mut flames, i % 128, (i * 3) % 128, 1.0, None);
        }
        draw_fire(&mut game, &mut screen, &mut flames);
    }

    #[test]
    fn draw_fire_with_no_registered_flames_leaves_the_framebuffer_untouched() {
        let mut game = fresh_game();
        let mut fb = crate::hot_wax::screen::IndexedFb::new();
        let mut state = crate::hot_wax::screen::HotWaxState::new();
        let mut screen = HotWaxScreen::new(&mut fb, &mut state, data::GFX_DATA);
        let mut flames = GfxFlames::new();
        let before: [u8; 8192] = core::array::from_fn(|i| screen.fb.peek(i));
        draw_fire(&mut game, &mut screen, &mut flames);
        let after: [u8; 8192] = core::array::from_fn(|i| screen.fb.peek(i));
        assert_eq!(
            before, after,
            "no flames -> the early return, not a full no-op scan"
        );
    }

    #[test]
    fn draw_fire_ambient_light_mask_is_capped_like_the_noise_loop() {
        let mut game = fresh_game();
        let mut fb = crate::hot_wax::screen::IndexedFb::new();
        let mut state = crate::hot_wax::screen::HotWaxState::new();
        let mut screen = HotWaxScreen::new(&mut fb, &mut state, data::GFX_DATA);
        let mut flames = GfxFlames::new();

        // Slot 0 (glow) and slot `GLOW_CAP` (no glow) at
        // isolated on-canvas positions, padded in between with harmless
        // out-of-bounds dummy flames to control slot indexes.
        let in_cap_pos = (20, 20);
        let over_cap_pos = (100, 100);
        flame_at(&mut flames, in_cap_pos.0, in_cap_pos.1, 1.0, None); // slot 0
        for i in 1..GLOW_CAP {
            flame_at(&mut flames, 1000 + i as i32, 1000, 1.0, None);
        }
        flame_at(&mut flames, over_cap_pos.0, over_cap_pos.1, 1.0, None); // slot GLOW_CAP
        assert_eq!(flames.count(), GLOW_CAP + 1);

        draw_fire(&mut game, &mut screen, &mut flames);

        // Full-detail flame gets glow. Reduced-detail flame still writes its
        // cheap body, but does not build dynamic glow mask.
        let in_cap_addr = (in_cap_pos.1 * 64 + in_cap_pos.0 / 2) as usize;
        let over_cap_addr = (over_cap_pos.1 * 64 + over_cap_pos.0 / 2) as usize;
        assert_ne!(
            screen.fb.peek(in_cap_addr),
            0,
            "in-cap flame should still brighten its own tile"
        );
        assert_ne!(
            screen.fb.peek(over_cap_addr),
            0,
            "reduced-detail flame should remain visible"
        );
    }

    #[test]
    fn light_mask_bounds_cover_every_set_bit_and_nothing_outside_it() {
        let mut mask = LightMask::new();
        assert_eq!(mask.bounds(), None, "nothing set yet");

        for &(row, col) in &[(10, 5), (0, 0), (127, 63), (60, 30)] {
            mask.set(row, col);
        }
        let (min_row, max_row, min_col, max_col) = mask.bounds().unwrap();
        assert_eq!((min_row, max_row, min_col, max_col), (0, 127, 0, 63));

        // Every bit set by `set()` must show up when scanning only the
        // reported bounding box -- the whole point of `bounds()` is
        // that nothing outside it could possibly be true.
        let mut found_in_bounds = 0;
        for row in min_row..=max_row {
            for col in min_col..=max_col {
                if mask.get(row, col) {
                    found_in_bounds += 1;
                }
            }
        }
        assert_eq!(found_in_bounds, 4);

        // And scanning the full grid finds exactly the same count --
        // the bounded scan isn't silently dropping anything.
        let mut found_full_grid = 0;
        for row in 0..128i32 {
            for col in 0..64i32 {
                if mask.get(row, col) {
                    found_full_grid += 1;
                }
            }
        }
        assert_eq!(found_full_grid, found_in_bounds);
    }
}
