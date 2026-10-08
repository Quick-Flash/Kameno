/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Bosses — verbatim port of `balmung.lua`'s `Golem`/`GolemBoss`
//! (balmung.lua:1666-1839), `ArcherBoss` (balmung.lua:1914-2035, plus
//! the `Leaf`/`Crosshair`/`PlayerCrosshair`/`RisingArrow`/
//! `FallingArrow`/`ArrowBarrage` effects it fires, balmung.lua:1841-1912),
//! `ArcaneBoss` (balmung.lua:2051-2188, plus `LerpProj`,
//! balmung.lua:2037-2049), and `Siegfried` (balmung.lua:2190-2324).
//!
//! **Global side effects, deferred to phase 7** (same reasoning as
//! `Mob::prevent_spawning` not owning the save-data bitset): every boss
//! aggroing/dying touches session-level state that doesn't exist as a
//! Rust type yet — the tracked `boss` mob (HUD health bar/name),
//! `LockRoom`/`UnlockRoom`, `LockCamera` (Golem only), `music`,
//! `cutscene`, `StartDialog`, `EndGame` (Siegfried only). Each
//! `*_update` here returns a [`BossTransition`] describing what changed
//! this call instead of mutating any of that directly; the phase-7 game
//! loop applies it.
//!
//! **Spawning**: a single boss update/draw call can spawn *several*
//! projectiles/effects at once (Golem's attack-id 3 fires 8 `Blast`s in
//! a ring; `ArrowBarrage`'s `Draw` fires a new `FallingArrow` every 12
//! frames) — every function that can spawn more than one thing takes
//! `FnMut` callbacks instead of returning `Option<T>` (`enemies.rs`'s
//! `line_blast2_draw` already established this for the same reason).
//!
//! **`ArcaneBoss`'s `peek(0x13ffc)`/`peek(0x13ffe)` check**
//! (balmung.lua:2073-2074, testing whether a specific music channel has
//! finished playing) has no equivalent here — `Tic80::peek` is scoped
//! to just the palette range (see `tic80.rs`'s module doc), and audio is
//! always a no-op in this project regardless, so there's no real music
//! state to check. Treated as always-false (documented at the call
//! site) — it only gates an extra `music(1)` call anyway, harmless to
//! skip if it never fires.

use core::f32::consts::PI;
use supren_no_panic::no_panic;

use crate::rng::XorShift64;

use super::camera::Camera;
use super::effect::{Effect, EffectKind};
use super::enemies::{blast_new, line_blast_new, line_blast2_new};
use super::mob::{Mob, MobKind, STATE_ATTACK, STATE_DYING, STATE_IDLE, STATE_WALK};
use super::projectile::{Projectile, fire_at_player, fire_at_point, projectile_dir};
use super::tic80::Tic80;
use super::util;

/// A room rectangle in tile coordinates: `(left, up, right, down)` —
/// matches `LockRoom(l,u,r,d)`'s own parameter order (balmung.lua:2328).
pub type RoomRect = (i32, i32, i32, i32);

/// Global game-state changes a boss's update wants the phase-7 game
/// loop to apply — see the module doc comment.
#[derive(Clone, Copy, Debug, Default)]
pub struct BossTransition {
    /// This mob just became the tracked boss fight.
    pub aggro: bool,
    pub lock_room: Option<RoomRect>,
    /// Golem only.
    pub lock_camera: Option<(f32, f32)>,
    pub music_track: Option<i32>,
    /// The fight just ended — unlock whatever `aggro` locked:
    /// - `Some(true)` = boss defeated (death cutscene, victory music,
    ///   and persist-defeated, matching `savedtiles`' `GolemBoss`/
    ///   `ArcherBoss`/`ArcaneBoss` entries — Siegfried isn't in that
    ///   set, see `end_game` instead).
    /// - `Some(false)` = abandoned (player died, or — `ArcaneBoss`
    ///   only — simply walked back out of aggro range).
    pub fight_ended: Option<bool>,
    /// Siegfried only: defeated, roll credits (`EndGame()`,
    /// balmung.lua:2295).
    pub end_game: bool,
    /// Dialog to show on aggro: `(lines, speaker name)`.
    pub start_dialog: Option<(&'static [&'static str], &'static str)>,
}

// ── Golem / GolemBoss ────────────────────────────────────────────────

/// balmung.lua:1666-1680 `Golem(x,y)`'s own-field setup. `boss=false` —
/// a plain `Golem` (as opposed to `GolemBoss`) never triggers the
/// aggro/lock/music sequence (`Mob.boss` gates all of it in
/// `golem_update`, matching `if s.boss then ... end`).
#[no_panic]
pub fn golem_new(x: f32, y: f32) -> Mob {
    let mut m = Mob::new(MobKind::Golem, x, y);
    m.health = 400;
    m.maxhealth = 400;
    m.stun_amt = Some(5);
    m.lightness = 0.1;
    m.attackid = 0;
    m.w = 7;
    m.h = 7;
    m.name = "Mithril Golem";
    m.boss = false;
    m.val = 100;
    m
}

/// balmung.lua:1835-1839 `GolemBoss(x,y)` — `Golem(x,y)` with
/// `boss=true`, enabling the aggro/lock/music sequence.
#[no_panic]
pub fn golem_boss_new(x: f32, y: f32) -> Mob {
    let mut m = golem_new(x, y);
    m.kind = MobKind::GolemBoss;
    m.boss = true;
    m
}

/// balmung.lua:1681-1787 `Golem.Update` (shared by `GolemBoss`).
#[allow(clippy::too_many_arguments)]
#[no_panic]
pub fn golem_update(
    m: &mut Mob,
    tic: &mut impl Tic80,
    frame: u64,
    player_x: f32,
    player_y: f32,
    player_health: i32,
    rng: &mut XorShift64,
    mut spawn: impl FnMut(Projectile),
    mut spawn_effect: impl FnMut(Effect),
) -> BossTransition {
    m.base_update(tic, frame);
    let mut ev = BossTransition::default();
    let dist = util::dist1(m.x, m.y, player_x, player_y);
    if m.can_act() {
        m.update_timer();
        if m.state != STATE_IDLE
            && !m.boss
            && dist > 80.0
            && frame.is_multiple_of(100)
            && !m.sees_player(tic, player_x, player_y)
        {
            m.state = STATE_IDLE;
        }
        if m.state == STATE_IDLE && dist < 50.0 {
            m.state = STATE_ATTACK;
            m.state_timer = 180;
            if m.boss {
                ev.aggro = true;
                ev.lock_camera = Some((150.0 * 8.0 + 4.0, 83.0 * 8.0 + 4.0));
                ev.lock_room = Some((150, 80, 180, 100));
                ev.music_track = Some(1);
            }
        }
        if m.state == STATE_ATTACK {
            if m.state_timer <= 0 {
                m.dir = rng.range_inclusive(0, 7) as u8;
                m.state = STATE_WALK;
                m.state_timer = 60;
            }
            match m.attackid {
                0 => {
                    if m.state_timer == 110 {
                        tic.sfx(9);
                        let half = (dist / 2.0) as i32;
                        m.target_x = player_x + rng.range_inclusive(-half, half) as f32;
                        m.target_y = player_y + rng.range_inclusive(-half, half) as f32;
                        m.face_point(m.target_x, m.target_y);
                    } else if m.state_timer < 80 && (m.state_timer % 6 == 1) {
                        let dx = m.target_x - m.x;
                        let dy = m.target_y - m.y;
                        let d = util::sqrt(dx * dx + dy * dy).max(1.0);
                        let (dx, dy) = (dx / d, dy / d);
                        let adist = (90 - m.state_timer) as f32;
                        let mut b = blast_new(
                            m.x + dx * adist + rng.range_inclusive(-4, 4) as f32,
                            m.y + dy * adist + rng.range_inclusive(-4, 4) as f32,
                        );
                        b.damage = 7;
                        tic.sfx(10);
                        spawn(b);
                    }
                }
                1 => {
                    if m.state_timer == 179 {
                        tic.sfx(9);
                    }
                    if m.state_timer < 90 && m.state_timer % 15 == 1 {
                        let mut b = fire_at_player(m.x, m.y - 10.0, player_x, player_y, 1.5);
                        b.damage = 3;
                        tic.sfx(10);
                        spawn(b);
                    }
                }
                2 => {
                    if m.state_timer % 40 == 21 {
                        m.dir = util::atan(player_x - m.x, player_y - m.y);
                    }
                    m.move_around_obstacles(tic, frame, 0.25);
                    if dist < 20.0 {
                        m.attackid = 3;
                        m.state_timer = 120;
                    }
                }
                3 if m.state_timer % 15 == 1 && m.state_timer < 40 => {
                    let adist = (20 - m.state_timer / 3) as f32;
                    for i in 0..8usize {
                        let mut b =
                            blast_new(m.x + adist * util::COS[i], m.y + adist * util::SIN[i]);
                        b.damage = 3;
                        spawn(b);
                    }
                    tic.sfx(10);
                }
                _ => {}
            }
        } else if m.state == STATE_WALK {
            m.move_around_obstacles(tic, frame, 0.25);
            if m.state_timer <= 0 {
                m.state = STATE_ATTACK;
                m.state_timer = 180;
                m.attackid = rng.range_inclusive(0, 2);
            }
        }
    } else if m.health <= 0 && m.state != STATE_DYING {
        m.state = STATE_DYING;
        m.state_timer = 90;
    }
    if (m.health <= 0 || player_health <= 0) && m.boss {
        ev.fight_ended = Some(m.health <= 0);
        ev.lock_room = Some((150, 80, 180, 100)); // to unlock
        ev.music_track = Some(if m.health <= 0 { 2 } else { -1 });
    }
    // balmung.lua:1788-1831 `Golem.Draw`'s death-animation countdown and
    // periodic `Hit`-particle spawn, moved here from `golem_draw` (see
    // that fn's own doc comment) — both were ungated per-frame mutation/
    // spawn, unsafe to leave in a function strip rendering will call
    // several times per frame. Unlike `arcane_boss_update`,
    // `m.update_timer()` above only runs inside the `can_act()` guard,
    // so `state_timer` genuinely needs its own decrement here too, not
    // just the spawn.
    if m.state == STATE_DYING && m.state_timer >= 0 {
        if frame.is_multiple_of(9) {
            spawn_effect(Effect::new(
                EffectKind::Hit,
                m.x + rng.range_inclusive(-8, 8) as f32,
                m.y + rng.range_inclusive(-12, 4) as f32,
                11,
            ));
        }
        m.state_timer -= 1;
    }
    ev
}

/// balmung.lua:1788-1831 `Golem.Draw` (shared by `GolemBoss`)'s
/// pixel-only half — the death animation's countdown and periodic
/// `HitEffect` spawn are now [`golem_update`], called once per frame.
/// See `curse_draw`'s doc comment (`effect.rs`) for why this split
/// exists project-wide.
#[no_panic]
pub fn golem_draw(
    m: &Mob,
    tic: &mut impl Tic80,
    cam: &Camera,
    frame: u64,
    player_x: f32,
    player_y: f32,
) {
    if m.health > 0 {
        cam.sprc(tic, 332, m.x - 8.0, m.y - 2.0, 0, 1, 0, 0, 2, 1);
        let flip = if util::COS[m.dir as usize & 7] < 0.0 {
            1
        } else {
            0
        };
        let mut sp = 480;
        if m.attackid == 2 || m.state == STATE_WALK {
            sp = 480 + 2 * ((m.state_timer / 20) % 2);
        } else if m.attackid == 3 && m.state_timer > 40 {
            sp = 484;
        }
        cam.sprc(tic, sp, m.x - 8.0, m.y - 12.0, 0, 1, flip, 0, 2, 2);
        if m.state != STATE_ATTACK {
            return;
        }
        if m.attackid == 0 && m.state_timer > 95 && m.state_timer < 110 {
            let dx = m.target_x - m.x;
            let dy = m.target_y - m.y;
            let d = util::sqrt(dx * dx + dy * dy).max(1.0);
            let (dx, dy) = (dx / d, dy / d);
            let adist = ((120 - m.state_timer) * 4) as f32;
            tic.line(
                (m.x - cam.x) as i32,
                (m.y - cam.y - 10.0) as i32,
                (m.x + dx * adist - cam.x) as i32,
                (m.y + dy * adist - cam.y) as i32,
                6,
            );
        } else if m.attackid == 1 && (m.state_timer > 140 || (m.state_timer / 3) % 2 == 0) {
            tic.line(
                (m.x - cam.x) as i32,
                (m.y - cam.y - 10.0) as i32,
                (player_x - cam.x) as i32,
                (player_y - cam.y) as i32,
                6,
            );
        }
    } else if m.state_timer >= 0 {
        let flip = if util::COS[m.dir as usize & 7] < 0.0 {
            1
        } else {
            0
        };
        cam.sprc(
            tic,
            480,
            m.x - 8.0 + ((frame / 5) % 2) as f32,
            m.y - 12.0,
            0,
            1,
            flip,
            0,
            2,
            2,
        );
    }
}

// ── ArcherBoss support effects ──────────────────────────────────────

/// balmung.lua:1841-1850 `Leaf(x,y)`.
#[no_panic]
pub fn leaf_new(x: f32, y: f32, rng: &mut XorShift64) -> Effect {
    let mut e = Effect::new(EffectKind::Leaf, x, y, 10);
    e.dx = (rng.float01() - 0.5) * 0.2;
    e.dy = (rng.float01() - 0.8) * 0.2;
    e
}

/// balmung.lua:1845-1848 `Leaf.Draw`'s pixel-only half — the drift
/// itself is [`leaf_update`], called once per frame from
/// `GameSession::update_effects`. See `curse_draw`'s doc comment
/// (`effect.rs`) for why this split exists.
#[no_panic]
pub fn leaf_draw(e: &Effect, tic: &mut impl Tic80, cam: &Camera) {
    tic.pix((e.x - cam.x) as i32, (e.y - cam.y) as i32, 5);
}

/// balmung.lua:1845-1848 `Leaf.Draw`'s drift, hoisted out so it only
/// ever runs once per frame.
#[no_panic]
pub fn leaf_update(e: &mut Effect) {
    e.x += e.dx;
    e.y += e.dy;
}

/// balmung.lua:1862-1870 `PlayerCrosshair()` — same flashing marker as
/// `Crosshair` (balmung.lua:1852-1860, not yet spawned by anything
/// ported), just drawn at the player's current position instead of its
/// own `x`/`y` (which stay `0, 0`).
#[no_panic]
pub fn player_crosshair_new() -> Effect {
    Effect::new(EffectKind::PlayerCrosshair, 0.0, 0.0, 10)
}

#[no_panic]
pub fn player_crosshair_draw(
    e: &Effect,
    tic: &mut impl Tic80,
    cam: &Camera,
    player_x: f32,
    player_y: f32,
) {
    if (e.life / 2) % 2 == 1 {
        cam.sprc(tic, 314, player_x - 8.0, player_y - 12.0, 0, 1, 0, 0, 2, 2);
    }
}

/// balmung.lua:1872-1879 `RisingArrow(x,y)`.
#[no_panic]
pub fn rising_arrow_new(x: f32, y: f32) -> Effect {
    Effect::new(EffectKind::RisingArrow, x, y, 60)
}

#[no_panic]
pub fn rising_arrow_draw(e: &Effect, tic: &mut impl Tic80, cam: &Camera) {
    cam.sprc(
        tic,
        304,
        e.x - 4.0,
        e.y - 2.0 * (64 - e.life) as f32,
        0,
        1,
        0,
        3,
        1,
        1,
    );
}

/// balmung.lua:1881-1897 `FallingArrow(x,y)`. Spawns a `Blast` on its
/// last frame (`life==1`).
#[no_panic]
pub fn falling_arrow_new(x: f32, y: f32) -> Effect {
    Effect::new(EffectKind::FallingArrow, x, y, 70)
}

/// balmung.lua:1881-1897 `FallingArrow.Draw`'s pixel-only half. The
/// spawn half is [`falling_arrow_update`], called once per frame from
/// `GameSession::update_effects`. See `curse_draw`'s doc comment
/// (`effect.rs`) for why this split exists.
#[no_panic]
pub fn falling_arrow_draw(e: &Effect, tic: &mut impl Tic80, cam: &Camera) {
    let warn = ((e.life / 2) % 2 == 1 && e.life < 20) || (e.life >= 20 && (e.life / 3) % 3 == 1);
    if warn {
        cam.sprc(tic, 314, e.x - 8.0, e.y - 12.0, 0, 1, 0, 0, 2, 2);
    }
    cam.sprc(
        tic,
        304,
        e.x - 4.0,
        e.y - 2.0 * e.life as f32,
        0,
        1,
        0,
        1,
        1,
        1,
    );
}

/// balmung.lua:1881-1897 `FallingArrow.Draw`'s spawn half — spawns a
/// `Blast` on its last frame (`life==1`). Hoisted out so it only ever
/// fires once per frame.
#[no_panic]
pub fn falling_arrow_update(e: &Effect, tic: &mut impl Tic80) -> Option<Projectile> {
    if e.life == 1 {
        let mut b = blast_new(e.x, e.y);
        tic.sfx(10);
        b.damage = 10;
        return Some(b);
    }
    None
}

/// balmung.lua:1899-1912 `ArrowBarrage()` — spawns `FallingArrow`s at
/// (or near) the player's position periodically.
#[no_panic]
pub fn arrow_barrage_new() -> Effect {
    Effect::new(EffectKind::ArrowBarrage, 0.0, 0.0, 240)
}

/// balmung.lua:1899-1912 `ArrowBarrage.Draw` — draws nothing (an
/// invisible timer effect), so unlike this file's other `*_draw`/
/// `*_update` pairs there's no pixel-only counterpart: the whole thing
/// is a side effect, called once per frame from
/// `GameSession::update_effects`, never from `draw_effects`.
#[no_panic]
pub fn arrow_barrage_update(
    e: &Effect,
    player_x: f32,
    player_y: f32,
    rng: &mut XorShift64,
    mut spawn: impl FnMut(Effect),
) {
    if e.life % 12 == 1 {
        spawn(falling_arrow_new(
            player_x + rng.range_inclusive(-30, 30) as f32,
            player_y + rng.range_inclusive(-30, 30) as f32,
        ));
    }
    if e.life % 80 == 40 {
        spawn(falling_arrow_new(player_x, player_y));
    }
}

// ── ArcherBoss ───────────────────────────────────────────────────────

/// balmung.lua:1914-1928 `ArcherBoss(x,y)`'s own-field setup.
/// `player_attack_power` is the player's `attackpower` stat
/// (`Player`/phase 6), which sets this boss's scaling health.
#[no_panic]
pub fn archer_boss_new(x: f32, y: f32, player_attack_power: i32) -> Mob {
    let mut m = Mob::new(MobKind::ArcherBoss, x, y);
    m.health = 250 + player_attack_power * 15;
    m.maxhealth = m.health;
    m.stun_amt = Some(5);
    m.lightness = 0.5;
    m.attackid = 0;
    m.w = 4;
    m.h = 4;
    m.name = "Master Huntress";
    m.boss = true;
    m.val = 200;
    m
}

/// balmung.lua:1929-2002 `ArcherBoss.Update`.
// Called only for the one mob slot that's actually the archer boss, but
// without a real call boundary it inlines into `update_mobs`'s per-mob
// loop, which then has to carry this function's locals unconditionally on
// every iteration. See docs/stack-budget.md.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
#[no_panic]
pub fn archer_boss_update(
    m: &mut Mob,
    tic: &mut impl Tic80,
    frame: u64,
    player_x: f32,
    player_y: f32,
    player_dx: f32,
    player_dy: f32,
    player_health: i32,
    rng: &mut XorShift64,
    mut spawn_projectile: impl FnMut(Projectile),
    mut spawn_effect: impl FnMut(Effect),
) -> BossTransition {
    m.base_update(tic, frame);
    let mut ev = BossTransition::default();
    if m.can_act() {
        m.update_timer();
        let st = m.state_timer;
        let dist = util::dist1(m.x, m.y, player_x, player_y);
        if m.state == STATE_IDLE && dist < 50.0 {
            ev.start_dialog = Some((&["Prove your worth!"], ""));
            m.state = STATE_WALK;
            m.state_timer = 90;
            ev.aggro = true;
            ev.lock_room = Some((121, 30, 147, 47));
            ev.music_track = Some(1);
        }
        if m.state == STATE_WALK {
            if st > 30 {
                m.move_around_obstacles(tic, frame, 1.0);
            } else {
                m.move_around_obstacles(tic, frame, 0.25);
            }
            if st == 60 {
                m.dir = rng.range_inclusive(0, 7) as u8;
            }
            if st <= 0 {
                m.state = STATE_ATTACK;
                m.state_timer = 180;
                m.attackid = rng.range_inclusive(0, 1);
            }
            // balmung.lua:2003-2034 `ArcherBoss.Draw`'s grass-camouflage
            // leaf spawn — moved here from `archer_boss_draw` (see that
            // fn's own doc comment) since it's an ungated per-frame
            // spawn, unsafe to leave in a function strip rendering will
            // call several times per frame.
            if super::data::is_grass(m.current_tile(tic) as u8) && frame.is_multiple_of(15) {
                for _ in 0..4 {
                    spawn_effect(leaf_new(
                        m.x + rng.range_inclusive(-3, 3) as f32,
                        m.y + rng.range_inclusive(-3, 3) as f32,
                        rng,
                    ));
                }
            }
        } else if m.state == STATE_ATTACK {
            if m.attackid == 0 {
                m.face_point(player_x, player_y);
                if st == 160 {
                    tic.sfx(14);
                    spawn_effect(player_crosshair_new());
                }
                if st < 120 && st > 60 && st % 20 == 10 {
                    let mut p = fire_at_point(
                        m.x,
                        m.y - 3.0,
                        player_x + player_dx * 10.0,
                        player_y + player_dy * 10.0,
                        1.5,
                    );
                    p.sprite = 304;
                    p.damage = 7;
                    tic.sfx(21);
                    spawn_projectile(p);
                }
            } else if m.attackid == 1 {
                if st < 150 && st > 60 && st % 10 == 1 {
                    spawn_effect(rising_arrow_new(m.x, m.y));
                    tic.sfx(21);
                }
                if st == 60 {
                    spawn_effect(arrow_barrage_new());
                }
            }
            if st <= 0 {
                m.dir = rng.range_inclusive(0, 7) as u8;
                m.state = STATE_WALK;
                m.state_timer = 90;
            }
        }
    } else if m.health <= 0 && m.state != STATE_DYING {
        m.state = STATE_DYING;
        m.state_timer = 90;
    }
    if (m.health <= 0 || player_health <= 0) && m.boss {
        ev.fight_ended = Some(m.health <= 0);
        ev.lock_room = Some((121, 30, 147, 47));
        ev.music_track = Some(if m.health <= 0 { 2 } else { -1 });
    }
    ev
}

/// balmung.lua:2003-2034 `ArcherBoss.Draw`'s pixel-only half — takes an
/// early return (drawing nothing) while grass-camouflaged
/// (`STATE_WALK` + standing on grass), same as the source. The
/// grass-camouflage `Leaf`-particle spawn that used to live in this
/// function is now [`archer_boss_update`], called once per frame — see
/// `curse_draw`'s doc comment (`effect.rs`) for why this split exists
/// project-wide.
#[no_panic]
pub fn archer_boss_draw(m: &Mob, tic: &mut impl Tic80, cam: &Camera, frame: u64) {
    if m.state == STATE_WALK && super::data::is_grass(m.current_tile(tic) as u8) {
        return;
    }
    cam.sprc(tic, 321, m.x - 4.0, m.y - 3.0, 0, 1, 0, 0, 1, 1);
    if m.health > 0 {
        let flip = if util::COS[m.dir as usize & 7] < 0.0 {
            1
        } else {
            0
        };
        if m.state == STATE_WALK {
            let f = 464 + ((frame / 7) % 2) as i32;
            cam.sprc(tic, f, m.x - 4.0, m.y - 6.0, 0, 1, flip, 0, 1, 1);
        } else if m.state == STATE_ATTACK {
            if m.attackid == 0 {
                cam.sprc(tic, 464, m.x - 4.0, m.y - 6.0, 0, 1, flip, 0, 1, 1);
            } else if m.attackid == 1 {
                cam.sprc(tic, 466, m.x - 4.0, m.y - 6.0, 0, 1, 0, 0, 1, 1);
            }
        } else {
            cam.sprc(tic, 464, m.x - 4.0, m.y - 6.0, 0, 1, 0, 0, 1, 1);
        }
    } else {
        cam.sprc(tic, 467, m.x - 4.0, m.y - 6.0, 0, 1, 0, 0, 1, 1);
    }
}

// ── ArcaneBoss support effect ────────────────────────────────────────

/// balmung.lua:2037-2049 `LerpProj(x,y,x2,y2)` — a telegraphed-shot
/// visual (draws a bolt lerping from `(x,y)` to `(x2,y2)` as it winds
/// up). Reuses `dx`/`dy` to hold the *absolute* `x2,y2` (see
/// `EffectKind::LerpProj`'s doc comment).
#[no_panic]
pub fn lerp_proj_new(x: f32, y: f32, x2: f32, y2: f32) -> Effect {
    let mut e = Effect::new(EffectKind::LerpProj, x, y, 55);
    e.dx = x2;
    e.dy = y2;
    e
}

/// balmung.lua:2040-2046 `LerpProj.Draw`.
#[no_panic]
pub fn lerp_proj_draw(e: &Effect, tic: &mut impl Tic80, cam: &Camera, frame: u64) {
    if frame.is_multiple_of(2) {
        let d = 1.0 - e.life as f32 / 40.0;
        let (x, y, x2, y2) = (e.x, e.y, e.dx, e.dy);
        cam.sprc(
            tic,
            332,
            x + (x2 - x) * d - 8.0,
            y + (y2 - y) * d - 4.0,
            0,
            1,
            0,
            0,
            2,
            1,
        );
        cam.sprc(
            tic,
            302,
            x + (x2 - x) * d - 8.0,
            y + (y2 - y) * d - e.life as f32 - 16.0,
            0,
            1,
            0,
            0,
            2,
            2,
        );
    }
}

// ── ArcaneBoss ───────────────────────────────────────────────────────

/// balmung.lua:2051-2067 `ArcaneBoss(x,y)`'s own-field setup.
///
/// Two source quirks preserved exactly, not "fixed": (1) it ignores its
/// own `x,y` parameters and always spawns at the fixed world position
/// `(45*8, 14*8)` (balmung.lua:2053); (2) `LockRoom(50,10,70,20)` is
/// called unconditionally at construction time — *not* gated behind an
/// aggro trigger like every other boss's room lock — so the caller
/// (phase 7) must apply that lock the moment this mob is spawned, not
/// wait for a `BossTransition::aggro` that will never come for this one.
#[no_panic]
pub fn arcane_boss_new(player_attack_power: i32) -> Mob {
    let mut m = Mob::new(MobKind::ArcaneBoss, 45.0 * 8.0, 14.0 * 8.0);
    m.maxhealth = 300 + player_attack_power * 10;
    m.health = m.maxhealth;
    m.range = 2000;
    m.stun_amt = Some(5);
    m.lightness = 0.2;
    m.attackid = 0;
    m.w = 6;
    m.h = 6;
    m.name = "Arcane Grenadier";
    m.boss = true;
    m.target_x = 0.0;
    m.target_y = 0.0;
    m.val = 250;
    m
}

/// The room this boss permanently locks — see `arcane_boss_new`'s doc
/// comment.
pub const ARCANE_BOSS_ROOM: RoomRect = (50, 10, 70, 20);

/// balmung.lua:2068-2153 `ArcaneBoss.Update`. Distance checks use
/// `dist1(0,0,player.x,player.y)` — against the world origin, not this
/// boss's own position (balmung.lua:2072) — ported exactly as written,
/// not "corrected" to use `m.x,m.y` (an unreproducible-without-the-
/// original-author oddity, same category as noted quirks in prior
/// ports of this project). The `peek(0x13ffc)`/`peek(0x13ffe)` check
/// (balmung.lua:2073-2074) is always treated as false — see the module
/// doc comment.
// Same reasoning as `archer_boss_update`'s doc comment above.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
#[no_panic]
pub fn arcane_boss_update(
    m: &mut Mob,
    tic: &mut impl Tic80,
    frame: u64,
    player_x: f32,
    player_y: f32,
    player_health: i32,
    rng: &mut XorShift64,
    mut spawn_projectile: impl FnMut(Projectile),
    mut spawn_effect: impl FnMut(Effect),
) -> BossTransition {
    m.base_update(tic, frame);
    m.update_timer();
    let mut ev = BossTransition::default();
    if m.can_act() {
        let dist = util::dist1(0.0, 0.0, player_x, player_y);
        if m.state != STATE_IDLE && dist > 550.0 {
            m.state = STATE_IDLE;
            ev.fight_ended = Some(false);
            ev.music_track = Some(-1);
        } else if m.state == STATE_IDLE && dist < 400.0 {
            m.state = STATE_WALK;
            m.state_timer = 20;
            ev.aggro = true;
            ev.music_track = Some(4);
        } else if m.state == STATE_ATTACK {
            if m.state_timer <= 0 {
                m.state = STATE_WALK;
                m.dir = rng.range_inclusive(0, 7) as u8;
                m.state_timer = 80;
            }
            if m.attackid == 0 {
                if m.state_timer < 60 && m.state_timer % 15 == 1 {
                    let dir = util::atan2(m.target_y - m.y + 6.0, m.target_x - m.x);
                    for i in -1..=1 {
                        let a = dir + i as f32 / 2.0;
                        let mut p = Projectile::new(m.x, m.y - 6.0, util::cos(a), util::sin(a));
                        p.collide_walls = false;
                        p.damage = 5;
                        p.sprite = 308;
                        p.w = 6;
                        p.h = 6;
                        spawn_projectile(p);
                    }
                    tic.sfx(10);
                }
            } else if m.attackid == 1
                && (m.state_timer == 75 || (m.state_timer == 20 && m.health < 200))
            {
                tic.sfx(14);
                let dire = rng.one_to(2) == 1;
                if dire {
                    spawn_effect(lerp_proj_new(m.x, m.y, player_x, player_y));
                }
                let cross = rng.one_to(2) == 1;
                let (p1, p2) = if cross {
                    (
                        (player_x - 80.0, player_y, 160.0, 0.0),
                        (player_x, player_y - 80.0, 0.0, 160.0),
                    )
                } else {
                    (
                        (player_x - 60.0, player_y - 60.0, 120.0, 120.0),
                        (player_x + 60.0, player_y - 60.0, -120.0, 120.0),
                    )
                };
                if dire {
                    spawn_effect(line_blast2_new(p1.0, p1.1, p1.2, p1.3, 7));
                    spawn_effect(line_blast2_new(p2.0, p2.1, p2.2, p2.3, 7));
                } else {
                    spawn_effect(line_blast_new(p1.0, p1.1, p1.2, p1.3, 7, 5));
                    spawn_effect(line_blast_new(p2.0, p2.1, p2.2, p2.3, 7, 5));
                }
            }
        } else if m.state == STATE_WALK {
            m.move_around_obstacles(tic, frame, 0.25);
            if m.state_timer <= 0 {
                m.state = STATE_ATTACK;
                m.attackid = rng.range_inclusive(0, 1);
                m.target_x = player_x;
                m.target_y = player_y;
                m.state_timer = 120;
            }
        }
    }
    if player_health <= 0 && m.boss {
        ev.fight_ended = Some(false);
        ev.music_track = Some(-1);
    }
    if m.health <= 0 && m.state != STATE_DYING {
        m.state = STATE_DYING;
        m.state_timer = 90;
        ev.fight_ended = Some(true);
        ev.lock_room = Some(ARCANE_BOSS_ROOM); // to unlock
        ev.music_track = Some(2);
    }
    // balmung.lua:2154-2186 `ArcaneBoss.Draw`'s periodic death-throes
    // `Hit`-particle spawn, moved here from `arcane_boss_draw` (see that
    // fn's own doc comment) since it's an ungated per-frame spawn,
    // unsafe to leave in a function strip rendering will call several
    // times per frame. `state_timer`'s own countdown doesn't need to
    // move — `m.update_timer()` above already decrements it
    // unconditionally, including while dying (unlike `golem_update`,
    // which only calls it inside the `can_act()` guard).
    if m.state == STATE_DYING && m.state_timer > 0 && frame.is_multiple_of(9) {
        spawn_effect(Effect::new(
            EffectKind::Hit,
            m.x + rng.range_inclusive(-8, 8) as f32,
            m.y + rng.range_inclusive(-12, 4) as f32,
            11,
        ));
    }
    ev
}

/// balmung.lua:2154-2186 `ArcaneBoss.Draw`'s pixel-only half — the
/// periodic death-throes `Hit`-particle spawn is now
/// [`arcane_boss_update`], called once per frame. See `curse_draw`'s
/// doc comment (`effect.rs`) for why this split exists project-wide.
#[no_panic]
pub fn arcane_boss_draw(m: &Mob, tic: &mut impl Tic80, cam: &Camera, frame: u64) {
    if m.health > 0 {
        cam.sprc(tic, 332, m.x - 8.0, m.y - 2.0, 0, 1, 0, 0, 2, 1);
        let flip = if util::COS[m.dir as usize & 7] < 0.0 {
            1
        } else {
            0
        };
        let mut sp = 486;
        if m.state == STATE_ATTACK {
            sp = 490;
            if m.attackid == 0 && m.state_timer > 70 && (frame / 2) % 2 == 1 {
                let dir = util::atan2(m.target_y - m.y + 6.0, m.target_x - m.x);
                for i in -1..=1 {
                    let a = dir + i as f32 / 2.0;
                    tic.line(
                        (m.x - cam.x) as i32,
                        (m.y - 6.0 - cam.y) as i32,
                        (m.x + 100.0 * util::cos(a) - cam.x) as i32,
                        (m.y + 100.0 * util::sin(a) - cam.y) as i32,
                        6,
                    );
                }
            }
        } else if m.state == STATE_WALK {
            sp = 486 + 2 * ((frame / 20) % 2) as i32;
        }
        cam.sprc(tic, sp, m.x - 8.0, m.y - 12.0, 0, 1, flip, 0, 2, 2);
    } else if m.state_timer > 0 {
        // `flip` is read here in the source without ever being defined
        // in this branch (only inside the `health>0` branch above) — an
        // undefined-variable reference in the original itself, not a
        // porting gap; Lua's `nil` there behaves as "no flip" (0), the
        // only sane interpretation.
        cam.sprc(
            tic,
            486,
            m.x - 8.0 + ((frame / 5) % 2) as f32,
            m.y - 12.0,
            0,
            1,
            0,
            0,
            2,
            2,
        );
    }
}

// ── Siegfried ────────────────────────────────────────────────────────

/// balmung.lua:2190-2204 `Siegfried(x,y)`'s own-field setup. Unlike
/// every other boss, on death `siegfried_update` sets
/// `BossTransition::end_game` instead of a `music(2)` victory track —
/// ported exactly (see `siegfried_update`).
#[no_panic]
pub fn siegfried_new(x: f32, y: f32, player_attack_power: i32) -> Mob {
    let mut m = Mob::new(MobKind::Siegfried, x, y);
    m.health = 300 + player_attack_power * 30;
    m.maxhealth = m.health;
    m.stun_amt = Some(5);
    m.lightness = 0.2;
    m.attackid = 0;
    m.w = 4;
    m.h = 4;
    m.name = "Siegfried";
    m.boss = true;
    m.two = false;
    m
}

/// balmung.lua:2205-2297 `Siegfried.Update`. Dialog speaker name
/// `"Sigfried"` (not `"Siegfried"`) is a typo in the source, preserved
/// verbatim per this project's fidelity rules.
#[allow(clippy::too_many_arguments)]
#[no_panic]
pub fn siegfried_update(
    m: &mut Mob,
    tic: &mut impl Tic80,
    frame: u64,
    player_x: f32,
    player_y: f32,
    player_health: i32,
    rng: &mut XorShift64,
    mut spawn_projectile: impl FnMut(Projectile),
    mut spawn_effect: impl FnMut(Effect),
) -> BossTransition {
    m.base_update(tic, frame);
    let mut ev = BossTransition::default();
    if m.can_act() {
        m.update_timer();
        let st = m.state_timer;
        let dist = util::dist1(m.x, m.y, player_x, player_y);
        if m.state == STATE_IDLE && dist < 45.0 {
            ev.start_dialog = Some((
                &[
                    "At last, you've returned...",
                    "Even after all these years, I regret nothing.",
                    "Now fall before my blade!",
                ],
                "Sigfried",
            ));
            m.state = STATE_WALK;
            m.state_timer = 90;
            ev.lock_room = Some((210, 30, 230, 40));
            ev.aggro = true;
            ev.music_track = Some(1);
        } else if m.state == STATE_WALK {
            m.move_around_obstacles(tic, frame, 0.5);
            if st % 30 == 15 && st < 50 {
                m.face_point(player_x, player_y);
            }
            if st <= 0 {
                tic.sfx(14);
                m.state = STATE_ATTACK;
                m.state_timer = 100;
                m.attackid = rng.range_inclusive(0, 2);
            }
        } else if m.state == STATE_ATTACK {
            if m.attackid == 0 {
                let mut spd = 0.0;
                if st > 60 {
                    spd = 0.25;
                    if st > 70 {
                        m.face_point(player_x, player_y);
                    }
                } else if st > 50 {
                    spd = 0.5;
                } else if st > 40 {
                    spd = 0.25;
                }
                if st == 50 {
                    tic.sfx(3);
                    for i in -2..=2i32 {
                        let aa = i.abs();
                        let mut att = projectile_dir(
                            m.x + (2 - 2 * aa) as f32 * util::COS[m.dir as usize & 7]
                                - 3.0 * i as f32 * util::SIN[m.dir as usize & 7],
                            m.y + (2 - 2 * aa) as f32 * util::SIN[m.dir as usize & 7]
                                + 3.0 * i as f32 * util::COS[m.dir as usize & 7],
                            m.dir,
                            1.0 - aa as f32 * 0.2,
                        );
                        att.damage = 10 - aa * 2;
                        att.life = 14 - aa;
                        spawn_projectile(att);
                    }
                }
                m.move_around_obstacles(tic, frame, spd);
            } else if m.attackid == 1 {
                if st > 40 && st < 80 && st % 7 == 0 {
                    let dd = rng.float01() * 6.29;
                    spawn_effect(line_blast_new(
                        m.x,
                        m.y,
                        100.0 * util::cos(dd),
                        100.0 * util::sin(dd),
                        6,
                        8,
                    ));
                }
            } else if m.attackid == 2 && st <= 84 && st > 0 && st % 7 == 0 {
                let dd = PI * (st as f32 / 42.0 + m.dir as f32 / 4.0);
                let mut pr = fire_at_player(
                    player_x + 100.0 * util::cos(dd),
                    player_y + 100.0 * util::sin(dd),
                    player_x,
                    player_y,
                    0.4,
                );
                pr.sprite = 453;
                pr.collide_walls = false;
                tic.sfx(3);
                spawn_projectile(pr);
            }
            if st <= 0 {
                if m.two && m.health < m.maxhealth / 2 {
                    m.two = false;
                    m.state_timer = 90;
                    m.attackid = 0;
                    tic.sfx(14);
                } else {
                    m.two = true;
                    m.state = STATE_WALK;
                    m.state_timer = 90;
                    m.dir = rng.range_inclusive(0, 7) as u8;
                }
            }
        }
    }
    if (m.health <= 0 || player_health <= 0) && m.boss {
        ev.lock_room = Some((210, 30, 230, 40)); // to unlock
        ev.music_track = Some(-1);
        ev.fight_ended = Some(m.health <= 0);
        if m.health <= 0 {
            ev.end_game = true;
        }
    }
    ev
}

/// balmung.lua:2298-2322 `Siegfried.Draw`.
#[no_panic]
pub fn siegfried_draw(m: &Mob, tic: &mut impl Tic80, cam: &Camera, frame: u64) {
    let st = m.state_timer;
    cam.sprc(tic, 321, m.x - 4.0, m.y - 3.0, 0, 1, 0, 0, 1, 1);
    if m.health > 0 {
        let flip = if util::COS[m.dir as usize & 7] < 0.0 {
            1
        } else {
            0
        };
        let mut sp = 469;
        if m.state == STATE_WALK || (m.state == STATE_ATTACK && m.attackid == 0 && st > 50) {
            sp = 469 + ((frame / 9) % 2) as i32;
        }
        cam.sprc(tic, sp, m.x - 4.0, m.y - 6.0, 0, 1, flip, 0, 1, 1);
        if m.state == STATE_ATTACK {
            if m.attackid == 0 {
                let sd = util::add_angles(m.dir as i32, (st - 50).clamp(-3, 3)) as usize & 7;
                cam.spr45c(
                    tic,
                    453,
                    m.x + util::COS[sd] * 5.0 - 4.0,
                    m.y - 7.0 + util::SIN[sd] * 5.0,
                    0,
                    1,
                    0,
                    sd as u8,
                    1,
                    1,
                );
            } else {
                cam.sprc(
                    tic,
                    453,
                    m.x - 4.0,
                    m.y + (50 - st).clamp(-8, 0) as f32,
                    0,
                    1,
                    0,
                    1,
                    1,
                    1,
                );
            }
        }
    } else {
        cam.sprc(tic, 472, m.x - 4.0, m.y - 6.0, 0, 1, 0, 0, 1, 1);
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

    // ── Golem / GolemBoss ──────────────────────────────────────────

    #[test]
    fn golem_new_matches_lua_defaults() {
        let m = golem_new(10.0, 20.0);
        assert_eq!(m.health, 400);
        assert_eq!(m.maxhealth, 400);
        assert_eq!(m.stun_amt, Some(5));
        assert_eq!(m.name, "Mithril Golem");
        assert!(!m.boss);
        assert_eq!(m.val, 100);
    }

    #[test]
    fn golem_boss_new_is_boss_variant_of_golem() {
        let m = golem_boss_new(10.0, 20.0);
        assert_eq!(m.kind, MobKind::GolemBoss);
        assert!(m.boss);
        assert_eq!(m.health, 400);
    }

    #[test]
    fn golem_update_boss_aggros_and_locks_when_player_close() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, 0, 0, 20, 20);
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut m = golem_boss_new(100.0, 100.0);
        let mut rng = XorShift64::new(1);
        let ev = golem_update(
            &mut m,
            &mut tic,
            0,
            100.0,
            100.0,
            50,
            &mut rng,
            |_| {},
            |_| {},
        );
        assert!(ev.aggro);
        assert!(ev.lock_camera.is_some());
        assert_eq!(ev.lock_room, Some((150, 80, 180, 100)));
        assert_eq!(ev.music_track, Some(1));
        assert_eq!(m.state, STATE_ATTACK);
    }

    #[test]
    fn golem_update_non_boss_never_aggros() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, 0, 0, 20, 20);
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut m = golem_new(100.0, 100.0);
        let mut rng = XorShift64::new(1);
        let ev = golem_update(
            &mut m,
            &mut tic,
            0,
            100.0,
            100.0,
            50,
            &mut rng,
            |_| {},
            |_| {},
        );
        assert!(!ev.aggro);
        assert!(ev.lock_room.is_none());
        assert_eq!(m.state, STATE_ATTACK, "still attacks, just doesn't aggro");
    }

    #[test]
    fn golem_update_boss_fight_ends_on_death() {
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut m = golem_boss_new(0.0, 0.0);
        m.health = 0;
        let mut rng = XorShift64::new(1);
        let ev = golem_update(
            &mut m,
            &mut tic,
            0,
            1000.0,
            1000.0,
            50,
            &mut rng,
            |_| {},
            |_| {},
        );
        assert_eq!(ev.fight_ended, Some(true));
        assert_eq!(ev.lock_room, Some((150, 80, 180, 100)));
        assert_eq!(ev.music_track, Some(2));
    }

    #[test]
    fn golem_update_death_animation_spawns_hit_effect_and_counts_down() {
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut m = golem_boss_new(0.0, 0.0);
        m.health = 0;
        m.state = STATE_DYING;
        m.state_timer = 90;
        let mut rng = XorShift64::new(1);
        let mut hits = 0;
        // Far enough from the player that none of `can_act()`'s living
        // logic re-triggers — irrelevant here since `health<=0` already
        // gates `can_act()` false, but keeps this test's intent obvious.
        golem_update(
            &mut m,
            &mut tic,
            9,
            1000.0,
            1000.0,
            50,
            &mut rng,
            |_| {},
            |_| hits += 1,
        );
        assert_eq!(hits, 1, "frame 9 is a multiple of 9, should spawn a hit");
        assert_eq!(m.state_timer, 89);
    }

    #[test]
    fn golem_draw_never_spawns_or_mutates_during_death_animation() {
        // Purity check: the pixel-only half must never spawn a hit
        // effect or advance the death countdown — safe to call any
        // number of times per frame. See
        // `project-balmung-draw-side-effects` memory.
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let cam = Camera::new(0.0, 0.0);
        let mut m = golem_boss_new(0.0, 0.0);
        m.health = 0;
        m.state = STATE_DYING;
        m.state_timer = 90;
        golem_draw(&m, &mut tic, &cam, 9, 0.0, 0.0);
        golem_draw(&m, &mut tic, &cam, 9, 0.0, 0.0);
        assert_eq!(m.state_timer, 90);
    }

    // ── ArcherBoss ───────────────────────────────────────────────────

    #[test]
    fn archer_boss_new_health_scales_with_attack_power() {
        let m = archer_boss_new(0.0, 0.0, 10);
        assert_eq!(m.health, 250 + 10 * 15);
        assert_eq!(m.name, "Master Huntress");
        assert!(m.boss);
    }

    #[test]
    fn archer_boss_update_aggros_with_dialog_when_close() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, 0, 0, 20, 20);
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut m = archer_boss_new(0.0, 0.0, 10);
        let mut rng = XorShift64::new(1);
        let ev = archer_boss_update(
            &mut m,
            &mut tic,
            0,
            0.0,
            0.0,
            0.0,
            0.0,
            50,
            &mut rng,
            |_| {},
            |_| {},
        );
        assert!(ev.aggro);
        assert_eq!(ev.lock_room, Some((121, 30, 147, 47)));
        let (lines, _) = ev.start_dialog.unwrap();
        assert_eq!(lines, ["Prove your worth!"]);
    }

    #[test]
    fn archer_boss_update_fight_ends_on_player_death() {
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut m = archer_boss_new(0.0, 0.0, 10);
        let mut rng = XorShift64::new(1);
        let ev = archer_boss_update(
            &mut m,
            &mut tic,
            0,
            1000.0,
            1000.0,
            0.0,
            0.0,
            0,
            &mut rng,
            |_| {},
            |_| {},
        );
        assert_eq!(ev.fight_ended, Some(false));
        assert_eq!(ev.music_track, Some(-1));
    }

    #[test]
    fn archer_boss_update_spawns_leaves_while_walking_on_grass() {
        let mut state = Tic80State::new();
        // Tile 3 is one of the GRASS ids (data::GRASS = &[3,6,11,54,120]).
        {
            let mut w = Tic80Screen::state_only(&mut state);
            w.mset(5, 5, 3);
        }
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut m = archer_boss_new(5.0 * 8.0 + 4.0, 5.0 * 8.0 + 4.0, 10);
        m.state = STATE_WALK;
        m.state_timer = 90; // avoid tripping the `st <= 0` -> STATE_ATTACK transition.
        let mut rng = XorShift64::new(1);
        let mut leaves = 0;
        archer_boss_update(
            &mut m,
            &mut tic,
            15,
            0.0,
            0.0,
            0.0,
            0.0,
            50,
            &mut rng,
            |_| {},
            |_| leaves += 1,
        );
        assert_eq!(leaves, 4, "frame 15 is a multiple of 15, spawns 4 leaves");
    }

    #[test]
    fn archer_boss_draw_never_spawns_leaves() {
        // Purity check: the pixel-only half must never spawn — safe to
        // call any number of times per frame. See
        // `project-balmung-draw-side-effects` memory.
        let mut state = Tic80State::new();
        {
            let mut w = Tic80Screen::state_only(&mut state);
            w.mset(5, 5, 3);
        }
        let mut tic = Tic80Screen::state_only(&mut state);
        let cam = Camera::new(0.0, 0.0);
        let mut m = archer_boss_new(5.0 * 8.0 + 4.0, 5.0 * 8.0 + 4.0, 10);
        m.state = STATE_WALK;
        archer_boss_draw(&m, &mut tic, &cam, 15);
        archer_boss_draw(&m, &mut tic, &cam, 15);
    }

    // ── ArcaneBoss ───────────────────────────────────────────────────

    #[test]
    fn arcane_boss_new_ignores_xy_and_uses_fixed_spawn() {
        let m = arcane_boss_new(10);
        assert_eq!((m.x, m.y), (45.0 * 8.0, 14.0 * 8.0));
        assert_eq!(m.maxhealth, 300 + 10 * 10);
        assert!(m.boss);
    }

    #[test]
    fn arcane_boss_update_aggros_when_player_within_400() {
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut m = arcane_boss_new(10);
        let mut rng = XorShift64::new(1);
        // dist1(0,0,player) per the source's own-quirk origin check.
        let ev = arcane_boss_update(
            &mut m,
            &mut tic,
            0,
            100.0,
            100.0,
            50,
            &mut rng,
            |_| {},
            |_| {},
        );
        assert!(ev.aggro);
        assert_eq!(ev.music_track, Some(4));
        assert_eq!(m.state, STATE_WALK);
    }

    #[test]
    fn arcane_boss_update_death_unlocks_fixed_room() {
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut m = arcane_boss_new(10);
        m.health = 0;
        m.state = STATE_WALK;
        let mut rng = XorShift64::new(1);
        let ev = arcane_boss_update(
            &mut m,
            &mut tic,
            0,
            100.0,
            100.0,
            50,
            &mut rng,
            |_| {},
            |_| {},
        );
        assert_eq!(ev.fight_ended, Some(true));
        assert_eq!(ev.lock_room, Some(ARCANE_BOSS_ROOM));
        assert_eq!(m.state, STATE_DYING);
    }

    #[test]
    fn arcane_boss_update_death_animation_spawns_hit_effect_periodically() {
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut m = arcane_boss_new(10);
        m.health = 0;
        m.state = STATE_DYING;
        m.state_timer = 90;
        let mut rng = XorShift64::new(1);
        let mut hits = 0;
        arcane_boss_update(
            &mut m,
            &mut tic,
            9,
            1000.0,
            1000.0,
            50,
            &mut rng,
            |_| {},
            |_| hits += 1,
        );
        assert_eq!(hits, 1, "frame 9 is a multiple of 9, should spawn a hit");
    }

    #[test]
    fn arcane_boss_draw_never_spawns_during_death_animation() {
        // Purity check: the pixel-only half must never spawn — safe to
        // call any number of times per frame. See
        // `project-balmung-draw-side-effects` memory.
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let cam = Camera::new(0.0, 0.0);
        let mut m = arcane_boss_new(10);
        m.health = 0;
        m.state = STATE_DYING;
        m.state_timer = 90;
        arcane_boss_draw(&m, &mut tic, &cam, 9);
        arcane_boss_draw(&m, &mut tic, &cam, 9);
    }

    // ── Siegfried ────────────────────────────────────────────────────

    #[test]
    fn siegfried_new_health_scales_and_starts_phase_one() {
        let m = siegfried_new(0.0, 0.0, 10);
        assert_eq!(m.health, 300 + 10 * 30);
        assert!(!m.two);
        assert!(m.boss);
    }

    #[test]
    fn siegfried_update_aggros_with_typo_speaker_name() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, 0, 0, 20, 20);
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut m = siegfried_new(0.0, 0.0, 10);
        let mut rng = XorShift64::new(1);
        let ev = siegfried_update(&mut m, &mut tic, 0, 0.0, 0.0, 50, &mut rng, |_| {}, |_| {});
        assert!(ev.aggro);
        assert_eq!(ev.lock_room, Some((210, 30, 230, 40)));
        let (_, speaker) = ev.start_dialog.unwrap();
        assert_eq!(speaker, "Sigfried", "verbatim source typo, not a bug");
    }

    #[test]
    fn siegfried_update_death_ends_game() {
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut m = siegfried_new(0.0, 0.0, 10);
        m.health = 0;
        let mut rng = XorShift64::new(1);
        let ev = siegfried_update(
            &mut m,
            &mut tic,
            0,
            1000.0,
            1000.0,
            50,
            &mut rng,
            |_| {},
            |_| {},
        );
        assert!(ev.end_game);
        assert_eq!(ev.fight_ended, Some(true));
        assert_eq!(ev.music_track, Some(-1));
    }

    #[test]
    fn siegfried_update_player_death_ends_fight_without_end_game() {
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut m = siegfried_new(0.0, 0.0, 10);
        let mut rng = XorShift64::new(1);
        let ev = siegfried_update(
            &mut m,
            &mut tic,
            0,
            1000.0,
            1000.0,
            0,
            &mut rng,
            |_| {},
            |_| {},
        );
        assert!(!ev.end_game, "player died, not Siegfried — no credits roll");
        assert_eq!(ev.fight_ended, Some(false));
    }

    #[test]
    fn siegfried_update_two_phase_toggle_on_attack_completion() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, 0, 0, 20, 20);
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut m = siegfried_new(50.0, 0.0, 10);
        m.state = STATE_ATTACK;
        m.attackid = 1;
        m.state_timer = 0;
        m.health = m.maxhealth; // above half — first completion just sets `two`.
        let mut rng = XorShift64::new(1);
        siegfried_update(&mut m, &mut tic, 0, 0.0, 0.0, 50, &mut rng, |_| {}, |_| {});
        assert!(m.two);
        assert_eq!(m.state, STATE_WALK);
    }

    #[test]
    fn siegfried_update_two_phase_resets_below_half_health() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, 0, 0, 20, 20);
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut m = siegfried_new(50.0, 0.0, 10);
        m.state = STATE_ATTACK;
        m.attackid = 1;
        m.state_timer = 0;
        m.two = true;
        m.health = m.maxhealth / 2 - 1; // below half.
        let mut rng = XorShift64::new(1);
        siegfried_update(&mut m, &mut tic, 0, 0.0, 0.0, 50, &mut rng, |_| {}, |_| {});
        assert!(
            !m.two,
            "phase-2 gate consumed, chains directly into another attackid 0"
        );
        assert_eq!(m.state, STATE_ATTACK);
        assert_eq!(m.attackid, 0);
    }

    // ── Support effects ───────────────────────────────────────────────

    #[test]
    fn leaf_new_randomizes_drift_within_expected_range() {
        let mut rng = XorShift64::new(1);
        let e = leaf_new(0.0, 0.0, &mut rng);
        assert_eq!(e.kind, EffectKind::Leaf);
        assert!((-0.1..0.1).contains(&e.dx));
        assert!((-0.16..0.04).contains(&e.dy));
    }

    #[test]
    fn leaf_update_drifts_by_dx_dy() {
        let mut e = Effect::new(EffectKind::Leaf, 1.0, 2.0, 10);
        e.dx = 0.5;
        e.dy = -0.3;
        leaf_update(&mut e);
        assert_eq!((e.x, e.y), (1.5, 1.7));
    }

    #[test]
    fn leaf_draw_never_mutates() {
        // Purity check: the pixel-only half must never drift the
        // effect — safe to call any number of times per frame. See
        // `project-balmung-draw-side-effects` memory.
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let cam = Camera::new(0.0, 0.0);
        let mut e = Effect::new(EffectKind::Leaf, 1.0, 2.0, 10);
        e.dx = 0.5;
        e.dy = -0.3;
        leaf_draw(&e, &mut tic, &cam);
        leaf_draw(&e, &mut tic, &cam);
        assert_eq!((e.x, e.y), (1.0, 2.0));
    }

    #[test]
    fn falling_arrow_update_spawns_blast_only_on_last_frame() {
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut e = falling_arrow_new(10.0, 10.0);
        e.life = 5;
        assert!(falling_arrow_update(&e, &mut tic).is_none());
        e.life = 1;
        let p = falling_arrow_update(&e, &mut tic);
        assert!(p.is_some());
        assert_eq!(p.unwrap().damage, 10);
    }

    #[test]
    fn falling_arrow_draw_never_spawns_regardless_of_life() {
        // Purity check: the pixel-only half must never spawn — safe to
        // call any number of times per frame. See
        // `project-balmung-draw-side-effects` memory.
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let cam = Camera::new(0.0, 0.0);
        let e = falling_arrow_new(10.0, 10.0);
        falling_arrow_draw(&e, &mut tic, &cam);
        falling_arrow_draw(&e, &mut tic, &cam);
    }

    #[test]
    fn arrow_barrage_update_spawns_falling_arrow_periodically() {
        let e = arrow_barrage_new();
        let mut rng = XorShift64::new(1);
        let mut count = 0;
        // life starts at 240; life%12==1 at life=1,13,25,... — simulate a
        // handful of lives to confirm at least one spawn fires.
        for life in [240, 229, 1, 40] {
            let e2 = Effect { life, ..e };
            arrow_barrage_update(&e2, 0.0, 0.0, &mut rng, |_| count += 1);
        }
        assert!(count > 0);
    }

    #[test]
    fn lerp_proj_new_reuses_dx_dy_as_absolute_endpoint() {
        let e = lerp_proj_new(1.0, 2.0, 30.0, 40.0);
        assert_eq!((e.x, e.y), (1.0, 2.0));
        assert_eq!(
            (e.dx, e.dy),
            (30.0, 40.0),
            "dx/dy hold x2,y2 here, not a delta"
        );
    }
}
