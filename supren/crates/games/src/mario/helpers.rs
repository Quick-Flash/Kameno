/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Shared helper functions — 1:1 port of the minified Lua helpers.
//!
//! Most helpers work on a "current entity" index `ih` (= `o` in Lua) or
//! a "collision entity" index (= `i` in Lua).  Callers pass these as
//! `usize` indices into `game.g`.

use crate::pico8::math::{p8_rnd, Pico8Rng};
use super::entity::{ColStr, Entity, EntityPool, SpriteStr};
use super::{NQ_COLS, NQ_LAYERS};

// ── l / e — entity-ID checks ──────────────────────────────────────────────

/// `l(n)` — true if current entity (`o`) has id == n.
#[inline]
pub fn l(g: &EntityPool, ih: usize, n: u8) -> bool {
    g.get(ih).is_some_and(|e| e.id == n)
}

/// `e(n)` — true if collision entity (`i`) has id == n.
#[inline]
pub fn entity_is(g: &EntityPool, i: usize, n: u8) -> bool {
    g.get(i).is_some_and(|e| e.id == n)
}

// ── e8 / nr — flag-bit checks ─────────────────────────────────────────────

/// `e8(n)` — `o.flags & n > 0`.
#[inline]
pub fn e8(g: &EntityPool, ih: usize, n: u8) -> bool {
    g.get(ih).is_some_and(|e| (e.flags as u8) & n != 0)
}

/// `nr(n)` — `i.flags & n > 0` (collision entity).
#[inline]
pub fn nr(g: &EntityPool, i: usize, n: u8) -> bool {
    g.get(i).is_some_and(|e| (e.flags as u8) & n != 0)
}

// ── n — Lua tonum(x>0) ────────────────────────────────────────────────────

/// `n(n)` — `tonum(n>0)`: 1 if positive, 0 otherwise.
#[inline]
pub fn to_sign_flag(v: f32) -> f32 {
    if v > 0.0 { 1.0 } else { 0.0 }
}

// ── n5 — toward-player direction ──────────────────────────────────────────

/// `n5(n)` — `sgn(a.x - o.x) * n`.
#[inline]
pub fn n5(a_x: f32, o_x: f32, n: f32) -> f32 {
    pico8_sgn(a_x - o_x) * n
}

/// PICO-8 `sgn()`: returns 1 if >= 0, -1 if < 0.
#[inline]
pub fn pico8_sgn(v: f32) -> f32 {
    if v >= 0.0 { 1.0 } else { -1.0 }
}

// ── iu — on-land direction snap ───────────────────────────────────────────

/// `iu()` — if entity just landed, set dx toward player.
pub fn iu(g: &mut EntityPool, ih: usize, a_x: f32, d8: f32) {
    let Some(o) = g.get_mut(ih) else { return; };
    if !o.landed { return; }
    let dir = pico8_sgn(a_x - o.x);
    o.dx = dir * d8.abs();
}

// ── ny — world colour lookup ───────────────────────────────────────────────

/// `ny(n)` — `o.col = split(n)[w] or o.col`.
/// `world` is 1-indexed (Lua convention). `col_list` is a comma-separated
/// list of colour strings (one per world slot).
pub fn ny(g: &mut EntityPool, ih: usize, col_list: &str, world: usize) {
    let Some(c) = col_list.split(',').nth(world.saturating_sub(1)) else { return; };
    if c.is_empty() { return; }
    let Some(o) = g.get_mut(ih) else { return; };
    o.col = ColStr::new(c);
}

// ── th — set animated sprite ──────────────────────────────────────────────

/// `th(n, e)` — `o.sprt = _(n, e)`.
pub fn th(g: &mut EntityPool, ih: usize, anim: &str, rate: i32, frame: i32) {
    if let Some(o) = g.get_mut(ih) {
        o.sprt = SpriteStr::new(anim_frame(anim, rate, frame));
    }
}

// ── _ — animation frame selector ─────────────────────────────────────────

/// `_(e, d, n)` — `split(e)[n\d % #e + 1]` (1-indexed, Lua).
/// Returns the frame string for the current frame counter `n` at `rate` `d`.
pub fn anim_frame(anim: &str, rate: i32, frame: i32) -> &str {
    let parts: heapless::Vec<&str, 32> = anim.split(',').collect();
    if parts.is_empty() {
        return anim;
    }
    let len = parts.len() as i32;
    let idx = ((frame / rate.max(1)) % len).unsigned_abs() as usize;
    parts.get(idx).copied().unwrap_or(anim)
}

// ── n6 — timer check + random reset ──────────────────────────────────────

/// `n6(n, e, d)` — if `timer[n] > e` and `rnd() < 1/d`, reset that timer
/// and return true. `timer_sel` is 1/2/3 → t/t2/t3.
pub fn n6(g: &mut EntityPool, ih: usize, timer_sel: u8, threshold: i32, inv_prob: i32, rng: &mut Pico8Rng) -> bool {
    let val = g.get(ih).map(|o| match timer_sel {
        1 => o.t,
        2 => o.t2,
        3 => o.t3,
        _ => 0,
    }).unwrap_or(0);
    if val > threshold && p8_rnd(rng, 1.0) < 1.0 / inv_prob as f32 {
        if let Some(o) = g.get_mut(ih) {
            match timer_sel {
                1 => o.t = 0,
                2 => o.t2 = 0,
                3 => o.t3 = 0,
                _ => {}
            }
        }
        return true;
    }
    false
}

// ── nt — tile check near entity ───────────────────────────────────────────

/// `nt(n)` — `k(o.x+dx, o.y+o.ht*dy) == tile`.
/// `args` is `"dx,dy_factor,tile"`.
pub fn nt(g: &EntityPool, ih: usize, nq: &[[u8; NQ_COLS]; NQ_LAYERS], dx: f32, dy_factor: f32, tile: u8) -> bool {
    if let Some(o) = g.get(ih) {
        k(nq, o.x + dx, o.y + o.ht * dy_factor) == tile
    } else {
        false
    }
}

// ── k — get tile from nq ─────────────────────────────────────────────────

/// `k(n, e)` — `nq[e\8][n\8]` — get tile at pixel coords from cache.
#[inline]
pub fn k(nq: &[[u8; NQ_COLS]; NQ_LAYERS], px: f32, py: f32) -> u8 {
    let col = (px as i32 / 8) as usize;
    let row = (py as i32 / 8) as usize;
    if row < NQ_LAYERS && col < NQ_COLS {
        nq[row][col]
    } else {
        0
    }
}

// ── e1 — tile value / flag check ─────────────────────────────────────────

/// `e1(n, e)` — 2-arg form: returns the raw tile id at pixel coords.
/// Usage: `e1(q, z) & 3 > 0` (solid-tile bits check).
#[inline]
pub fn e1_tile(nq: &[[u8; NQ_COLS]; NQ_LAYERS], px: f32, py: f32) -> u8 {
    k(nq, px, py)
}

/// `e1(n, e, d)` — 3-arg form: `fget(k(n,e), d)` — true if sprite-flag bit `d` is set.
#[inline]
pub fn e1_flag(nq: &[[u8; NQ_COLS]; NQ_LAYERS], sprite_flags: &[u8; 256], px: f32, py: f32, bit: u8) -> bool {
    let tile = k(nq, px, py) as usize;
    if tile < 256 {
        (sprite_flags[tile] >> bit) & 1 != 0
    } else {
        false
    }
}

// ── n1 — set tile in nq ──────────────────────────────────────────────────

/// `n1(n, e, d)` — `nq[e\8][n\8] = d`. Omitting `d` clears the tile (= 0).
#[inline]
pub fn n1(nq: &mut [[u8; NQ_COLS]; NQ_LAYERS], px: f32, py: f32, tile: u8) {
    let col = (px as i32 / 8) as usize;
    let row = (py as i32 / 8) as usize;
    if row < NQ_LAYERS && col < NQ_COLS {
        nq[row][col] = tile;
    }
}

// ── d1 — gravity ──────────────────────────────────────────────────────────

/// `d1()` — `o.dy = min(o.dy + tc*o.g, cap)`.
/// Cap is 1.6 for sparkles (class 33), 2.25 otherwise.
pub fn d1(o: &mut Entity, tc: f32) {
    let cap = if o.id == 33 { 1.6_f32 } else { 2.25_f32 };
    o.dy = (o.dy + tc * o.g).min(cap);
}

// ── nk — kill/eject entity ────────────────────────────────────────────────

/// `nk()` — flip entity into ejected state (dead, flying off screen).
/// `o` = killed entity, `world` = current world (`w`).
pub fn nk(o: &mut Entity, world: usize) {
    o.dx = 0.0;
    o.dy = -1.0;
    o.g = 1.0;
    o.yflip = true;
    o.flags = 0.0;
    o.bdy = 0.0;
    if world >= 10 {
        o.dy = -0.25;
        o.g = 0.2;
        o.cdt = 500;
    }
}

// ── p — award points ──────────────────────────────────────────────────────

/// `p(n, e)` — award points from the lookup table.
/// Returns the point value added to `ei` (score).
/// `n` is 1-indexed point tier (1..12). `suppress_popup` when `e` is provided (non-nil).
pub fn points_for_tier(tier: usize) -> i64 {
    const TABLE: [i64; 12] = [50, 100, 200, 400, 500, 800, 1000, 2000, 4000, 5000, 8000, 0];
    TABLE[tier.saturating_sub(1).min(11)]
}

// ── n2 / ti — button input (demo path stubbed) ────────────────────────────

/// `n2(n)` — `btn(n)` (demo playback path always false).
#[inline]
pub fn n2(buttons: u8, btn_idx: u8) -> bool {
    (buttons >> btn_idx) & 1 != 0
}

/// `ti(n)` — `btnp(n)` (demo playback path always false).
#[inline]
pub fn ti(buttons_pressed: u8, btn_idx: u8) -> bool {
    (buttons_pressed >> btn_idx) & 1 != 0
}

// ── r — bulk field setter ─────────────────────────────────────────────────

/// `r(n)` — parse `"target,field,val,field,val,..."` and apply to entity.
///
/// `target`: `"e"` = current entity (`o`), `"o"` = other/collision entity (`i`),
/// `"l"` = last-spawned entity (`no`).
///
/// This is the most performance-critical ugly function in the port. Values are
/// parsed as f32 strings at runtime, matching the Lua behaviour exactly.
pub fn r_apply(entity: &mut Entity, pairs: &[(&str, &str)]) {
    for &(field, val) in pairs {
        r_set_field(entity, field, val);
    }
}

/// Set a single named field on an entity from a string value.
/// Mirrors PICO-8 `o[field] = tonum(val)` / `o[field] = val`.
#[allow(clippy::too_many_lines)]
pub fn r_set_field(e: &mut Entity, field: &str, val: &str) {
    match field {
        "x"         => { if let Ok(v) = parse_f32(val) { e.x = v; } }
        "y"         => { if let Ok(v) = parse_f32(val) { e.y = v; } }
        "dx"        => { if let Ok(v) = parse_f32(val) { e.dx = v; } }
        "dy"        => { if let Ok(v) = parse_f32(val) { e.dy = v; } }
        "g"         => { if let Ok(v) = parse_f32(val) { e.g = v; } }
        "hp"        => { if let Ok(v) = parse_f32(val) { e.hp = v as i32; } }
        "flags"     => { if let Ok(v) = parse_f32(val) { e.flags = v; } }
        "lyr"       => { if let Ok(v) = parse_f32(val) { e.lyr = v as i8; } }
        "t"         => { if let Ok(v) = parse_f32(val) { e.t = v as i32; } }
        "t2"        => { if let Ok(v) = parse_f32(val) { e.t2 = v as i32; } }
        "t3"        => { if let Ok(v) = parse_f32(val) { e.t3 = v as i32; } }
        "cdt"       => { if let Ok(v) = parse_f32(val) { e.cdt = v as i32; } }
        "bdy"       => {
            if val.is_empty() { e.bdy = 0.0; }
            else if let Ok(v) = parse_f32(val) { e.bdy = v; }
        }
        "w"         => { if let Ok(v) = parse_f32(val) { e.w = v; } }
        "ht"        => { if let Ok(v) = parse_f32(val) { e.ht = v; } }
        "sprt"      => { e.sprt = SpriteStr::new(val); }
        "col"       => { e.col = ColStr::new(val); }
        "xflip"     => {
            if val.is_empty() { e.xflip = false; }
            else { e.xflip = parse_f32(val).is_ok_and(|v| v != 0.0); }
        }
        "yflip"     => {
            if val.is_empty() { e.yflip = false; }
            else { e.yflip = parse_f32(val).is_ok_and(|v| v != 0.0); }
        }
        "grnd"      => {
            if val.is_empty() { e.grnd = false; }
            else { e.grnd = parse_f32(val).is_ok_and(|v| v != 0.0); }
        }
        "landed"    => {
            if val.is_empty() { e.landed = false; }
            else { e.landed = parse_f32(val).is_ok_and(|v| v != 0.0); }
        }
        "hit_timer" => { if let Ok(v) = parse_f32(val) { e.hit_timer = v as i32; } }
        "crouch"    => {
            if val.is_empty() { e.crouch = false; }
            else { e.crouch = parse_f32(val).is_ok_and(|v| v != 0.0); }
        }
        "v1"        => { if let Ok(v) = parse_f32(val) { e.v1 = v; } }
        "v2"        => { if let Ok(v) = parse_f32(val) { e.v2 = v; } }
        "chain"     => { if let Ok(v) = parse_f32(val) { e.chain = v as i32; } }
        "ld"        => {
            if val.is_empty() { e.ld = false; }
            else { e.ld = parse_f32(val).is_ok_and(|v| v != 0.0); }
        }
        "num"       => { if let Ok(v) = parse_f32(val) { e.num = v as usize; } }
        _ => {}
    }
}

/// Parse a PICO-8 numeric literal (decimal, `0x` hex, negative).
/// Handles PICO-8 fixed-point hex `0x.1` = 1/16 etc.
fn parse_f32(s: &str) -> Result<f32, ()> {
    let s = s.trim();
    if s.is_empty() { return Err(()); }
    let (neg, s) = if let Some(rest) = s.strip_prefix('-') { (true, rest) } else { (false, s) };
    let v: f32 = if let Some(hex) = s.strip_prefix("0x") {
        parse_pico8_hex(hex)?
    } else {
        s.parse::<f32>().map_err(|_| ())?
    };
    Ok(if neg { -v } else { v })
}

/// Parse PICO-8 hex fixed-point: `"d6"` → 214, `".1"` → 0.0625, `"d6.4"` → 214.25
fn parse_pico8_hex(s: &str) -> Result<f32, ()> {
    if let Some(dot) = s.find('.') {
        let int_str = &s[..dot];
        let int_part = if int_str.is_empty() {
            0u32
        } else {
            u32::from_str_radix(int_str, 16).map_err(|_| ())?  
        };
        let frac_str = &s[dot + 1..];
        let frac_val = u32::from_str_radix(frac_str, 16).unwrap_or(0);
        let frac_denom = 16u32.pow(frac_str.len() as u32);
        Ok(int_part as f32 + frac_val as f32 / frac_denom as f32)
    } else {
        u32::from_str_radix(s, 16).map(|v| v as f32).map_err(|_| ())
    }
}

/// `r(n)` string parser — splits `"target,k1,v1,k2,v2,..."` and applies to entity.
/// Returns the target tag (`"e"`, `"o"`, `"l"`).
pub fn parse_r_str(s: &str) -> (&str, heapless::Vec<(&str, &str), 16>) {
    let mut parts = s.splitn(64, ',');
    let target = parts.next().unwrap_or("e");
    let mut pairs: heapless::Vec<(&str, &str), 16> = heapless::Vec::new();
    while let Some(key) = parts.next() {
        let val = parts.next().unwrap_or("");
        let _ = pairs.push((key, val));
    }
    (target, pairs)
}

// ── tf — player death ─────────────────────────────────────────────────────

/// `tf()` — kill player: reset hp/dx/dy, decrement lives, set timers.
/// Returns `(d, ng)` transition timers based on remaining lives.
pub fn tf(player: &mut Entity, ni: &mut i32) -> (i32, i32) {
    player.hp = 0;
    player.dx = 0.0;
    player.dy = -2.0;
    player.g = 0.6;
    *ni -= 1;
    if *ni > 0 { (400, 150) } else { (600, 350) }
}

// ── d3 — collect coin ─────────────────────────────────────────────────────

/// `d3()` — `nz += 1`; returns true if 100th coin (1-up).
pub fn d3(nz: &mut i32, ni: &mut i32) -> bool {
    *nz += 1;
    if *nz >= 100 {
        *nz = 0;
        *ni += 1;
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn k_tile_lookup_in_bounds() {
        let mut nq = [[0u8; NQ_COLS]; NQ_LAYERS];
        nq[1][2] = 42;
        assert_eq!(k(&nq, 16.0, 8.0), 42); // px=16→col2, py=8→row1
    }

    #[test]
    fn k_tile_out_of_bounds_is_zero() {
        let nq = [[0u8; NQ_COLS]; NQ_LAYERS];
        assert_eq!(k(&nq, -1.0, -1.0), 0);
        assert_eq!(k(&nq, 99999.0, 99999.0), 0);
    }

    #[test]
    fn n1_sets_tile() {
        let mut nq = [[0u8; NQ_COLS]; NQ_LAYERS];
        n1(&mut nq, 24.0, 8.0, 7); // col=3, row=1
        assert_eq!(nq[1][3], 7);
    }

    #[test]
    fn to_sign_flag_positive() {
        assert_eq!(to_sign_flag(3.0), 1.0);
        assert_eq!(to_sign_flag(0.0), 0.0);
        assert_eq!(to_sign_flag(-1.0), 0.0);
    }

    #[test]
    fn pico8_sgn_behaviour() {
        assert_eq!(pico8_sgn(5.0), 1.0);
        assert_eq!(pico8_sgn(0.0), 1.0);
        assert_eq!(pico8_sgn(-1.0), -1.0);
    }

    #[test]
    fn n5_toward_player() {
        assert_eq!(n5(10.0, 0.0, 2.0), 2.0);  // a > o → sgn=1
        assert_eq!(n5(0.0, 10.0, 2.0), -2.0); // a < o → sgn=-1
    }

    #[test]
    fn anim_frame_wraps() {
        assert_eq!(anim_frame("a,b,c", 1, 0), "a");
        assert_eq!(anim_frame("a,b,c", 1, 1), "b");
        assert_eq!(anim_frame("a,b,c", 1, 3), "a"); // wraps
    }

    #[test]
    fn parse_r_str_basic() {
        let (target, pairs) = parse_r_str("e,dy,-2,g,.6");
        assert_eq!(target, "e");
        assert_eq!(pairs.len(), 2);
        assert_eq!(pairs[0], ("dy", "-2"));
        assert_eq!(pairs[1], ("g", ".6"));
    }

    #[test]
    fn r_set_field_dy() {
        let mut e = Entity::default();
        r_set_field(&mut e, "dy", "-2");
        assert_eq!(e.dy, -2.0);
    }

    #[test]
    fn points_tiers() {
        assert_eq!(points_for_tier(1), 50);
        assert_eq!(points_for_tier(2), 100);
        assert_eq!(points_for_tier(12), 0);
    }

    #[test]
    fn d3_coin_1up_at_100() {
        let mut nz = 99;
        let mut ni = 3;
        let got_1up = d3(&mut nz, &mut ni);
        assert!(got_1up);
        assert_eq!(nz, 0);
        assert_eq!(ni, 4);
    }
}
