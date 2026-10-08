/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Wizard boss — shriv, "the living weapon" — port of `bosses.lua`'s
//! `wizard_boss`. 4 attacks (`teleport_to_edge`, `projectile_volley`,
//! `explosion_volley`, `radial_projectiles`) with a shared `teleport`
//! sub-sequence inlined as a helper rather than a separate state.
//!
//! State sequence (8 states, wrapping):
//! `teleport_to_edge → projectile_volley → teleport_to_edge →
//!  projectile_volley → teleport_to_edge → explosion_volley →
//!  teleport_to_center → radial_projectiles`
//!
//! Phase 2 scaling: `projectile_volley` fires 10 instead of 5 with
//! tighter inter-shot timing; `explosion_volley` spawns 5 concurrent
//! circles instead of 3; `radial_projectiles` shoots 2 arena lasers
//! instead of 6 orbiting projectiles.

use super::super::Difficulty;
use super::super::entity::{self, DrawMode, EntityIdx, EntityKind, EntityPool, layer};
use super::super::save::FissureBladeSaveData;
use super::{
    AttackPools, Axis, BossData, BossDeathEvents, BossFinishEvents, BossHitEvents, BossSpawnEvents,
    ExplosionEvents, MAX_PENDING_EXPLOSIONS, PendingExplosions, ProjectileData, RadialMotion,
    shoot_arena_laser, shoot_projectile, warn_and_explode_circle,
};
use crate::pico8::math::{Pico8Rng, p8_flr_i, p8_rnd};
use supren_no_panic::no_panic;

const MAX_CHAINED_STEPS: u8 = 32;

// ── Animation ────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WizAnim {
    Idle,
    Tp,
    Flame,
}

/// Returns `(frames, speed, next_state)` for each animation state.
/// `speed` = frames per sprite tick; `next_state` = `Some` if this
/// animation auto-transitions to another on completion.
#[no_panic]
fn wiz_anim_table(a: WizAnim) -> (&'static [i32], u8, Option<WizAnim>) {
    // `add_animation`'s own default `max_tic` (speed) is 3, not 6, when
    // omitted -- only "tp" passes an explicit speed in the source.
    match a {
        WizAnim::Idle => (&[44, 45, 46, 47, 48, 49, 50, 51], 3, None),
        WizAnim::Tp => (&[52, 53, 54], 3, Some(WizAnim::Flame)),
        WizAnim::Flame => (&[55, 56, 57, 58, 59], 3, None),
    }
}

#[no_panic]
fn change_anim(state: &mut WizAnim, frame: &mut u8, tic: &mut u8, new: WizAnim, reset: bool) {
    *state = new;
    if reset {
        *frame = 0;
        *tic = 0;
    }
}

// ── Attack state machine ──────────────────────────────────────────────

/// The 8 wizard attacks (state numbers 1-8 wrap round).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WizAttack {
    TeleportToEdge,
    ProjectileVolley,
    TeleportToEdge2,
    ProjectileVolley2,
    TeleportToEdge3,
    ExplosionVolley,
    TeleportToCenter,
    RadialProjectiles,
}

const NUM_WIZ_STATES: u8 = 8;

#[no_panic]
fn attack_from_state(state: u8) -> WizAttack {
    match state {
        1 => WizAttack::TeleportToEdge,
        2 => WizAttack::ProjectileVolley,
        3 => WizAttack::TeleportToEdge2,
        4 => WizAttack::ProjectileVolley2,
        5 => WizAttack::TeleportToEdge3,
        6 => WizAttack::ExplosionVolley,
        7 => WizAttack::TeleportToCenter,
        _ => WizAttack::RadialProjectiles,
    }
}

/// 9 grid positions for `explosion_volley` — `split("28,18,64,18,100,18,…")`.
/// Index 0 = position 1's X, 1 = position 1's Y, …
const EXPLOSION_LOCATIONS: [(f32, f32); 9] = [
    (28.0, 18.0),
    (64.0, 18.0),
    (100.0, 18.0),
    (28.0, 56.0),
    (64.0, 56.0),
    (100.0, 56.0),
    (28.0, 88.0),
    (64.0, 88.0),
    (100.0, 88.0),
];

#[derive(Clone, Copy, Debug)]
struct AttackState {
    attack: WizAttack,
    step: u8,
    wait: i32,
    // teleport sub-sequence
    tp_tx: f32,
    tp_ty: f32,
    // projectile_volley locals
    pv_k: u8,
    pv_num: u8,
    pv_speed: f32,
    pv_inter: i32,
    pv_charge: u8,
    // explosion_volley locals
    ev_k2: u8,
    ev_num: u8,
    ev_time: i32,
    ev_inds: [u8; 5],
    ev_num_inds: u8,
    ev_fired: u8,
    // radial_projectiles locals
    rp_laser_dir: Axis,
}

impl AttackState {
    #[no_panic]
    fn new(attack: WizAttack) -> Self {
        Self {
            attack,
            step: 0,
            wait: 0,
            tp_tx: 0.0,
            tp_ty: 0.0,
            pv_k: 0,
            pv_num: 0,
            pv_speed: 0.0,
            pv_inter: 0,
            pv_charge: 0,
            ev_k2: 0,
            ev_num: 0,
            ev_time: 0,
            ev_inds: [0u8; 5],
            ev_num_inds: 0,
            ev_fired: 0,
            rp_laser_dir: Axis::X,
        }
    }
}

// ── Public types ──────────────────────────────────────────────────────

pub struct WizardBoss {
    pub boss_idx: EntityIdx,
    anim_state: WizAnim,
    anim_frame: u8,
    anim_tic: u8,
    started: bool,
    attack: AttackState,
    pending_explosions: PendingExplosions,
}

#[derive(Default)]
pub struct WizardBossEvents {
    pub particle_charge: Option<(f32, f32, u8)>,
    pub particle_burst: Option<(f32, f32, u8)>,
    pub particle_burst_ex: Option<super::ParticleBurstSpec>,
    pub sfx: Option<u8>,
    pub camera_shake: Option<(f32, bool)>,
    pub explosions: heapless::Vec<ExplosionEvents, MAX_PENDING_EXPLOSIONS>,
    /// Trail from (x1,y1) to (x2,y2) with `n` steps — for `trail_from_to`.
    pub trail: Option<(f32, f32, f32, f32, u8)>,
}

// ── Construction ─────────────────────────────────────────────────────

/// `wizard_boss(x, y)`. Returns `None` when `save.beat_boss_2 == true`
/// (the source does the same early-return), otherwise spawns the wizard
/// and returns `Some((WizardBoss, BossSpawnEvents))`.
// See ape.rs's `create_ape_boss` doc comment.
#[inline(never)]
#[no_panic]
pub fn create_wizard_boss(
    pool: &mut EntityPool,
    save: &mut FissureBladeSaveData,
    x: f32,
    y: f32,
) -> Option<(WizardBoss, BossSpawnEvents)> {
    if save.beat_boss_2 {
        return None;
    }
    // `create_boss(x, y, 44, 2, 825, "shriv, the living weapon", 7)` --
    // `collider_size` is omitted, defaulting to 9 in the source, not a
    // copy of `bodyblock_size` (7).
    let (boss_idx, ev) = super::create_boss(
        pool,
        save,
        x,
        y,
        44,
        DrawMode::Big8Scaled2x,
        825.0,
        7.0,
        9.0,
        "shriv, the living weapon",
    )?;
    Some((
        WizardBoss {
            boss_idx,
            anim_state: WizAnim::Idle,
            anim_frame: 1,
            anim_tic: 0,
            started: false,
            attack: AttackState::new(WizAttack::TeleportToEdge),
            pending_explosions: PendingExplosions::new(),
        },
        ev,
    ))
}

// ── Hit / die ─────────────────────────────────────────────────────────

/// `boss:die()`: `beat_boss_2 = true; boss_death(boss)`.
#[no_panic]
pub fn wizard_die(save: &mut FissureBladeSaveData, boss_x: f32, boss_y: f32) -> BossDeathEvents {
    save.beat_boss_2 = true;
    super::boss_death(save, boss_x, boss_y)
}

#[no_panic]
pub fn wizard_hit(
    pool: &mut EntityPool,
    wiz: &WizardBoss,
    other: &mut entity::Entity,
    difficulty: Difficulty,
    save: &mut FissureBladeSaveData,
) -> (BossHitEvents, Option<BossDeathEvents>) {
    let Some(mut boss_entity) = pool.get(wiz.boss_idx).copied() else {
        return (BossHitEvents::default(), None);
    };
    let hit_ev = super::boss_collision(&mut boss_entity, other, difficulty, save);
    let death_ev = if hit_ev.died {
        Some(wizard_die(save, boss_entity.x, boss_entity.y))
    } else {
        None
    };
    if let Some(slot) = pool.get_mut(wiz.boss_idx) {
        *slot = boss_entity;
    }
    (hit_ev, death_ev)
}

/// Forward to `show_boss_finish_on_death` with the wizard's boss idx.
#[no_panic]
pub fn wizard_finish(
    pool: &mut EntityPool,
    wiz: &WizardBoss,
    freeze_time: i32,
) -> Option<BossFinishEvents> {
    super::show_boss_finish_on_death(pool, wiz.boss_idx, freeze_time)
}

// ── Tick ──────────────────────────────────────────────────────────────

// `FissureBladeGame::tick_boss_attacks`'s `match &mut boss` runs exactly one
// of the three tick_<boss>_boss entry points per call, but without a real
// call boundary they all inline together into it regardless. See
// docs/stack-budget.md.
#[inline(never)]
#[no_panic]
pub fn tick_wizard_boss(
    pool: &mut EntityPool,
    pools: &AttackPools,
    wiz: &mut WizardBoss,
    player_pos: (f32, f32),
    rng: &mut Pico8Rng,
) -> WizardBossEvents {
    let mut ev = WizardBossEvents::default();

    let Some(boss_entity) = pool.get(wiz.boss_idx).copied() else {
        return ev;
    };
    if !boss_entity.active {
        return ev;
    }
    let EntityKind::Boss(boss_data) = boss_entity.kind else {
        return ev;
    };
    if boss_data.dying {
        return ev;
    }

    let mut go_just_fired = false;
    if let Some(e) = pool.get_mut(wiz.boss_idx)
        && let EntityKind::Boss(bd) = &mut e.kind
    {
        go_just_fired = bd.tick_go_timer();
    }
    if go_just_fired {
        wiz.started = true;
        if let Some(EntityKind::Boss(fresh)) = pool.get(wiz.boss_idx).map(|e| e.kind) {
            start_next_attack(pool, wiz, fresh);
        }
    }

    for _ in 0..MAX_CHAINED_STEPS {
        if !wiz.started {
            break;
        }
        let Some(boss_entity) = pool.get(wiz.boss_idx).copied() else {
            break;
        };
        let EntityKind::Boss(boss_data) = boss_entity.kind else {
            break;
        };
        if wiz.attack.wait > 0 {
            wiz.attack.wait -= 1;
            break;
        }
        let finished = tick_attack_step(
            pool,
            pools,
            wiz,
            &boss_entity,
            boss_data,
            player_pos,
            rng,
            &mut ev,
        );
        if finished {
            start_next_attack(pool, wiz, boss_data);
        }
        if wiz.attack.wait > 0 {
            break;
        }
    }

    // Animation tick
    let (frames, speed, next) = wiz_anim_table(wiz.anim_state);
    let (spr, completed) =
        entity::animate_tick(frames, speed, &mut wiz.anim_frame, &mut wiz.anim_tic);
    if let Some(e) = pool.get_mut(wiz.boss_idx) {
        e.spr = spr;
    }
    if completed && let Some(next_state) = next {
        change_anim(
            &mut wiz.anim_state,
            &mut wiz.anim_frame,
            &mut wiz.anim_tic,
            next_state,
            true,
        );
        if let Some(e) = pool.get_mut(wiz.boss_idx) {
            e.spr = wiz_anim_table(next_state).0[0];
        }
    }

    ev.explosions = super::tick_pending_explosions(pool, pools, &mut wiz.pending_explosions);

    ev
}

#[no_panic]
fn start_next_attack(pool: &mut EntityPool, wiz: &mut WizardBoss, mut boss_data: BossData) {
    super::advance_boss_state(&mut boss_data.state, NUM_WIZ_STATES);
    if let Some(EntityKind::Boss(bd)) = pool.get_mut(wiz.boss_idx).map(|e| &mut e.kind) {
        *bd = boss_data;
    }
    wiz.attack = AttackState::new(attack_from_state(boss_data.state));
}

#[allow(clippy::too_many_arguments)]
#[no_panic]
fn tick_attack_step(
    pool: &mut EntityPool,
    pools: &AttackPools,
    wiz: &mut WizardBoss,
    boss_entity: &entity::Entity,
    boss_data: BossData,
    player_pos: (f32, f32),
    rng: &mut Pico8Rng,
    ev: &mut WizardBossEvents,
) -> bool {
    match wiz.attack.attack {
        WizAttack::TeleportToEdge | WizAttack::TeleportToEdge2 | WizAttack::TeleportToEdge3 => {
            tick_teleport_to_edge(pool, wiz, boss_entity, rng, ev)
        }
        WizAttack::ProjectileVolley | WizAttack::ProjectileVolley2 => {
            tick_projectile_volley(pool, pools, wiz, boss_entity, boss_data, player_pos, ev)
        }
        WizAttack::ExplosionVolley => tick_explosion_volley(
            pool,
            pools,
            wiz,
            boss_entity,
            boss_data,
            player_pos,
            rng,
            ev,
        ),
        WizAttack::TeleportToCenter => tick_teleport_to_center(pool, wiz, boss_entity, ev),
        WizAttack::RadialProjectiles => {
            tick_radial_projectiles(pool, pools, wiz, boss_entity, boss_data, rng, ev)
        }
    }
}

// ── Teleport sub-sequence ─────────────────────────────────────────────
//
// `boss.teleport(tx, ty)`:
//   step 0: particle_charge; wait 20; step 1
//   step 1: particle_charge(1); change_anim(tp); wait 30; step 2
//   step 2: trail_from_to; boss.x=tx; boss.y=ty; wait 15; step 3
//   step 3: shake(0.3); sfx 52; particle_burst; change_anim(idle); wait 10; done

#[no_panic]
fn run_teleport_seq(
    pool: &mut EntityPool,
    wiz: &mut WizardBoss,
    boss_entity: &entity::Entity,
    ev: &mut WizardBossEvents,
) -> bool {
    let bx = boss_entity.x;
    let by = boss_entity.y;
    let tx = wiz.attack.tp_tx;
    let ty = wiz.attack.tp_ty;
    match wiz.attack.step {
        0 => {
            ev.particle_charge = Some((bx, by, 8));
            wiz.attack.step = 1;
            wiz.attack.wait = 20;
            false
        }
        1 => {
            ev.particle_charge = Some((bx, by, 1));
            change_anim(
                &mut wiz.anim_state,
                &mut wiz.anim_frame,
                &mut wiz.anim_tic,
                WizAnim::Tp,
                true,
            );
            wiz.attack.step = 2;
            wiz.attack.wait = 30;
            false
        }
        2 => {
            // trail_from_to + instant position change
            ev.trail = Some((bx, by, tx, ty, 8));
            if let Some(e) = pool.get_mut(wiz.boss_idx) {
                e.x = tx;
                e.y = ty;
            }
            wiz.attack.step = 3;
            wiz.attack.wait = 15;
            false
        }
        _ => {
            // step 3: arrive
            ev.camera_shake = Some((0.3, false));
            ev.sfx = Some(52);
            ev.particle_burst_ex = Some(super::ParticleBurstSpec {
                x: tx,
                y: ty,
                num: 10,
                min_speed: 8.0,
                max_speed: 12.0,
                drag: 0.75,
                radius: 3.0,
                radius_fade: 0.9,
                color: 1,
                lifetime: 10,
            });
            change_anim(
                &mut wiz.anim_state,
                &mut wiz.anim_frame,
                &mut wiz.anim_tic,
                WizAnim::Idle,
                true,
            );
            wiz.attack.step = 4;
            wiz.attack.wait = 10;
            // Return true here to signal the outer attack is done — but we need
            // to distinguish "teleport done → next attack" from "attack done".
            // We use a step value of 255 to signal completion on the next call.
            false
        }
    }
}

// `tick_attack_step`'s `match wiz.attack.attack` runs exactly one of these
// handlers per call, but without a real call boundary they all inline
// together into it regardless. See docs/stack-budget.md.
#[inline(never)]
#[no_panic]
fn tick_teleport_to_edge(
    pool: &mut EntityPool,
    wiz: &mut WizardBoss,
    boss_entity: &entity::Entity,
    rng: &mut Pico8Rng,
    ev: &mut WizardBossEvents,
) -> bool {
    // step 0-3: teleport sub-sequence. step 4: done.
    if wiz.attack.step == 0 {
        // Compute destination before starting teleport
        let bx = boss_entity.x;
        let tx: f32 = if bx > 64.0 { 28.0 } else { 100.0 };
        // `rnd() > 0.5 and tx > 29` — tx > 29 is true iff tx == 100
        let ty: f32 = if p8_rnd(rng, 1.0) > 0.5 && tx > 29.0 {
            20.0
        } else {
            92.0
        };
        wiz.attack.tp_tx = tx;
        wiz.attack.tp_ty = ty;
    }
    if wiz.attack.step < 4 {
        run_teleport_seq(pool, wiz, boss_entity, ev);
        false
    } else {
        true
    }
}

// See `tick_teleport_to_edge`'s doc comment.
#[inline(never)]
#[no_panic]
fn tick_teleport_to_center(
    pool: &mut EntityPool,
    wiz: &mut WizardBoss,
    boss_entity: &entity::Entity,
    ev: &mut WizardBossEvents,
) -> bool {
    if wiz.attack.step == 0 {
        wiz.attack.tp_tx = 64.0;
        wiz.attack.tp_ty = 56.0;
    }
    if wiz.attack.step < 4 {
        run_teleport_seq(pool, wiz, boss_entity, ev);
        false
    } else {
        true
    }
}

// ── Projectile volley ─────────────────────────────────────────────────
//
// step 0: init locals (num_projs, speed, inter); charge; sfx 53; wait 20
// step 1: charge; sfx 53; wait 20
// step 2: shoot k=1..num_projs: shake(0.07); burst; shoot_projectile; wait
//         inter (every shot, including the last one)
// step 3: wait 45; done

// See `tick_teleport_to_edge`'s doc comment.
#[inline(never)]
#[no_panic]
fn tick_projectile_volley(
    pool: &mut EntityPool,
    pools: &AttackPools,
    wiz: &mut WizardBoss,
    boss_entity: &entity::Entity,
    boss_data: BossData,
    player_pos: (f32, f32),
    ev: &mut WizardBossEvents,
) -> bool {
    let bx = boss_entity.x;
    let by = boss_entity.y;
    match wiz.attack.step {
        0 => {
            wiz.attack.pv_num = if boss_data.phase2 { 10 } else { 5 };
            wiz.attack.pv_speed = if boss_data.phase2 { 2.5 } else { 3.0 };
            wiz.attack.pv_inter = if boss_data.phase2 { 4 } else { 12 };
            wiz.attack.pv_k = 0;
            wiz.attack.pv_charge = 0;
            ev.particle_charge = Some((bx, by, 8));
            ev.sfx = Some(53);
            wiz.attack.step = 1;
            wiz.attack.wait = 20;
            false
        }
        1 => {
            ev.particle_charge = Some((bx, by, 8));
            ev.sfx = Some(53);
            wiz.attack.step = 2;
            wiz.attack.wait = 20;
            false
        }
        2 => {
            // Fire one projectile per step-2 pass; loop until pv_k == pv_num
            if wiz.attack.pv_k < wiz.attack.pv_num {
                ev.camera_shake = Some((0.07, false));
                ev.particle_burst_ex = Some(super::ParticleBurstSpec {
                    x: bx,
                    y: by,
                    num: 10,
                    min_speed: 8.0,
                    max_speed: 12.0,
                    drag: 0.6,
                    radius: 3.0,
                    radius_fade: 0.9,
                    color: 8,
                    lifetime: 10,
                });
                shoot_projectile(
                    pool,
                    pools,
                    bx,
                    by,
                    player_pos.0,
                    player_pos.1,
                    wiz.attack.pv_speed,
                    3.0,
                    false,
                );
                wiz.attack.pv_k += 1;
                // `for k=1,num_projectiles do ...; yield(inter_shot_time)
                // end; yield(45)` -- the source's own `for` loop yields
                // `inter_shot_time` after *every* iteration, including the
                // last one; the closing `yield(45)` is a separate wait on
                // top of that, not a replacement for it. This used to jump
                // straight to `wait = 45` on the final shot, silently
                // dropping the last `inter_shot_time` frames of pause.
                wiz.attack.wait = wiz.attack.pv_inter;
                if wiz.attack.pv_k >= wiz.attack.pv_num {
                    wiz.attack.step = 3;
                }
            } else {
                wiz.attack.step = 3;
                wiz.attack.wait = 45;
            }
            false
        }
        3 => {
            wiz.attack.step = 4;
            wiz.attack.wait = 45;
            false
        }
        _ => true,
    }
}

// ── Explosion volley ──────────────────────────────────────────────────
//
// step 0: init; charge; wait 25
// step 1: choose nearest grid position + (num-1) random; fire all; wait explosion_time*2
// step 2: if k2 < 2: repeat step 1; else wait 40; done

#[allow(clippy::too_many_arguments)]
// See `tick_teleport_to_edge`'s doc comment.
#[inline(never)]
#[no_panic]
fn tick_explosion_volley(
    pool: &mut EntityPool,
    pools: &AttackPools,
    wiz: &mut WizardBoss,
    boss_entity: &entity::Entity,
    boss_data: BossData,
    player_pos: (f32, f32),
    rng: &mut Pico8Rng,
    ev: &mut WizardBossEvents,
) -> bool {
    let bx = boss_entity.x;
    let by = boss_entity.y;
    match wiz.attack.step {
        0 => {
            wiz.attack.ev_num = if boss_data.phase2 { 5 } else { 3 };
            wiz.attack.ev_time = if boss_data.phase2 { 60 } else { 45 };
            wiz.attack.ev_k2 = 0;
            ev.particle_charge = Some((bx, by, 8));
            wiz.attack.step = 1;
            wiz.attack.wait = 25;
            false
        }
        1 => {
            // Round ev_k2+1
            wiz.attack.ev_k2 += 1;
            // Find nearest grid location to player
            let (px, py) = player_pos;
            let mut best_dist = f32::MAX;
            let mut best_ind: u8 = 0;
            for k in 0..9u8 {
                let (ex, ey) = EXPLOSION_LOCATIONS[k as usize];
                let dx = px - ex;
                let dy = py - ey;
                let dist2 = dx * dx + dy * dy;
                if dist2 < best_dist {
                    best_dist = dist2;
                    best_ind = k;
                }
            }
            let num = wiz.attack.ev_num as usize;
            wiz.attack.ev_inds[0] = best_ind;
            for ind in wiz.attack.ev_inds.iter_mut().take(num).skip(1) {
                *ind = (p8_flr_i(p8_rnd(rng, 9.0)) as u8).min(8);
            }
            wiz.attack.ev_num_inds = num as u8;
            wiz.attack.ev_fired = 0;
            wiz.attack.step = 2;
            wiz.attack.wait = 0;
            false
        }
        2 => {
            // Fire all explosions for this round
            let inds = wiz.attack.ev_inds;
            for &loc_idx in inds.iter().take(wiz.attack.ev_num_inds as usize) {
                let Some(&(ex, ey)) = EXPLOSION_LOCATIONS.get(loc_idx as usize) else {
                    continue;
                };
                warn_and_explode_circle(
                    pool,
                    pools,
                    &mut wiz.pending_explosions,
                    ex,
                    ey,
                    24.0,
                    wiz.attack.ev_time,
                    0.15,
                );
            }
            wiz.attack.step = 3;
            wiz.attack.wait = wiz.attack.ev_time * 2;
            false
        }
        3 => {
            if wiz.attack.ev_k2 < 2 {
                // Do another round
                wiz.attack.step = 1;
                wiz.attack.wait = 0;
                false
            } else {
                wiz.attack.step = 4;
                wiz.attack.wait = 40;
                false
            }
        }
        _ => true,
    }
}

// ── Radial projectiles ────────────────────────────────────────────────
//
// Normal: 6 orbiting projectiles at offsets k/6 for k=1..6, sfx 48, wait 30, wait 210
// Phase2: random axis, 2 arena lasers at speeds ±0.75, wait 210
//
// step 0: sfx(45 or 56); charge; wait 30
// step 1: sfx(45 or 56); charge; wait 30
// step 2: burst; spawn projectiles or lasers
//         if normal: sfx 48; wait 30; step 3
//         if phase2: wait 210; step 4 (skips step 3 entirely)
// step 3: wait 210; step 4
// step 4: done

// See `tick_teleport_to_edge`'s doc comment.
#[inline(never)]
#[no_panic]
fn tick_radial_projectiles(
    pool: &mut EntityPool,
    pools: &AttackPools,
    wiz: &mut WizardBoss,
    boss_entity: &entity::Entity,
    boss_data: BossData,
    rng: &mut Pico8Rng,
    ev: &mut WizardBossEvents,
) -> bool {
    let bx = boss_entity.x;
    let by = boss_entity.y;
    match wiz.attack.step {
        0 => {
            ev.sfx = Some(if boss_data.phase2 { 56 } else { 45 });
            ev.particle_charge = Some((bx, by, 8));
            wiz.attack.step = 1;
            wiz.attack.wait = 30;
            false
        }
        1 => {
            ev.sfx = Some(if boss_data.phase2 { 56 } else { 45 });
            ev.particle_charge = Some((bx, by, 8));
            wiz.attack.step = 2;
            wiz.attack.wait = 30;
            false
        }
        2 => {
            ev.particle_burst_ex = Some(super::ParticleBurstSpec {
                x: bx,
                y: by,
                num: 10,
                min_speed: 8.0,
                max_speed: 12.0,
                drag: 0.75,
                radius: 3.0,
                radius_fade: 0.9,
                color: 8,
                lifetime: 10,
            });
            if boss_data.phase2 {
                let dir = if p8_rnd(rng, 1.0) > 0.5 {
                    Axis::X
                } else {
                    Axis::Y
                };
                wiz.attack.rp_laser_dir = dir;
                shoot_arena_laser(pool, pools, dir, -0.75);
                shoot_arena_laser(pool, pools, dir, 0.75);
                // Lands directly on the shared closing `yield(210)`'s
                // *destination* step (4), not step 3 -- step 3 belongs
                // only to the non-phase2 branch's own extra `yield(30)`.
                // See this function's own note below on why step 3 must
                // not re-check `phase2` once reached.
                wiz.attack.step = 4;
                wiz.attack.wait = 210;
            } else {
                // Spawn 6 radial projectiles at evenly-spaced offsets
                let num_projs = 6u8;
                for k in 1..=num_projs {
                    let idx = pools.projectiles.get_from_pool(pool);
                    if let Some(e) = pool.get_mut(idx) {
                        e.x = 64.0;
                        e.y = 56.0;
                        e.vx = 0.0;
                        e.vy = 0.0;
                        e.active = true;
                        if let Some(c) = e.collider.as_mut() {
                            c.radius = 3.0;
                            c.layer = layer::ENEMY_ATTACK;
                        }
                        // The source's own `deal(...)` list here omits
                        // `cx,cy` entirely, so they keep `create_projectile`'s
                        // pool-default (64,64) -- never (64,56), even though
                        // the projectile's own spawn position (x,y) is
                        // (64,56). A genuine source quirk (causes a small
                        // 1-frame snap once radial motion kicks in),
                        // preserved rather than "corrected".
                        e.kind = EntityKind::Projectile(ProjectileData {
                            is_player_owned: false,
                            radial: Some(RadialMotion {
                                radial_dist: 1.0,
                                d_rad: 0.5,
                                cx: 64.0,
                                cy: 64.0,
                                radial_offset: k as f32 / num_projs as f32,
                            }),
                        });
                    }
                }
                ev.sfx = Some(48);
                wiz.attack.step = 3;
                wiz.attack.wait = 30;
            }
            false
        }
        3 => {
            // Only the non-phase2 path ever reaches this step (the phase2
            // laser branch jumps straight to step 4's wait from step 2) --
            // `yield(210)` is unconditional after the `if boss.phase2 ...
            // else ... end` in the source, so this must NOT re-read
            // `boss_data.phase2` here: doing so used to let a mid-attack
            // phase-2 transition (a hit landing during this step's own
            // 30-frame wait) skip the closing 210-frame wait entirely,
            // ending the attack ~210 frames early.
            wiz.attack.step = 4;
            wiz.attack.wait = 210;
            false
        }
        _ => true,
    }
}

// ── Tests ─────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::super::super::entity::EntityPool;
    use super::super::populate_attack_pools;
    use super::*;

    fn pool_with_wiz() -> (EntityPool, AttackPools, WizardBoss) {
        let mut pool = EntityPool::new();
        let pools = populate_attack_pools(&mut pool).unwrap();
        let mut save = FissureBladeSaveData::new_game();
        let (wiz, _ev) = create_wizard_boss(&mut pool, &mut save, 64.0, 56.0).unwrap();
        (pool, pools, wiz)
    }

    #[test]
    fn create_wizard_boss_skip_if_beaten() {
        let mut pool = EntityPool::new();
        let mut save = FissureBladeSaveData::new_game();
        save.beat_boss_2 = true;
        assert!(create_wizard_boss(&mut pool, &mut save, 64.0, 56.0).is_none());
    }

    #[test]
    fn create_wizard_boss_spawns_entity() {
        let (pool, _pools, wiz) = pool_with_wiz();
        let e = pool.get(wiz.boss_idx).unwrap();
        assert!(e.active);
        assert_eq!(e.spr, 44);
    }

    #[test]
    fn wizard_die_sets_beat_boss_2() {
        let (pool, _pools, wiz) = pool_with_wiz();
        let e = pool.get(wiz.boss_idx).unwrap();
        let mut save = FissureBladeSaveData::new_game();
        wizard_die(&mut save, e.x, e.y);
        assert!(save.beat_boss_2);
        assert!(save.can_leave_room);
    }

    #[test]
    fn attack_from_state_wraps() {
        assert!(matches!(attack_from_state(1), WizAttack::TeleportToEdge));
        assert!(matches!(attack_from_state(8), WizAttack::RadialProjectiles));
    }

    #[test]
    fn explosion_locations_count() {
        assert_eq!(EXPLOSION_LOCATIONS.len(), 9);
        assert_eq!(EXPLOSION_LOCATIONS[0], (28.0, 18.0));
        assert_eq!(EXPLOSION_LOCATIONS[8], (100.0, 88.0));
    }

    #[test]
    fn tick_wizard_boss_before_started_returns_empty() {
        let (mut pool, pools, mut wiz) = pool_with_wiz();
        let mut rng = Pico8Rng::new();
        let ev = tick_wizard_boss(&mut pool, &pools, &mut wiz, (64.0, 64.0), &mut rng);
        assert!(ev.sfx.is_none());
        assert!(ev.explosions.is_empty());
    }
}
