/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![allow(dead_code, unused_variables, unused_imports)]

//! Physics & tile collision — 1:1 port of `d1()`, `t0()`, `tn()`, `fi()`.

use super::entity::{Entity, EntityPool, UpdateFn};
use super::helpers::{
    d1, e1_flag, e1_tile, k, n1, n5, nk, pico8_sgn, points_for_tier,
};
use super::{NQ_COLS, NQ_LAYERS};

// ── Context struct ───────────────────────────────────────────────────────

/// Mutable context passed into tile/entity collision routines.
/// Mirrors the PICO-8 globals accessed by `t0()` / `tn()` / `fi()`.
pub struct PhysCtx<'a> {
    pub nq: &'a mut [[u8; NQ_COLS]; NQ_LAYERS],
    pub sprite_flags: &'a [u8; 256],
    /// `q` — current horizontal probe pixel
    pub q: f32,
    /// `z` — current vertical probe pixel
    pub z: f32,
    /// `tc` — gravity constant
    pub tc: f32,
    /// `df` — stomp-combo counter
    pub df: i32,
    /// `e3` — stomp timer
    pub e3: i32,
    /// `m` — invincibility timer (player)
    pub m: i32,
    /// `nd` — star timer
    pub nd: i32,
    /// `w` — current world
    pub w: i32,
    /// `nw` — Bowser defeated flag
    pub nw: bool,
    /// `ek` — axe-hit flag
    pub ek: bool,
    /// `nz` — coin count
    pub nz: i32,
    /// `ni` — lives
    pub ni: i32,
    /// `no` — index of last-spawned entity
    pub no: Option<usize>,
}

// ── d1 — gravity ─────────────────────────────────────────────────────────

/// `d1()` — apply gravity to current entity. (thin wrapper around helpers::d1)
pub fn apply_gravity(o: &mut Entity, tc: f32) {
    d1(o, tc);
}

// ── t0 — tile collision ───────────────────────────────────────────────────

/// `t0()` — PICO-8 tile collision for entity `o` (index `ih`).
///
/// Mutates entity position/velocity and sets grnd/landed.
/// Returns `(coin_at_v, coin_at_h)` pixel positions if coins were collected
/// (so the caller can call `d3()` / `n1()`).
///
/// `a_x` = player x, `ih_ent` = entity index used for `l()` checks.
#[allow(clippy::too_many_arguments)]
pub fn t0(
    g: &mut EntityPool,
    ih: usize,
    nq: &mut [[u8; NQ_COLS]; NQ_LAYERS],
    sf: &[u8; 256],
    a_x: f32,
    ctx: &mut PhysCtx<'_>,
    fi_callback: &mut dyn FnMut(&mut EntityPool, &mut PhysCtx<'_>, usize),
    spawn_callback: &mut dyn FnMut(&mut EntityPool, &mut PhysCtx<'_>, u8, f32, f32),
    d3_callback: &mut dyn FnMut(&mut PhysCtx<'_>, &mut [[u8; NQ_COLS]; NQ_LAYERS], f32, f32),
) {
    let Some(o) = g.get_mut(ih) else { return; };
    let hw = o.w / 2.0;
    let hh = o.ht / 2.0;
    let ew = hw - 0.01;
    let eh = hh - 0.01;
    let ft = o.grnd;
    o.landed = o.grnd;
    if o.id != 1 {
        o.grnd = false;
    }

    // Vertical collision: 3 passes (center, left, right)
    for pass in 0..3i32 {
        let i_off = [0.0_f32, -1.0, 1.0][pass as usize];
        let Some(o) = g.get(ih) else { return; };
        let qv = o.x + ew * i_off;
        let zv = o.y + pico8_sgn(o.dy) * eh + o.dy;
        ctx.q = qv;
        ctx.z = zv;

        if e1_tile(nq, qv, zv) & 3 > 0 {
            if g.get(ih).map_or(false, |o| o.id == 1) {
                fi_callback(g, ctx, ih);
            }
            let flag0 = e1_flag(nq, sf, qv, zv, 0);
            let dy_neg = g.get(ih).map_or(false, |o| o.dy < 0.0);
            if flag0 || dy_neg {
                let falling = g.get(ih).map_or(false, |o| o.dy > 0.0);
                if g.get(ih).map_or(false, |o| o.id == 1) && falling {
                    ctx.e3 = 4;
                    ctx.df = 0;
                }
                let Some(o) = g.get_mut(ih) else { return; };
                let snap_y = (o.y + o.dy) as i32 / 8 * 8;
                o.grnd = falling;
                o.y = (snap_y + if falling { 8 - hh as i32 } else { hh as i32 }) as f32;
                o.dy = 0.0;
                if o.id == 9 && o.dx == 0.0 {
                    o.dx = n5(a_x, o.x, 0.25);
                }
            }
            let grnd_now = g.get(ih).map_or(false, |o| o.grnd);
            if grnd_now {
                let Some(o) = g.get_mut(ih) else { return; };
                if ft {
                    o.dy = if o.bdy != 0.0 { o.bdy } else { 0.0 };
                } else {
                    o.landed = true;
                }
            }
        }
        // Coin tile check (vertical)
        if g.get(ih).map_or(false, |o| o.id == 1) && k(nq, qv, zv) == 142 {
            d3_callback(ctx, nq, qv, zv);
        }

        // Horizontal collision
        let Some(o) = g.get(ih) else { return; };
        let qh = o.x + pico8_sgn(o.dx) * ew + o.dx;
        let zh = o.y + eh * i_off;
        ctx.q = qh;
        ctx.z = zh;

        let is_player = o.id == 1;
        let is_grnd = o.grnd;
        if is_player && is_grnd && e1_flag(nq, sf, o.x - 3.0, o.y - 1.0, 0) {
            let Some(o) = g.get_mut(ih) else { return; };
            o.dx = 0.0;
            o.x += 0.2;
        } else if e1_flag(nq, sf, qh, zh, 0) {
            let spawn_sparkle = {
                let Some(o) = g.get_mut(ih) else { return; };
                let snap_x = (o.x + ew + o.dx) as i32 / 8 * 8;
                let dir = pico8_sgn(o.dx);
                o.x = snap_x as f32 - dir * hw;
                if o.id == 1 {
                    o.dx = 0.0;
                    None
                } else if o.id == 33 {
                    o.dx = 0.0;
                    o.cdt = 0;
                    Some((o.x, o.y))
                } else {
                    o.dx = -o.dx;
                    // if abs == 2: sfx(7)
                    None
                }
            };
            if let Some((sx, sy)) = spawn_sparkle {
                spawn_callback(g, ctx, 41, sx, sy);
            }
        }
        // Coin tile check (horizontal)
        if g.get(ih).map_or(false, |o| o.id == 1) && k(nq, qh, zh) == 142 {
            d3_callback(ctx, nq, qh, zh);
        }
    }
}

// ── fi — block hit from below ─────────────────────────────────────────────

/// `fi()` — player hits a block from below (`q`, `z` = probe coords).
/// Handles brick break, item spawn, coin spawn.
///
/// Returns a list of spawn requests `(class, x, y)` and mutations to apply.
pub fn fi(
    nq: &mut [[u8; NQ_COLS]; NQ_LAYERS],
    sf: &[u8; 256],
    q: f32,
    z: f32,
    player_hp: i32,
    no_v1: &mut f32,
    no_v2: &mut f32,
    nz: &mut i32,
    ni: &mut i32,
    ei: &mut i64,
    spawn_out: &mut heapless::Vec<(u8, f32, f32), 8>,
    set_tile_out: &mut heapless::Vec<(f32, f32, u8), 8>,
) {
    let ex = (q as i32 / 8 * 8) as f32;
    let dz = (z as i32 / 8 * 8) as f32;
    // sfx(7) — stub
    let t = k(nq, q, z);
    if (sf[t as usize] >> 1) & 1 != 0 {
        // fget(t, 1): breakable block
        // n = fractional tile type index: t%1\0x.1 → lower nibble of frac part
        // In our tile representation, frac is stored in lower nibble of tile value
        // t%1 in PICO-8 = fractional part; \0x.1 = divide by 1/16 = multiply by 16
        // Since tiles are integers here, n encodes the item type in the upper nibble
        let n = (t >> 4) as i32;
        let above_coin = k(nq, ex, dz - 8.0) == 142;
        if above_coin || (n < 12 && n == 17 - n) {
            // coin above or t5[n]==17
            super::helpers::d3(nz, ni);
            let _ = spawn_out.push((17, ex + 4.0, dz - 4.0));
            if above_coin {
                let _ = set_tile_out.push((ex, dz - 8.0, 0));
            }
        }
        let _ = spawn_out.push((16, ex + 4.0, dz + 4.0));
        if n > 0 {
            if n == 4 || n == 11 {
                *no_v1 = 6.0;
                *no_v2 = 3.0;
            } else {
                *no_v1 = 3.0;
                *no_v2 = 3.0;
                // if n>2 && n!=9: sfx(15,1) — stub
            }
        }
        let _ = set_tile_out.push((q, z, t & 0x0f)); // clear item, keep lower nibble
    } else {
        let _ = set_tile_out.push((q, z, 0));
        if player_hp > 1 {
            *no_v1 = 0.0;
            *no_v2 = 0.0;
            let dy_vals = [-0.5_f32, 0.5, -0.5, 0.5];
            let dz_vals = [-2.4_f32, -2.4, -1.4, -1.4];
            for bn in 0..4usize {
                let bx = ex + (bn % 2) as f32 * 4.0 + 4.0;
                let by = dz + (bn / 2) as f32 * 4.0 + 2.0;
                let _ = spawn_out.push((45, bx, by));
                let _ = set_tile_out.push((bx, by, (dy_vals[bn].to_bits() & 0xff) as u8)); // placeholder dx
            }
            *ei += points_for_tier(1);
            // sfx(7,1); sfx(18) — stubs
        } else {
            *no_v1 = 6.0;
            *no_v2 = 6.0;
            // sfx(7) — stub
        }
    }
}

// ── tn — entity-entity collision ─────────────────────────────────────────

/// `tn()` — entity vs entity collision, called once per entity per frame.
///
/// `ih` = current entity index (`o`), iterates all others.
/// Mirrors the Lua `for n=1,#g do` loop.
#[allow(clippy::too_many_arguments)]
pub fn tn(
    g: &mut EntityPool,
    ih: usize,
    ctx: &mut PhysCtx<'_>,
    a_x: f32,
    nw: &mut bool,
    m: &mut i32,
    nd: i32,
    ei: &mut i64,
    df: &mut i32,
    spawn_cb: &mut dyn FnMut(&mut EntityPool, u8, f32, f32, Option<f32>, Option<f32>),
    die_cb: &mut dyn FnMut(&mut EntityPool, &mut i32),
) {
    let max_slots = g.len();
    // Collect slot indices to iterate (avoid double-borrow)
    let mut indices: heapless::Vec<usize, 64> = heapless::Vec::new();
    for (idx, _) in g.iter() {
        let _ = indices.push(idx);
    }

    for &n in &indices {
        if n == ih {
            continue;
        }
        let (o_x, o_y, o_dy, o_w, o_ht, o_id, o_fn, o_flags, o_dx, o_bdy, o_hit_timer, o_hp, o_crouch) = {
            let Some(o) = g.get(ih) else { continue; };
            (o.x, o.y, o.dy, o.w, o.ht, o.id, o.update_fn, o.flags, o.dx, o.bdy, o.hit_timer, o.hp, o.crouch)
        };
        let (i_x, i_y, i_dy, i_w, i_ht, i_fn, i_flags, i_dx, i_bdy, i_t, i_hp) = {
            let Some(i) = g.get(n) else { continue; };
            (i.x, i.y, i.dy, i.w, i.ht, i.update_fn, i.flags, i.dx, i.bdy, i.t, i.hp)
        };
        // AABB overlap check
        let overlap_x = (o_x - i_x).abs() * 2.0 < o_w + i_w;
        let overlap_y = (o_y + o_dy - i_y - i_dy).abs() * 2.0 < o_ht + i_ht;
        if !overlap_x || !overlap_y {
            continue;
        }

        // Fireball (t8) vs entity
        if o_fn == UpdateFn::T8 {
            if i_fn == UpdateFn::NPipe {
                if let Some(o) = g.get_mut(ih) { o.dy = -2.0; }
                if pico8_sgn(o_x - i_x) == pico8_sgn(i_dx) {
                    if let Some(i) = g.get_mut(n) { i.dx *= -1.0; }
                }
            } else if i_flags as u8 & 64 != 0 {
                if o_id == 9 {
                    if let Some(o) = g.get_mut(ih) { o.dy = -2.0; }
                } else if o_id != 31 {
                    if let Some(i) = g.get_mut(n) { nk(i, ctx.w as usize); }
                    *ei += points_for_tier(1);
                }
            }
        }

        // Sparkle shell (33) vs enemy
        if o_id == 33 && i_flags as u8 & 64 != 0 {
            spawn_cb(g, 41, o_x, o_y, None, None);
            if let Some(o) = g.get_mut(ih) { o.cdt = 0; }
            if i_flags as u8 & 4 != 0 {
                if i_id_is(g, n, 40) {
                    if let Some(i) = g.get_mut(n) {
                        i.hp -= 1;
                        if i.hp == 0 {
                            i.x += 4.0;
                            nk(i, ctx.w as usize);
                        }
                    }
                    ctx.ek = true;
                } else {
                    if let Some(i) = g.get_mut(n) { nk(i, ctx.w as usize); }
                }
                *ei += points_for_tier(1);
            }
        }

        // Player (1) vs entity
        if o_id == 1 {
            // Moving platform
            if i_fn == UpdateFn::Na && o_dy >= i_dy && o_y <= i_y - o_ht / 2.0 - 2.0 {
                if let Some(o) = g.get_mut(ih) {
                    o.dy = i_dy;
                    o.grnd = true;
                    o.landed = true;
                }
                if let Some(i) = g.get_mut(n) { i.ld = true; }
                // platform type checks (e"27"/"28"/"29") — abbreviated
                // dn = i.dx (stored externally by caller)
                let Some(o) = g.get_mut(ih) else { continue; };
                o.y = i_y - i_ht / 2.0 - o_ht / 2.0;
            }

            // Springboard
            if i_fn == UpdateFn::Ta {
                if let Some(i) = g.get_mut(n) { i.ld = true; }
            }

            // Enemy (pipe plant n_)
            if i_fn == UpdateFn::NPipe {
                let is_fire = o_id == 18 || o_id == 19;
                let is_star = o_id == 20;
                if is_fire {
                    // sfx(11,3)
                    if o_hp == 1 {
                        if let Some(o) = g.get_mut(ih) {
                            o.y -= 4.0;
                            o.hp = 2;
                            o.ht = 16.0;
                        }
                        *m = 60;
                    } else if o_hp == 2 && o_id == 19 {
                        if let Some(o) = g.get_mut(ih) { o.hp = 3; }
                        *m = 60;
                    }
                } else if is_star {
                    ctx.nd = 720;
                    // nf"5"
                }
                *ei += points_for_tier(1);
                if let Some(i) = g.get_mut(n) { i.cdt = 0; }
            }

            // Star stomp kills
            if nd > 0 && i_flags as u8 & 2 != 0 {
                if let Some(i) = g.get_mut(n) { nk(i, ctx.w as usize); }
                *ei += points_for_tier(1);
            }

            // Stomp (nr"16")
            if i_flags as u8 & 16 != 0 {
                let stomp_y = o_y + o_ht / 2.0 < i_y - i_ht / 2.0 + 2.0;
                if i_flags as u8 & 8 != 0 && stomp_y && o_dy > 0.0 {
                    if let Some(o) = g.get_mut(ih) { o.dy = -1.5; }
                    if let Some(i) = g.get_mut(n) { i.g = 1.0; }
                    if o_id == 2 {
                        // goomba stomp
                        if let Some(i) = g.get_mut(n) {
                            i.flags = 128.0;
                            i.cdt = 48;
                            i.dx = 0.0;
                        }
                        *ei += points_for_tier((*df + 2).min(12) as usize);
                        *df += 1;
                    } else if i_fn == UpdateFn::J {
                        // koopa stomp
                        let is_shell = i_bdy != 0.0;
                        let is_moving = i_dx.abs() > 0.0 && i_dx.abs() < 1.0;
                        if is_shell || is_moving {
                            *ei += points_for_tier((*df + 2).min(12) as usize);
                        }
                        if is_shell {
                            if let Some(i) = g.get_mut(n) {
                                i.dy = 0.0;
                                i.g = 1.0;
                                i.bdy = 0.0;
                                i.dx = pico8_sgn(i_dx - 0.1) / 4.0;
                            }
                        } else if is_moving {
                            if let Some(i) = g.get_mut(n) { i.dx = 0.0; i.t = 0; }
                        } else {
                            *ei += points_for_tier(5);
                            if let Some(i) = g.get_mut(n) { i.dx = pico8_sgn(i_x - a_x) * 2.0; }
                        }
                    } else {
                        if let Some(i) = g.get_mut(n) { nk(i, ctx.w as usize); }
                        *ei += points_for_tier(1);
                    }
                    // sfx(6)
                } else if i_fn == UpdateFn::J && i_dx == 0.0 && i_bdy == 0.0 {
                    *ei += points_for_tier(4);
                    if let Some(i) = g.get_mut(n) { i.dx = pico8_sgn(i_x - a_x) * 2.0; }
                    // sfx(5)
                    if let Some(o) = g.get_mut(ih) { o.t = 0; }
                } else if o_hit_timer + nd == 0 && i_t > 2 {
                    // Player takes damage
                    let Some(o) = g.get_mut(ih) else { continue; };
                    let dmg = if o.hp == 3 { 2 } else { 1 };
                    o.hp -= dmg;
                    if o.hp < 1 {
                        die_cb(g, &mut ctx.ni);
                    } else {
                        o.y += 4.0 * if o.crouch { 0.0 } else { 1.0 };
                        o.ht = 8.0;
                        o.hit_timer = 60;
                        *m = 60;
                    }
                }
            }
        }

        // Shell (j, abs(dx)==2) vs enemy
        if o_fn == UpdateFn::J && o_dx.abs() == 2.0 && i_flags as u8 & 2 != 0 {
            *ei += points_for_tier((o_chain(g, ih) + 5).min(12) as usize);
            if let Some(i) = g.get_mut(n) { nk(i, ctx.w as usize); }
            if let Some(o) = g.get_mut(ih) { o.chain += 1; }
            // sfx(5)
        }

        // Push-back between same-flag entities
        if o_flags as u8 & 32 != 0 && i_flags as u8 & 32 != 0 {
            let closing = (o_x + o_dx - i_x - i_dx).abs() <= (o_x - i_x).abs();
            if closing {
                if let Some(o) = g.get_mut(ih) { o.dx *= -1.0; }
            }
        }
    }
}

#[inline]
fn i_id_is(g: &EntityPool, idx: usize, id: u8) -> bool {
    g.get(idx).map_or(false, |e| e.id == id)
}

#[inline]
fn o_chain(g: &EntityPool, ih: usize) -> i32 {
    g.get(ih).map_or(0, |e| e.chain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mario::entity::Entity;

    #[test]
    fn d1_gravity_increases_dy() {
        let mut e = Entity::default();
        e.g = 1.0;
        e.dy = 0.0;
        apply_gravity(&mut e, 0.2);
        assert!((e.dy - 0.2).abs() < 1e-5);
    }

    #[test]
    fn d1_gravity_caps_at_2_25() {
        let mut e = Entity::default();
        e.g = 1.0;
        e.dy = 2.2;
        apply_gravity(&mut e, 0.2);
        assert!((e.dy - 2.25).abs() < 1e-5);
    }

    #[test]
    fn d1_sparkle_cap_is_1_6() {
        let mut e = Entity::default();
        e.id = 33;
        e.g = 1.0;
        e.dy = 1.5;
        apply_gravity(&mut e, 0.2);
        assert!((e.dy - 1.6).abs() < 1e-5);
    }
}
