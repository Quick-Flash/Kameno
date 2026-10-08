/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Basic enemies — verbatim port of `balmung.lua`'s `Imp`/`DireImp`
//! (balmung.lua:1316-1417) and `Mino`/`DireMino` (balmung.lua:1418-1514).
//!
//! Also includes `Sentinel`/`DireSentinel` (balmung.lua:1571-1666) and
//! the `Blast`/`LineBlast`/`LineBlast2` machinery they need
//! (balmung.lua:1516-1570) — a warning-line `Effect` that spawns
//! damaging `Blast` `Projectile`s partway through its lifetime.
//!
//! `Dire*` variants aren't separate behaviors — they're the same
//! update/draw logic as their base kind, just constructed with tougher
//! stats (`m.dire` and higher `health`/`dmg`/`val`, a different sprite
//! id). `MobKind::DireImp`/`DireMino`/`DireSentinel` still dispatch to
//! `imp_update`/`mino_update`/`sentinel_update` — only the
//! *constructor* differs (`Sentinel`'s own `dire` flag additionally
//! changes which line-attack variant it fires, since the source itself
//! branches on it there — see `sentinel_update`).

use core::f32::consts::PI;
use supren_no_panic::no_panic;

use crate::rng::XorShift64;

use super::camera::Camera;
use super::effect::{Effect, EffectKind};
use super::mob::{Mob, MobKind, STATE_ATTACK, STATE_IDLE, STATE_WALK};
use super::projectile::{Projectile, ProjectileKind, fire_at_player, projectile_dir};
use super::tic80::Tic80;
use super::util;

// ── Imp / DireImp ────────────────────────────────────────────────────

/// balmung.lua:1316-1328 `Imp(x,y)`'s own-field setup (base `Mob(x,y)`
/// itself is `Mob::new`).
#[no_panic]
pub fn imp_new(x: f32, y: f32, rng: &mut XorShift64) -> Mob {
    let mut m = Mob::new(MobKind::Imp, x, y);
    m.health = 24;
    m.stun_amt = Some(30);
    m.spd = 0.5;
    if rng.one_to(2) == 1 {
        m.val = 5;
    }
    m.dmg = 7;
    m.sp = 336;
    m
}

/// balmung.lua:1407-1416 `DireImp(x,y)` — `Imp(x,y)` with tougher stats.
#[no_panic]
pub fn dire_imp_new(x: f32, y: f32, rng: &mut XorShift64) -> Mob {
    let mut m = imp_new(x, y, rng);
    m.kind = MobKind::DireImp;
    m.dire = true;
    m.health = 60;
    m.val = 20;
    m.dmg = 12;
    m.sp = 384;
    m.spd = 0.75;
    m
}

/// balmung.lua:1329-1387 `Imp.Update` (shared by `DireImp`). Returns a
/// melee `Projectile` the caller should add to the projectile list, if
/// this update fired one.
#[allow(clippy::too_many_arguments)]
#[no_panic]
pub fn imp_update(
    m: &mut Mob,
    tic: &mut impl Tic80,
    frame: u64,
    player_x: f32,
    player_y: f32,
    player_dx: f32,
    player_dy: f32,
    rng: &mut XorShift64,
) -> Option<Projectile> {
    m.base_update(tic, frame);
    let mut spawned = None;
    if m.can_act() {
        m.update_timer();
        if frame.is_multiple_of(30) {
            if m.sees_player(tic, player_x, player_y) {
                if m.state == STATE_IDLE {
                    m.state = STATE_WALK;
                    m.state_timer = rng.range_inclusive(30, 60);
                }
                m.target_x = player_x;
                m.target_y = player_y;
            } else if m.state == STATE_WALK && rng.range_inclusive(1, 100) < 10 {
                m.state = STATE_IDLE;
            }
        }
        if m.state == STATE_WALK {
            if frame.is_multiple_of(20) {
                m.face_point(m.target_x, m.target_y);
            }
            let dist = util::dist1(m.x, m.y, player_x, player_y);
            if dist > 5.0 {
                m.move_around_obstacles(tic, frame, m.spd);
            }
            if dist < 20.0 && m.state_timer <= 0 {
                if m.sees_player(tic, player_x, player_y) {
                    m.target_x = player_x;
                    m.target_y = player_y;
                }
                m.face_point(m.target_x + player_dx * 10.0, m.target_y + player_dy * 10.0);
                m.state = STATE_ATTACK;
                m.state_timer = 20;
            }
        } else if m.state == STATE_ATTACK {
            if m.state_timer == 10 {
                tic.sfx(3);
            }
            if m.state_timer < 10 {
                m.mv(tic, frame, m.dir as i32, 1.0);
            }
            if m.state_timer <= 0 {
                m.state = STATE_WALK;
                m.state_timer = rng.range_inclusive(60, 120);
                m.stun = 20;
                let dir = m.dir as usize & 7;
                let mut attack = projectile_dir(
                    m.x + 2.0 * util::COS[dir],
                    m.y + 2.0 * util::SIN[dir],
                    m.dir,
                    1.0,
                );
                attack.damage = m.dmg;
                attack.life = 5;
                spawned = Some(attack);
            }
        }
    } else if m.state == STATE_ATTACK {
        m.state = STATE_WALK;
    }
    spawned
}

/// balmung.lua:1388-1403 `Imp.Draw` (shared by `DireImp` — only `sp`
/// differs, already baked into the constructor).
#[no_panic]
pub fn imp_draw(m: &Mob, tic: &mut impl Tic80, cam: &Camera, frame: u64) {
    cam.sprc(tic, 321, m.x - 4.0, m.y - 3.0, 0, 1, 0, 0, 1, 1); // ground shadow
    if m.health > 0 {
        let flip = if util::COS[m.dir as usize & 7] < 0.0 {
            1
        } else {
            0
        };
        if m.state == STATE_WALK {
            let f = m.sp + ((frame / 20) % 2) as i32;
            cam.sprc(tic, f, m.x - 4.0, m.y - 6.0, 0, 1, flip, 0, 1, 1);
        } else if m.state == STATE_ATTACK {
            cam.sprc(tic, m.sp + 2, m.x - 4.0, m.y - 6.0, 0, 1, flip, 0, 1, 1);
        } else {
            cam.sprc(tic, m.sp, m.x - 4.0, m.y - 6.0, 0, 1, 0, 0, 1, 1);
        }
    } else {
        cam.sprc(tic, m.sp + 3, m.x - 4.0, m.y - 6.0, 0, 1, 0, 0, 1, 1);
    }
}

// ── Mino / DireMino ──────────────────────────────────────────────────

/// balmung.lua:1418-1430 `Mino(x,y)`'s own-field setup.
#[no_panic]
pub fn mino_new(x: f32, y: f32, rng: &mut XorShift64) -> Mob {
    let mut m = Mob::new(MobKind::Mino, x, y);
    m.health = 40;
    m.stun_amt = Some(30);
    m.dmg = 5;
    m.sp = 352;
    m.asp = 292;
    if rng.one_to(3) == 1 {
        m.val = 10;
    }
    m
}

/// balmung.lua:1506-1514 `DireMino(x,y)` — `Mino(x,y)` with tougher stats.
#[no_panic]
pub fn dire_mino_new(x: f32, y: f32, rng: &mut XorShift64) -> Mob {
    let mut m = mino_new(x, y, rng);
    m.kind = MobKind::DireMino;
    m.dire = true;
    m.sp = 400;
    m.asp = 308;
    m.dmg = 9;
    m.health = 70;
    m.val = 30;
    m
}

/// balmung.lua:1431-1485 `Mino.Update` (shared by `DireMino`).
#[no_panic]
pub fn mino_update(
    m: &mut Mob,
    tic: &mut impl Tic80,
    frame: u64,
    player_x: f32,
    player_y: f32,
    rng: &mut XorShift64,
) -> Option<Projectile> {
    m.base_update(tic, frame);
    let mut spawned = None;
    if m.can_act() {
        m.update_timer();
        let dist = util::dist1(m.x, m.y, player_x, player_y);
        if frame.is_multiple_of(30) {
            if m.sees_player(tic, player_x, player_y) {
                if m.state == STATE_IDLE {
                    m.state = STATE_WALK;
                    m.state_timer = rng.range_inclusive(30, 60);
                }
                m.target_x = player_x;
                m.target_y = player_y;
            } else if m.state == STATE_WALK && rng.range_inclusive(1, 100) < 10 {
                m.state = STATE_IDLE;
            }
        }
        if m.state == STATE_WALK {
            if frame.is_multiple_of(20) {
                m.face_point(m.target_x, m.target_y);
                if dist < 50.0 {
                    m.dir = util::add_angles(m.dir as i32, 4) as u8;
                }
            }
            if dist < 50.0 {
                m.move_around_obstacles(tic, frame, 0.5);
            } else if dist > 80.0 {
                m.move_around_obstacles(tic, frame, 0.25);
            }
            if m.state_timer <= 0 {
                if m.sees_player(tic, player_x, player_y) {
                    m.target_x = player_x;
                    m.target_y = player_y;
                }
                m.state = STATE_ATTACK;
                m.state_timer = 45;
            }
        } else if m.state == STATE_ATTACK {
            m.face_point(player_x, player_y);
            if m.state_timer <= 0 {
                m.state = STATE_WALK;
                m.state_timer = rng.range_inclusive(30, 60);
                if dist < 120.0 {
                    m.stun = 40;
                    let mut attack = fire_at_player(m.x, m.y - 5.0, player_x, player_y, 1.0);
                    attack.sprite = m.asp;
                    attack.damage = m.dmg;
                    attack.life = -1;
                    spawned = Some(attack);
                }
            }
        }
    } else if m.state == STATE_ATTACK {
        m.state = STATE_WALK;
    }
    spawned
}

/// balmung.lua:1486-1502 `Mino.Draw` (shared by `DireMino`).
#[no_panic]
pub fn mino_draw(m: &Mob, tic: &mut impl Tic80, cam: &Camera, frame: u64) {
    cam.sprc(tic, 321, m.x - 4.0, m.y - 3.0, 0, 1, 0, 0, 1, 1); // ground shadow
    if m.health > 0 {
        let flip = if util::COS[m.dir as usize & 7] < 0.0 {
            1
        } else {
            0
        };
        if m.state == STATE_WALK {
            let f = m.sp + ((frame / 20) % 2) as i32;
            cam.sprc(tic, f, m.x - 4.0, m.y - 6.0, 0, 1, flip, 0, 1, 1);
        } else if m.state == STATE_ATTACK {
            cam.sprc(tic, m.sp + 2, m.x - 4.0, m.y - 6.0, 0, 1, flip, 0, 1, 1);
            cam.spr45c(tic, m.asp, m.x - 4.0, m.y - 12.0, 0, 1, 0, m.dir, 1, 1);
        } else {
            cam.sprc(tic, m.sp, m.x - 4.0, m.y - 6.0, 0, 1, 0, 0, 1, 1);
        }
    } else {
        cam.sprc(tic, m.sp + 3, m.x - 4.0, m.y - 6.0, 0, 1, 0, 0, 1, 1);
    }
}

// ── Blast / LineBlast / LineBlast2 (Sentinel's line attack) ─────────

/// balmung.lua:1516-1526 `Blast(x,y)` — a stationary, unblockable
/// impact `Projectile` `LineBlast`/`LineBlast2` spawn along their line.
#[no_panic]
pub fn blast_new(x: f32, y: f32) -> Projectile {
    let mut p = Projectile::new(x, y, 0.0, 0.0);
    p.kind = ProjectileKind::Blast;
    p.life = 17;
    p.w = 8;
    p.h = 8;
    p.can_block = false;
    p
}

/// balmung.lua:1522-1524 `Blast.Draw`.
#[no_panic]
pub fn blast_draw(p: &Projectile, tic: &mut impl Tic80, cam: &Camera) {
    let sprite = 296 - p.life / 6;
    cam.sprc(tic, sprite, p.x - 4.0, p.y - 12.0, 0, 1, 0, 0, 1, 2);
}

/// balmung.lua:1528-1547 `LineBlast(x1,y1,dx,dy,dmg,freq)`.
#[no_panic]
pub fn line_blast_new(x1: f32, y1: f32, dx: f32, dy: f32, dmg: i32, freq: i32) -> Effect {
    let mut e = Effect::new(EffectKind::LineBlast, x1, y1, 80);
    e.dx = dx;
    e.dy = dy;
    e.dmg = dmg;
    e.freq = freq;
    e
}

/// balmung.lua:1533-1545 `LineBlast.Draw`'s pixel-only half — flashes a
/// warning line. The `Blast`-spawning half is [`line_blast_update`],
/// called once per frame from `GameSession::update_effects`. See
/// `curse_draw`'s doc comment (`effect.rs`) for why this split exists.
#[no_panic]
pub fn line_blast_draw(e: &Effect, tic: &mut impl Tic80, cam: &Camera) {
    let d = util::clamp(1.0 - e.life as f32 / 50.0, 0.0, 1.0);
    let d2 = util::clamp(4.0 - e.life as f32 / 20.0, 0.0, 1.0);
    if (e.life / 2) % 2 == 1 {
        tic.line(
            (e.x + e.dx * d - cam.x) as i32,
            (e.y + e.dy * d - cam.y) as i32,
            (e.x + e.dx * d2 - cam.x) as i32,
            (e.y + e.dy * d2 - cam.y) as i32,
            15,
        );
    }
}

/// balmung.lua:1533-1545 `LineBlast.Draw`'s spawn half (from `life<50`
/// on, every `freq` frames spawns a `Blast` walking along the line),
/// hoisted out so it only ever fires once per frame. `tic` is only for
/// `sfx` (a no-op in this project, kept for structural fidelity — see
/// `line_blast_draw`'s own former body).
#[no_panic]
pub fn line_blast_update(e: &Effect, tic: &mut impl Tic80) -> Option<Projectile> {
    let d = util::clamp(1.0 - e.life as f32 / 50.0, 0.0, 1.0);
    if e.life < 50 && e.freq > 0 && e.life % e.freq == 1 {
        let mut b = blast_new(e.x + e.dx * d, e.y + e.dy * d);
        b.damage = e.dmg;
        tic.sfx(10);
        return Some(b);
    }
    None
}

/// balmung.lua:1549-1569 `LineBlast2(x1,y1,dx,dy,dmg)` — `Sentinel`'s
/// `dire` variant: no repeated ticking, one straight volley of `Blast`s
/// along the whole line the instant the warning ends.
#[no_panic]
pub fn line_blast2_new(x1: f32, y1: f32, dx: f32, dy: f32, dmg: i32) -> Effect {
    let mut e = Effect::new(EffectKind::LineBlast2, x1, y1, 55);
    e.dx = dx;
    e.dy = dy;
    e.dmg = dmg;
    e
}

/// balmung.lua:1554-1567 `LineBlast2.Draw`'s pixel-only half — the
/// warning line. The spawn half is [`line_blast2_update`], called once
/// per frame from `GameSession::update_effects`. See `curse_draw`'s doc
/// comment (`effect.rs`) for why this split exists.
#[no_panic]
pub fn line_blast2_draw(e: &Effect, tic: &mut impl Tic80, cam: &Camera) {
    if (e.life / 2) % 2 == 1 {
        tic.line(
            (e.x - cam.x) as i32,
            (e.y - cam.y) as i32,
            (e.x + e.dx - cam.x) as i32,
            (e.y + e.dy - cam.y) as i32,
            6,
        );
    }
}

/// balmung.lua:1554-1567 `LineBlast2.Draw`'s spawn half — `spawn` is
/// called once per `Blast` along the line on the final frame — unlike
/// every other spawn-a-projectile behavior in this phase (which return
/// at most one `Option`), a single `dire` Sentinel volley can spawn
/// several at once, so this needs a callback instead. Hoisted out so
/// it only ever fires once per frame.
#[no_panic]
pub fn line_blast2_update(e: &Effect, tic: &mut impl Tic80, mut spawn: impl FnMut(Projectile)) {
    if e.life == 1 {
        tic.sfx(10);
        let len = util::sqrt(e.dx * e.dx + e.dy * e.dy);
        if len > 0.0 {
            let mut i = 0.0;
            while i <= len {
                let d = i / len;
                let mut b = blast_new(e.x + e.dx * d, e.y + e.dy * d);
                b.damage = e.dmg;
                spawn(b);
                i += 10.0;
            }
        }
    }
}

// ── Sentinel / DireSentinel ──────────────────────────────────────────

/// balmung.lua:1571-1581 `Sentinel(x,y)`'s own-field setup.
#[no_panic]
pub fn sentinel_new(x: f32, y: f32) -> Mob {
    let mut m = Mob::new(MobKind::Sentinel, x, y);
    m.health = 80;
    m.tx1 = m.x;
    m.tx2 = m.x;
    m.ty1 = m.y;
    m.ty2 = m.y;
    m.attackid = 0;
    m.dire = false;
    m.val = 15;
    m
}

/// balmung.lua:1658-1664 `DireSentinel(x,y)` — `Sentinel(x,y)` with
/// tougher stats, and `dire=true` (which `sentinel_update` itself
/// branches on to fire `LineBlast2` instead of `LineBlast`).
#[no_panic]
pub fn dire_sentinel_new(x: f32, y: f32) -> Mob {
    let mut m = sentinel_new(x, y);
    m.kind = MobKind::DireSentinel;
    m.dire = true;
    m.health = 140;
    m.val = 45;
    m
}

/// balmung.lua:1582-1628 `Sentinel.Update` (shared by `DireSentinel`).
/// Returns the `LineBlast`/`LineBlast2` effect to add to the effect
/// list, if this update started an attack windup.
#[no_panic]
pub fn sentinel_update(
    m: &mut Mob,
    tic: &mut impl Tic80,
    frame: u64,
    player_x: f32,
    player_y: f32,
    rng: &mut XorShift64,
) -> Option<Effect> {
    m.base_update(tic, frame);
    let dist = util::dist1(m.x, m.y, player_x, player_y);
    let mut spawned = None;
    if m.can_act() {
        m.update_timer();
        if m.state == STATE_IDLE && dist < 60.0 {
            m.state = STATE_WALK;
            m.dir = rng.range_inclusive(0, 7) as u8;
            m.state_timer = 60;
        }
        if dist > 120.0 {
            m.state = STATE_IDLE;
        }
        if m.state == STATE_WALK {
            m.move_around_obstacles(tic, frame, 0.25);
            if m.state_timer == 0 {
                m.state = STATE_ATTACK;
                m.state_timer = 50;
                tic.sfx(9);
                let dir = rng.float01() * 2.0 * PI;
                let cc = util::cos(dir) * 50.0;
                let ss = util::sin(dir) * 50.0;
                m.tx1 = player_x + cc;
                m.ty1 = player_y + ss;
                m.tx2 = -2.0 * cc;
                m.ty2 = -2.0 * ss;
                spawned = Some(if m.dire {
                    line_blast2_new(m.tx1, m.ty1, m.tx2, m.ty2, 6)
                } else {
                    line_blast_new(m.tx1, m.ty1, m.tx2, m.ty2, 6, 8)
                });
            }
        } else if m.state == STATE_ATTACK && m.state_timer == 0 {
            m.state = STATE_WALK;
            if m.dire && m.attackid == 0 {
                m.state_timer = 1;
                m.attackid = 1;
            } else {
                m.state_timer = rng.range_inclusive(80, 120);
                m.dir = rng.range_inclusive(0, 7) as u8;
                m.attackid = 0;
            }
        }
    }
    spawned
}

/// balmung.lua:1629-1654 `Sentinel.Draw` (shared by `DireSentinel`).
#[no_panic]
pub fn sentinel_draw(m: &Mob, tic: &mut impl Tic80, cam: &Camera, frame: u64) {
    let sp = if m.dire { 416 } else { 368 };
    cam.sprc(tic, 321, m.x - 4.0, m.y - 3.0, 0, 1, 0, 0, 1, 1); // ground shadow
    if m.health > 0 {
        let flip = if util::COS[m.dir as usize & 7] < 0.0 {
            1
        } else {
            0
        };
        if m.state == STATE_WALK {
            let f = sp + ((frame / 20) % 2) as i32;
            cam.sprc(tic, f, m.x - 4.0, m.y - 6.0, 0, 1, flip, 0, 1, 1);
        } else if m.state == STATE_ATTACK {
            cam.sprc(tic, sp + 2, m.x - 4.0, m.y - 6.0, 0, 1, flip, 0, 1, 1);
            if m.state_timer > 40 {
                let d = 5.0 - m.state_timer as f32 / 10.0;
                tic.line(
                    (m.x - cam.x) as i32,
                    (m.y - cam.y) as i32,
                    (m.tx1 + m.tx2 * d - cam.x) as i32,
                    (m.ty1 + m.ty2 * d - cam.y) as i32,
                    6,
                );
            }
        } else {
            cam.sprc(tic, sp, m.x - 4.0, m.y - 6.0, 0, 1, flip, 0, 1, 1);
        }
    } else {
        cam.sprc(tic, sp + 3, m.x - 4.0, m.y - 6.0, 0, 1, 0, 0, 1, 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::balmung::renderer::{Tic80Screen, Tic80State};

    fn clear_tiles(state: &mut Tic80State, x0: i32, y0: i32, x1: i32, y1: i32) {
        let mut w = Tic80Screen::state_only(state);
        for y in y0..=y1 {
            for x in x0..=x1 {
                w.mset(x, y, 0);
            }
        }
    }

    #[test]
    fn imp_new_matches_lua_defaults() {
        let mut rng = XorShift64::new(1);
        let m = imp_new(0.0, 0.0, &mut rng);
        assert_eq!(m.health, 24);
        assert_eq!(m.stun_amt, Some(30));
        assert_eq!(m.spd, 0.5);
        assert_eq!(m.dmg, 7);
        assert_eq!(m.sp, 336);
        assert_eq!(m.kind, MobKind::Imp);
    }

    #[test]
    fn dire_imp_new_has_tougher_stats() {
        let mut rng = XorShift64::new(1);
        let m = dire_imp_new(0.0, 0.0, &mut rng);
        assert_eq!(m.kind, MobKind::DireImp);
        assert!(m.dire);
        assert_eq!(m.health, 60);
        assert_eq!(m.val, 20);
        assert_eq!(m.dmg, 12);
        assert_eq!(m.sp, 384);
        assert_eq!(m.spd, 0.75);
    }

    #[test]
    fn imp_update_idle_becomes_walk_when_it_sees_player() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, -20, -20, 20, 20);
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut rng = XorShift64::new(3);
        let mut m = imp_new(0.0, 0.0, &mut rng);
        assert_eq!(m.state, STATE_IDLE);
        imp_update(&mut m, &mut tic, 0, 30.0, 0.0, 0.0, 0.0, &mut rng);
        assert_eq!(m.state, STATE_WALK);
        assert_eq!((m.target_x, m.target_y), (30.0, 0.0));
    }

    #[test]
    fn imp_update_attacks_when_close_and_timer_elapsed() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, -20, -20, 20, 20);
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut rng = XorShift64::new(3);
        let mut m = imp_new(0.0, 0.0, &mut rng);
        m.state = STATE_WALK;
        m.state_timer = 0;
        m.target_x = 10.0;
        m.target_y = 0.0;
        imp_update(&mut m, &mut tic, 1, 10.0, 0.0, 0.0, 0.0, &mut rng); // dist=10 < 20
        assert_eq!(m.state, STATE_ATTACK);
        assert_eq!(m.state_timer, 20);
    }

    #[test]
    fn imp_update_fires_projectile_at_end_of_attack() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, -20, -20, 20, 20);
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut rng = XorShift64::new(3);
        let mut m = imp_new(0.0, 0.0, &mut rng);
        m.state = STATE_ATTACK;
        m.state_timer = 0;
        let spawned = imp_update(&mut m, &mut tic, 2, 100.0, 100.0, 0.0, 0.0, &mut rng);
        assert!(spawned.is_some());
        let p = spawned.unwrap();
        assert_eq!(p.damage, m.dmg);
        assert_eq!(p.life, 5);
        assert_eq!(m.state, STATE_WALK);
        assert_eq!(m.stun, 20);
    }

    #[test]
    fn imp_update_reverts_to_walk_when_stunned_mid_attack() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, -20, -20, 20, 20);
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut rng = XorShift64::new(3);
        let mut m = imp_new(0.0, 0.0, &mut rng);
        m.state = STATE_ATTACK;
        m.stun = 5; // can't act
        imp_update(&mut m, &mut tic, 0, 100.0, 100.0, 0.0, 0.0, &mut rng);
        assert_eq!(m.state, STATE_WALK);
    }

    #[test]
    fn mino_new_matches_lua_defaults() {
        let mut rng = XorShift64::new(1);
        let m = mino_new(0.0, 0.0, &mut rng);
        assert_eq!(m.health, 40);
        assert_eq!(m.stun_amt, Some(30));
        assert_eq!(m.dmg, 5);
        assert_eq!(m.sp, 352);
        assert_eq!(m.asp, 292);
    }

    #[test]
    fn dire_mino_new_has_tougher_stats() {
        let mut rng = XorShift64::new(1);
        let m = dire_mino_new(0.0, 0.0, &mut rng);
        assert!(m.dire);
        assert_eq!(m.sp, 400);
        assert_eq!(m.asp, 308);
        assert_eq!(m.dmg, 9);
        assert_eq!(m.health, 70);
        assert_eq!(m.val, 30);
    }

    #[test]
    fn mino_update_fires_ranged_attack_at_end_of_attack_when_close() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, -20, -20, 20, 20);
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut rng = XorShift64::new(3);
        let mut m = mino_new(0.0, 0.0, &mut rng);
        m.state = STATE_ATTACK;
        m.state_timer = 0;
        let spawned = mino_update(&mut m, &mut tic, 2, 50.0, 0.0, &mut rng);
        assert!(spawned.is_some());
        let p = spawned.unwrap();
        assert_eq!(p.sprite, m.asp);
        assert_eq!(p.damage, m.dmg);
        assert_eq!(p.life, -1);
    }

    #[test]
    fn mino_update_no_attack_when_too_far() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, -20, -20, 20, 20);
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut rng = XorShift64::new(3);
        let mut m = mino_new(0.0, 0.0, &mut rng);
        m.state = STATE_ATTACK;
        m.state_timer = 0;
        let spawned = mino_update(&mut m, &mut tic, 2, 500.0, 0.0, &mut rng);
        assert!(spawned.is_none());
        assert_eq!(m.state, STATE_WALK);
    }

    fn cam() -> Camera {
        Camera::new(0.0, 0.0)
    }

    #[test]
    fn blast_new_matches_lua_defaults() {
        let p = blast_new(10.0, 20.0);
        assert_eq!(p.kind, ProjectileKind::Blast);
        assert_eq!(p.life, 17);
        assert_eq!(p.w, 8);
        assert_eq!(p.h, 8);
        assert!(!p.can_block);
    }

    #[test]
    fn line_blast_spawns_blast_once_life_drops_below_50_on_freq() {
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut e = line_blast_new(0.0, 0.0, 80.0, 0.0, 6, 8);
        e.life = 49; // 49 % 8 == 1: should spawn
        let spawned = line_blast_update(&e, &mut tic);
        assert!(spawned.is_some());
        assert_eq!(spawned.unwrap().damage, 6);
    }

    #[test]
    fn line_blast_does_not_spawn_before_life_50() {
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut e = line_blast_new(0.0, 0.0, 80.0, 0.0, 6, 8);
        e.life = 79; // still well above the life<50 gate
        assert!(line_blast_update(&e, &mut tic).is_none());
    }

    #[test]
    fn line_blast_draw_never_spawns_regardless_of_life() {
        // Purity check: the pixel-only half must never spawn, matching
        // this project's rendering-overhaul prep (see
        // `project-balmung-draw-side-effects` memory) — safe to call
        // any number of times per frame with no side effect.
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut e = line_blast_new(0.0, 0.0, 80.0, 0.0, 6, 8);
        e.life = 49;
        line_blast_draw(&e, &mut tic, &cam());
        line_blast_draw(&e, &mut tic, &cam());
        assert_eq!(e.life, 49, "draw must never mutate the effect");
    }

    #[test]
    fn line_blast2_spawns_volley_along_line_on_final_frame() {
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut e = line_blast2_new(0.0, 0.0, 30.0, 0.0, 6);
        e.life = 1;
        let mut count = 0;
        let mut all_correct_damage = true;
        line_blast2_update(&e, &mut tic, |p| {
            count += 1;
            all_correct_damage &= p.damage == 6;
        });
        assert!(count > 0);
        assert!(all_correct_damage);
    }

    #[test]
    fn line_blast2_no_volley_before_final_frame() {
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut e = line_blast2_new(0.0, 0.0, 30.0, 0.0, 6);
        e.life = 10;
        let mut count = 0;
        line_blast2_update(&e, &mut tic, |_| count += 1);
        assert_eq!(count, 0);
    }

    #[test]
    fn sentinel_new_matches_lua_defaults() {
        let m = sentinel_new(0.0, 0.0);
        assert_eq!(m.health, 80);
        assert!(!m.dire);
        assert_eq!(m.val, 15);
    }

    #[test]
    fn dire_sentinel_new_has_tougher_stats() {
        let m = dire_sentinel_new(0.0, 0.0);
        assert!(m.dire);
        assert_eq!(m.health, 140);
        assert_eq!(m.val, 45);
    }

    #[test]
    fn sentinel_update_idle_to_walk_when_player_close() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, -20, -20, 20, 20);
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut rng = XorShift64::new(5);
        let mut m = sentinel_new(0.0, 0.0);
        sentinel_update(&mut m, &mut tic, 0, 30.0, 0.0, &mut rng);
        assert_eq!(m.state, STATE_WALK);
        assert_eq!(m.state_timer, 60);
    }

    #[test]
    fn sentinel_update_fires_line_blast_when_not_dire() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, -20, -20, 20, 20);
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut rng = XorShift64::new(5);
        let mut m = sentinel_new(0.0, 0.0);
        m.state = STATE_WALK;
        m.state_timer = 0;
        let spawned = sentinel_update(&mut m, &mut tic, 1, 100.0, 100.0, &mut rng);
        assert_eq!(spawned.unwrap().kind, EffectKind::LineBlast);
        assert_eq!(m.state, STATE_ATTACK);
    }

    #[test]
    fn sentinel_update_fires_line_blast2_when_dire() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, -20, -20, 20, 20);
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut rng = XorShift64::new(5);
        let mut m = dire_sentinel_new(0.0, 0.0);
        m.state = STATE_WALK;
        m.state_timer = 0;
        let spawned = sentinel_update(&mut m, &mut tic, 1, 100.0, 100.0, &mut rng);
        assert_eq!(spawned.unwrap().kind, EffectKind::LineBlast2);
    }

    #[test]
    fn sentinel_update_dire_double_attack_then_normal_cooldown() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, -20, -20, 20, 20);
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut rng = XorShift64::new(5);
        let mut m = dire_sentinel_new(0.0, 0.0);
        m.state = STATE_ATTACK;
        m.state_timer = 0;
        m.attackid = 0;
        // Keep the player within 120px so the unrelated `dist>120 -> IDLE`
        // reset (checked before the attack-completion branch, same as the
        // source's own separate `if` statements) doesn't preempt it.
        sentinel_update(&mut m, &mut tic, 0, 50.0, 0.0, &mut rng);
        assert_eq!(m.state, STATE_WALK);
        assert_eq!(m.state_timer, 1);
        assert_eq!(m.attackid, 1);
    }
}
