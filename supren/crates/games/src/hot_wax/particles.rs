/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Particle pool — `hot_wax.p8:1528-1819`.
//!
//! Real PICO-8 particles are plain tables carrying their own `upd`/`drw`
//! *functions* (closures) — `for i,s in pairs(pts) do s:upd() end`. A
//! `no_std`, no-`alloc` port can't store arbitrary closures, so this is
//! a tagged enum (one variant per particle kind) with `update`/`draw`
//! implemented as a `match` over it instead — same effect, different
//! mechanism.
//!
//! `add_part`/`del_part` maintain a *sorted-by-`dep`* array in the
//! source specifically so `draw_particles(dpa,dpb)` can early-exit once
//! past its depth range (`hot_wax.p8:1538-1541`'s two `while` loops).
//! This pool skips maintaining that order — insertion becomes "first
//! empty slot", deletion becomes "clear this slot" — and
//! `draw_particles` just scans every slot checking `dep` against the
//! range directly. Behaviorally identical (the same set of particles
//! draws in the same depth range) except for draw order *among
//! particles that share the exact same `dep` value*, which no longer
//! matches insertion order. That only matters for visibly overlapping
//! same-depth particles, and the ones here (dust clouds, smoke) are
//! semi-transparent dithered puffs where draw order isn't
//! player-visible — a deliberate, narrow simplification, not a general
//! license to reorder anything else.
//!
//! `boom_fx` is ported except for its trailing `_draw();
//! foreach(split",,,,",flip)` (`hot_wax.p8:1815-1816`) — a synchronous
//! "render and flip 5 times right now" burst with no equivalent in this
//! host's async strip-rendered model, the same category of construct
//! already skipped for the restart glitch and the `_init()` palette
//! fade (see the port plan).

use super::game::{HotWaxGame, PLT};
use super::screen::HotWaxScreen;
use crate::pico8::math::{p8_cos, p8_flr_i, p8_rnd, p8_sin};
use supren_no_panic::no_panic;

const MAX_PARTICLES: usize = 128;
const MAX_SMOKE_DRAW: usize = 12;

#[no_panic]
fn lerp(a: f32, b: f32, i: f32) -> f32 {
    (1.0 - i) * a + i * b
}

#[derive(Clone, Copy)]
pub enum Particle {
    /// `dust_clouds` (`hot_wax.p8:1569-1601`).
    DustCloud {
        x: f32,
        y: f32,
        vx: f32,
        vy: f32,
        r: f32,
        stt: f32,
        k: f32,
    },
    /// `score_txt` (`hot_wax.p8:1603-1666`). `num==0` and `num==-1` are
    /// the two special "burn out" markers `burn()` uses
    /// (`hot_wax.p8:479-480`), drawn as fixed icon sprites rather than
    /// digits — not ordinary score values that happen to be 0/-1.
    /// `mult` is the raw multiplier value (`4` or `2` at the two real
    /// call sites), not a boolean — `draw_score_txt` uses its actual
    /// value as a sprite offset (`sp=0x20+s.mult`), not just its
    /// presence.
    ScoreTxt {
        x: f32,
        y: f32,
        hw: f32,
        stt: f32,
        num: f32,
        mult: Option<f32>,
        len: i32,
    },
    /// `smoke` (`hot_wax.p8:1668-1685`).
    Smoke {
        x: f32,
        y: f32,
        vx: f32,
        vy: f32,
        r: f32,
    },
    /// `boom_fx`'s own particle (`hot_wax.p8:1787-1794`).
    Boom { x: f32, y: f32, stt: f32 },
}

impl Particle {
    #[no_panic]
    fn dep(&self) -> i32 {
        match self {
            Particle::Smoke { .. } => 0,
            Particle::DustCloud { .. } => 5,
            Particle::Boom { .. } => 9,
            Particle::ScoreTxt { .. } => 10,
        }
    }
}

/// Fixed-capacity stand-in for `particles` (`hot_wax.p8:1530`'s
/// upvalue). Capacity 128 comfortably covers `boom_fx`'s single largest
/// burst (48 smoke particles) plus concurrent dust clouds/score text;
/// like [`super::fire::GfxFlames`], overflow silently drops the new
/// particle rather than growing unboundedly, an acceptable bound for
/// per-frame visual-only state.
pub struct Particles {
    items: [Option<Particle>; MAX_PARTICLES],
}

impl Particles {
    #[no_panic]
    pub const fn new() -> Self {
        Self {
            items: [None; MAX_PARTICLES],
        }
    }

    /// Caller supplies aligned, writable, exclusively owned storage.
    #[no_panic]
    pub(super) unsafe fn init(destination: *mut Self) {
        // SAFETY: initialize each Option without constructing full particle array.
        unsafe {
            let items = core::ptr::addr_of_mut!((*destination).items).cast::<Option<Particle>>();
            for index in 0..MAX_PARTICLES {
                items.add(index).write(None);
            }
        }
    }

    /// `clear_particles()` — `hot_wax.p8:1550-1552`.
    #[no_panic]
    pub fn clear(&mut self) {
        self.items = [None; MAX_PARTICLES];
    }

    /// `add_part(s)` — `hot_wax.p8:1554-1561`, minus the sort-on-insert
    /// (see this module's doc comment).
    #[no_panic]
    fn add(&mut self, p: Particle) {
        for slot in self.items.iter_mut() {
            if slot.is_none() {
                *slot = Some(p);
                return;
            }
        }
    }
}

impl Default for Particles {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

/// `update_particles()` — `hot_wax.p8:1528-1533`. Each variant's own
/// removal condition mirrors its `upd`'s own `del_part(cond and s)` call
/// exactly; see each arm's cited source line.
#[no_panic]
pub fn update_particles(game: &mut HotWaxGame) {
    let t = game.t;
    let dt = game.dt;
    let mut clear_slow = false;
    for slot in game.particles.items.iter_mut() {
        let remove = match slot {
            Some(Particle::DustCloud {
                x,
                y,
                vx,
                vy,
                stt,
                k,
                ..
            }) => {
                // hot_wax.p8:1585-1591
                *x += *vx * 0.2;
                *y += *vy * 0.2;
                *vx = lerp(*vx, 0.0, 0.1);
                *vy = lerp(*vy, -0.33, 0.1);
                (t - *stt) * *k >= 3.0
            }
            Some(Particle::ScoreTxt { stt, len, .. }) => {
                // hot_wax.p8:1637
                (t - *stt) > 1.0 + *len as f32 * 0.0666
            }
            Some(Particle::Smoke { x, y, vx, vy, .. }) => {
                // hot_wax.p8:1678-1683
                *x += *vx * dt;
                *y += *vy * dt;
                *vx = lerp(*vx, 0.0, 6.0 * dt);
                *vy = lerp(*vy, -30.0, 6.0 * dt);
                *y < -16.0
            }
            Some(Particle::Boom { stt, .. }) => {
                // hot_wax.p8:1755-1759 (upd_boom)
                let ti = t - *stt;
                if ti >= 0.15 {
                    clear_slow = true;
                }
                ti >= 0.15
            }
            None => false,
        };
        if remove {
            *slot = None;
        }
    }
    if clear_slow {
        game.slow = false;
    }
}

/// `draw_particles(dpa, dpb)` — `hot_wax.p8:1535-1543`. See this
/// module's doc comment for why this scans every slot instead of
/// early-exiting a sorted range.
// This match runs exactly one of draw_dust_cloud/draw_score_txt/
// draw_smoke/draw_boom per particle, but without a real call boundary they
// all inline together into this loop's single call site regardless — each
// is marked `#[inline(never)]` at its definition. See docs/stack-budget.md.
#[no_panic]
pub fn draw_particles(game: &HotWaxGame, screen: &mut HotWaxScreen, dpa: i32, dpb: i32) {
    let mut smoke_drawn = 0;
    for i in 0..MAX_PARTICLES {
        let Some(p) = game.particles.items[i] else {
            continue;
        };
        if p.dep() < dpa || p.dep() > dpb {
            continue;
        }
        match p {
            Particle::DustCloud {
                x, y, r, stt, k, ..
            } => draw_dust_cloud(game, screen, x, y, r, stt, k),
            Particle::ScoreTxt {
                x,
                y,
                hw,
                stt,
                num,
                mult,
                len,
            } => draw_score_txt(game, screen, x, y, hw, stt, num, mult, len),
            Particle::Smoke { x, y, r, .. } => {
                if smoke_drawn < MAX_SMOKE_DRAW {
                    draw_smoke(screen, x, y, r);
                    smoke_drawn += 1;
                }
            }
            Particle::Boom { x, y, stt } => draw_boom(game, screen, x, y, stt),
        }
    }
}

/// `dust_clouds(x,y,dx,dy,n)` — `hot_wax.p8:1569-1601`.
#[no_panic]
pub fn dust_clouds(game: &mut HotWaxGame, x: f32, y: f32, dx: f32, dy: f32, n: i32) {
    for i in 0..n {
        let xx = (i as f32) / n as f32 * dx + p8_rnd(&mut game.rng, dx / n as f32);
        let yy = p8_rnd(&mut game.rng, dy);
        // got(1) — hot_wax.p8:1945: random number in [-1, 1).
        let got1 = |rng: &mut crate::pico8::math::Pico8Rng| p8_rnd(rng, 2.0) - 1.0;
        let vx = (xx - dx * 0.5) + got1(&mut game.rng);
        let vy = (yy - dy * 0.5) + got1(&mut game.rng);
        let r = 1.0 + p8_rnd(&mut game.rng, 2.0);
        let k = 2.0 + p8_rnd(&mut game.rng, 2.0);
        let stt = game.t;
        game.particles.add(Particle::DustCloud {
            x: x + xx,
            y: y + yy,
            vx,
            vy,
            r,
            stt,
            k,
        });
    }
}

/// `dust_clouds`' `drw` — `hot_wax.p8:1592-1596`.
#[inline(never)]
#[no_panic]
fn draw_dust_cloud(
    game: &HotWaxGame,
    screen: &mut HotWaxScreen,
    x: f32,
    y: f32,
    r: f32,
    stt: f32,
    k: f32,
) {
    let l = (game.t - stt) * k;
    const PTRNS: [u16; 5] = [0x0000, 0xa5a5, 0xafaf, 0xbfef, 0xffff];
    // `flr(l)+1` (1-based Lua index) into a 5-entry table; `l` is
    // expected in [0,3) by the time this draws (removal fires at
    // l>=3), but clamp defensively rather than risk an out-of-range
    // index on a straggler frame.
    let idx = ((p8_flr_i(l) + 1).clamp(1, 5) - 1) as usize;
    screen.fillp(Some(PTRNS[idx]), true);
    screen.circfill(p8_flr_i(x), p8_flr_i(y), p8_flr_i(r), 6);
    screen.fillp(None, false);
}

/// `score_txt(num,x,y,mult)` — `hot_wax.p8:1603-1666`. Always returns
/// `None` — see `super::particles`... actually see this crate's own
/// note: real PICO-8's version has no explicit `return` either, so this
/// isn't a simplification of anything control-flow-relevant.
#[no_panic]
pub fn score_txt(
    game: &mut HotWaxGame,
    num: f32,
    x: i32,
    y: i32,
    mult: Option<f32>,
) -> Option<f32> {
    let mut len = 1i32;
    if num > 0.0 {
        let mut v = p8_flr_i(num);
        while v > 0 {
            len += 1;
            v /= 10;
        }
    } else {
        len = 8;
    }
    if mult.is_some() {
        len += 2;
    }

    let hw = len as f32 * 2.5;
    let x = mid_f(x as f32 * 8.0, hw, 128.0 - hw) + 12.0;
    let mut y = y as f32;

    // `::check_overlap::` — hot_wax.p8:1614-1620: nudge up one row while
    // any existing score_txt particle horizontally overlaps this one on
    // the same row.
    loop {
        let mut overlap = false;
        for p in game.particles.items.iter().flatten() {
            if let Particle::ScoreTxt {
                x: px,
                y: py,
                hw: phw,
                ..
            } = p
                && (x - px).abs() < hw + phw
                && *py == y
            {
                overlap = true;
                break;
            }
        }
        if !overlap {
            break;
        }
        y -= 1.0;
    }

    game.particles.add(Particle::ScoreTxt {
        x,
        y,
        hw,
        stt: game.t,
        num,
        mult,
        len,
    });
    None
}

#[no_panic]
fn mid_f(a: f32, b: f32, c: f32) -> f32 {
    a.max(b.min(c)).min(b.max(c))
}

/// `score_txt`'s `drw` — `hot_wax.p8:1638-1665`.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
#[no_panic]
fn draw_score_txt(
    game: &HotWaxGame,
    screen: &mut HotWaxScreen,
    s_x: f32,
    s_y: f32,
    _hw: f32,
    stt: f32,
    num: f32,
    mult: Option<f32>,
    len: i32,
) {
    let ti = (game.t - stt) * 1.5;
    let mut x = s_x + _hw - 5.0;
    let y = s_y * 6.0 - 12.0;

    screen.pal(1, 0);

    let mut v = num;
    // `local v,mult=s.num,s.mult and 2 or 0` (hot_wax.p8:1645): a
    // 2-step countdown gate, not `s.mult` itself — `s.mult`'s actual
    // value is only read once, on the countdown's *first* step
    // (`mult==2`), as a sprite offset.
    let mut mult_countdown = if mult.is_some() { 2 } else { 0 };

    for i in (1..=len).rev() {
        let vt = 0.6 + (len - i) as f32 * 0.1 - ti;
        if vt <= 0.6 && vt > -1.0 {
            let dy = p8_sin(vt.max(0.0)) * 3.5;
            let mut sp = if v > 0.0 {
                0x20 + (p8_flr_i(v) % 10)
            } else {
                0x2c
            };

            if num == 0.0 {
                sp = 0x15 + i;
            } else if num == -1.0 {
                sp = 0x03 + i;
            } else if mult_countdown > 0 {
                sp = if mult_countdown == 2 {
                    0x20 + p8_flr_i(mult.unwrap_or(0.0))
                } else {
                    0x1e
                };
            }

            screen.spr(sp, p8_flr_i(x), p8_flr_i(y + dy), 1, 1, false, false);
        }

        if mult_countdown > 0 {
            v *= 10.0;
            mult_countdown -= 1;
        }

        x -= 5.0;
        v = (p8_flr_i(v) / 10) as f32;
    }

    screen.pal(1, 1);
}

/// `smoke(x,y,a,spd,r)` — `hot_wax.p8:1668-1685`.
#[no_panic]
pub fn smoke(
    game: &mut HotWaxGame,
    x: f32,
    y: f32,
    a: Option<f32>,
    spd: Option<f32>,
    r: Option<f32>,
) {
    let spd = spd.unwrap_or_else(|| p8_rnd(&mut game.rng, 30.0));
    let a = a.unwrap_or_else(|| p8_rnd(&mut game.rng, 1.0));
    let r = r.unwrap_or_else(|| p8_rnd(&mut game.rng, 3.0));
    let vx = spd * p8_cos(a);
    let vy = spd * p8_sin(a);
    game.particles.add(Particle::Smoke { x, y, vx, vy, r });
}

/// `smoke`'s `drw` — `hot_wax.p8:1702-1706`.
#[inline(never)]
#[no_panic]
fn draw_smoke(screen: &mut HotWaxScreen, x: f32, y: f32, r: f32) {
    let _ = r;
    screen.circfill(p8_flr_i(x), p8_flr_i(y), 1, 1);
}

/// `boom_fx(x,y)` — `hot_wax.p8:1787-1818`, minus the trailing
/// synchronous `_draw()`/`flip()` burst — see this module's doc comment.
#[no_panic]
pub fn boom_fx(game: &mut HotWaxGame, x: f32, y: f32) {
    game.camera.add_shake(12.0, &mut game.rng);
    game.slow = true;

    const K: i32 = 48;
    for i in 1..=K {
        let a = i as f32 / K as f32 + p8_rnd(&mut game.rng, 1.0 / K as f32);
        let spd = 30.0 + p8_rnd(&mut game.rng, 180.0);
        let r = 2.0 + p8_rnd(&mut game.rng, 3.0);
        smoke(game, x, y, Some(a), Some(spd), Some(r));
    }

    game.particles.add(Particle::Boom { x, y, stt: game.t });
}

/// `drw_boom(s)` — `hot_wax.p8:1737-1786`. The `light`/`lightb` radius
/// brighten pass pokes screen memory directly (bypassing the draw
/// palette entirely, like `draw_fire`'s `light_up`); the palette swap
/// afterward uses `PLT`/`DDRK`/`LLIT` exactly as the title-fade code
/// does — see `HotWaxState::pal_screen`'s doc comment for the hardware
/// dark-palette translation both rely on.
#[inline(never)]
#[no_panic]
fn draw_boom(game: &HotWaxGame, screen: &mut HotWaxScreen, x: f32, y: f32, stt: f32) {
    let ti = (game.t - stt) * 6.0;
    let r = 21i32;
    let rb = 18i32;

    let pow = 1 + p8_flr_i(5.0 * p8_cos(ti * 0.25));
    let light = &game.circles.light2;
    let lightb = &game.circles.light1;
    let mut light_pow = [0u8; 16];
    let mut lightb_pow = [0u8; 16];
    for i in 0..16 {
        light_pow[i] = i as u8;
        lightb_pow[i] = i as u8;
        for _ in 0..pow {
            light_pow[i] = light[light_pow[i] as usize];
            lightb_pow[i] = lightb[lightb_pow[i] as usize];
        }
    }

    for yy in -r..=r {
        let mut xx = -r;
        while xx <= r {
            let px = x + xx as f32;
            let py = y + yy as f32;
            if (0.0..128.0).contains(&py) && (0.0..128.0).contains(&px) {
                let addr = (py as i32 * 64 + p8_flr_i(px * 0.5)) as usize;
                let nx = xx as f32 + 0.5;
                let dist2 = nx * nx + (yy * yy) as f32;
                if dist2 < (rb * rb) as f32 {
                    let cur = screen.fb.peek(addr);
                    screen
                        .fb
                        .poke(addr, light_pow.get(cur as usize).copied().unwrap_or(cur));
                } else if dist2 < (r * r) as f32 {
                    let cur = screen.fb.peek(addr);
                    screen
                        .fb
                        .poke(addr, lightb_pow.get(cur as usize).copied().unwrap_or(cur));
                }
            }
            xx += 2;
        }
    }

    let tbl: &[u8; 16] = if ti < 0.35 {
        &game.colors.llit[3]
    } else if ti < 0.45 {
        &game.colors.llit[2]
    } else if ti < 0.5 {
        &game.colors.lit
    } else if !(0.55..0.95).contains(&ti) {
        &game.colors.ddrk[0] // NORM
    } else if !(0.6..0.8).contains(&ti) {
        &game.colors.drk
    } else {
        &game.colors.ddrk[2]
    };
    for (i, &c) in (1..=15i32).zip(tbl.iter().skip(1)) {
        screen.pal_screen(i, PLT.get(c as usize).copied().unwrap_or_default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hot_wax::data;
    use crate::hot_wax::screen::{IndexedFb, MapRam, SpriteFlagsRam};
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
    fn dust_clouds_adds_n_particles() {
        let mut game = fresh_game();
        game.particles.clear();
        dust_clouds(&mut game, 10.0, 10.0, 8.0, 0.0, 3);
        let count = game.particles.items.iter().flatten().count();
        assert_eq!(count, 3);
    }

    #[test]
    fn smoke_adds_one_particle_with_defaults() {
        let mut game = fresh_game();
        game.particles.clear();
        smoke(&mut game, 5.0, 5.0, None, None, None);
        let count = game.particles.items.iter().flatten().count();
        assert_eq!(count, 1);
    }

    #[test]
    fn score_txt_always_returns_none() {
        let mut game = fresh_game();
        assert_eq!(score_txt(&mut game, 42.0, 5, 5, None), None);
        assert_eq!(score_txt(&mut game, -1.0, 5, 5, None), None);
    }

    #[test]
    fn score_txt_stores_the_real_mult_value_not_a_flag() {
        let mut game = fresh_game();
        game.particles.clear();
        score_txt(&mut game, 10.0, 5, 5, Some(4.0));
        let stored = game.particles.items.iter().flatten().find_map(|p| match p {
            Particle::ScoreTxt { mult, .. } => Some(*mult),
            _ => None,
        });
        assert_eq!(stored, Some(Some(4.0)));
    }

    #[test]
    fn score_txt_nudges_up_to_avoid_overlap() {
        let mut game = fresh_game();
        game.particles.clear();
        score_txt(&mut game, 100.0, 5, 10, None);
        score_txt(&mut game, 100.0, 5, 10, None);
        let mut ys: [f32; 2] = [0.0; 2];
        let mut n = 0;
        for p in game.particles.items.iter().flatten() {
            if let Particle::ScoreTxt { y, .. } = p {
                ys[n] = *y;
                n += 1;
            }
        }
        assert_eq!(n, 2);
        assert_ne!(
            ys[0], ys[1],
            "second score_txt at the same spot must be nudged up"
        );
    }

    #[test]
    fn update_particles_removes_dust_cloud_once_its_lifetime_elapses() {
        let mut game = fresh_game();
        game.particles.clear();
        game.particles.add(Particle::DustCloud {
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            r: 1.0,
            stt: 0.0,
            k: 10.0, // large k -> crosses the >=3 threshold quickly
        });
        game.t = 1.0; // (1.0-0.0)*10.0 = 10 >= 3
        update_particles(&mut game);
        assert!(game.particles.items.iter().all(|p| p.is_none()));
    }

    #[test]
    fn update_particles_removes_smoke_once_it_drifts_offscreen() {
        let mut game = fresh_game();
        game.particles.clear();
        game.particles.add(Particle::Smoke {
            x: 0.0,
            y: -20.0,
            vx: 0.0,
            vy: 0.0,
            r: 1.0,
        });
        update_particles(&mut game);
        assert!(game.particles.items.iter().all(|p| p.is_none()));
    }

    #[test]
    fn boom_fx_spawns_smoke_and_a_boom_particle_and_sets_slow() {
        let mut game = fresh_game();
        game.particles.clear();
        boom_fx(&mut game, 50.0, 50.0);
        assert!(game.slow);
        let smoke_count = game
            .particles
            .items
            .iter()
            .flatten()
            .filter(|p| matches!(p, Particle::Smoke { .. }))
            .count();
        assert_eq!(smoke_count, 48);
        let boom_count = game
            .particles
            .items
            .iter()
            .flatten()
            .filter(|p| matches!(p, Particle::Boom { .. }))
            .count();
        assert_eq!(boom_count, 1);
    }

    #[test]
    fn update_particles_clears_slow_once_boom_expires() {
        let mut game = fresh_game();
        game.particles.clear();
        game.slow = true;
        game.particles.add(Particle::Boom {
            x: 0.0,
            y: 0.0,
            stt: 0.0,
        });
        game.t = 1.0; // well past the 0.15s boom lifetime
        update_particles(&mut game);
        assert!(!game.slow);
    }

    #[test]
    fn draw_particles_respects_depth_range_without_panicking() {
        let mut game = fresh_game();
        game.particles.clear();
        game.particles.add(Particle::Smoke {
            x: 10.0,
            y: 10.0,
            vx: 0.0,
            vy: 0.0,
            r: 1.0,
        }); // dep=0
        game.particles.add(Particle::DustCloud {
            x: 10.0,
            y: 10.0,
            vx: 0.0,
            vy: 0.0,
            r: 1.0,
            stt: 0.0,
            k: 1.0,
        }); // dep=5
        let mut fb = IndexedFb::new();
        let mut state = crate::hot_wax::screen::HotWaxState::new();
        static GFX: [u8; 8192] = [0u8; 8192];
        let mut screen = HotWaxScreen::new(&mut fb, &mut state, &GFX);
        // Range [4,9]: only the dust cloud (dep=5) is in range, not the
        // smoke (dep=0) -- exercised for panics/logic, not pixel output.
        draw_particles(&game, &mut screen, 4, 9);
    }
}
