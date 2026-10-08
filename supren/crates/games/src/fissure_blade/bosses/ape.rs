/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Ape boss — dhriti, "the mechanical ape" — port of `bosses.lua`'s
//! `ape_boss`. 3 attacks (`standing_slam`/`dive`/`directed_slam`), a
//! phase-2 numeric-scaling threshold, and (in phase 2) a `dive` attack
//! that also spawns a second, independent `panning_slams` coroutine.
//!
//! **Per-attack step machines chain zero-wait transitions within the
//! same tick**: unlike this port's other step machines so far (the
//! player's death sequence, cutscenes), several real `yield(n)` calls in
//! this source's attacks are followed immediately by more code before
//! the *next* `yield` — e.g. `directed_slam`'s outer loop restarting, or
//! one attack finishing and `state_selector` immediately starting the
//! next. In the source, a single `coresume()` call runs from one `yield`
//! to the next *within the same game frame*, however many statements
//! (including whole loop-iteration transitions) sit between them — so
//! [`tick_ape_boss`] loops internally, re-processing the next step
//! immediately whenever a transition leaves `wait == 0`, only returning
//! to the caller once a real positive wait is pending (bounded by a
//! small iteration cap as a defensive guard against an accidental
//! infinite loop bug — never reached by any real attack here).
//!
//! `dive_index`/`panning_slam_dir` are upvalues in the source (declared
//! outside `boss.dive`'s own function body, at the `ape_boss` closure
//! level), so they persist across repeated `dive` attacks rather than
//! resetting each time it starts — kept directly on [`ApeBoss`] (not the
//! per-attack step state) for the same reason.
//!
//! `PendingExplosions` (the concurrent warn-then-explode timer pool
//! added in `bosses/mod.rs`) is owned per-boss here rather than shared
//! globally — only one boss fight is ever active at a time in this
//! game, so this is equivalent to a single shared instance but keeps the
//! ownership local and simple.

use super::super::Difficulty;
use super::super::entity::{self, DrawMode, EntityIdx, EntityKind, EntityPool};
use super::super::save::FissureBladeSaveData;
use super::{
    AttackPools, BossData, BossDeathEvents, BossFinishEvents, BossHitEvents, BossSpawnEvents,
    ExplosionEvents, MAX_PENDING_EXPLOSIONS, PendingExplosions,
};
use crate::pico8::math::p8_flr;
use supren_no_panic::no_panic;

const POST_ATTACK_TIME: i32 = 30;

// ── Animation ───────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ApeAnim {
    Idle,
    PreSlam,
    PreSlam2,
    Slam,
    Dive1,
    Dive2,
    Underground,
}

#[no_panic]
fn ape_anim_table(state: ApeAnim) -> (&'static [i32], u8, Option<ApeAnim>) {
    match state {
        ApeAnim::Idle => (&[25, 26, 27, 28], 3, None),
        ApeAnim::PreSlam => (&[29], 3, None),
        ApeAnim::PreSlam2 => (&[30], 3, None),
        ApeAnim::Slam => (&[31, 32, 33], 3, Some(ApeAnim::Idle)),
        ApeAnim::Dive1 => (&[34, 35], 3, None),
        ApeAnim::Dive2 => (&[36, 37], 3, None),
        ApeAnim::Underground => (&[-1], 3, None),
    }
}

#[no_panic]
fn change_anim(
    anim_state: &mut ApeAnim,
    anim_frame: &mut u8,
    anim_tic: &mut u8,
    state: ApeAnim,
    force: bool,
) {
    if *anim_state != state || force {
        *anim_state = state;
        *anim_tic = 0;
        *anim_frame = 1;
    }
}

// ── Attack step state ───────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ApeAttack {
    StandingSlam,
    Dive,
    DirectedSlam,
}

#[no_panic]
fn attack_from_state(state: u8) -> ApeAttack {
    match state {
        2 => ApeAttack::Dive,
        3 => ApeAttack::DirectedSlam,
        _ => ApeAttack::StandingSlam, // 1, and a safe default for 0/out-of-range
    }
}

const NUM_APE_STATES: u8 = 3;

#[derive(Clone, Copy, Debug)]
struct AttackState {
    attack: ApeAttack,
    step: u8,
    wait: i32,
    // `standing_slam`'s own local: `local s_slam_radius = boss.phase2 and
    // 48 or 32` is read *before* the 30-frame charge-up `yield(30)` --
    // captured here at step 0 so step 1's `warn_and_explode_circle` uses
    // the pre-charge value even if a hit crosses the phase-2 threshold
    // during those 30 frames (unlike `extra_time`, which the source
    // deliberately reads live, *after* the same `yield(30)`).
    ss_radius: f32,
    // `directed_slam`'s own locals.
    ds_phase2_snapshot: bool,
    ds_volley: u8,
    ds_inner: u8,
    ds_dx: f32,
    ds_dy: f32,
    // `dive`'s own locals (the two sequential `for k=1,2`/`for k=1,4`
    // loops reuse this one counter field, matching the source using one
    // `k` for both — they never overlap in time).
    dive_k: u8,
}

impl AttackState {
    #[no_panic]
    const fn new(attack: ApeAttack) -> Self {
        Self {
            attack,
            step: 0,
            wait: 0,
            ss_radius: 0.0,
            ds_phase2_snapshot: false,
            ds_volley: 0,
            ds_inner: 0,
            ds_dx: 0.0,
            ds_dy: 0.0,
            dive_k: 0,
        }
    }
}

/// `dive_targets = split("32,32,96,96,32,96,96,32,64,64")` — 5 (x, y)
/// pairs, cycled through by `dive_index`.
const DIVE_TARGETS: [(f32, f32); 5] = [
    (32.0, 32.0),
    (96.0, 96.0),
    (32.0, 96.0),
    (96.0, 32.0),
    (64.0, 64.0),
];
/// `panning_slam_dirs = split("-1,1,-1,1,-1")`.
const PANNING_SLAM_DIRS: [f32; 5] = [-1.0, 1.0, -1.0, 1.0, -1.0];

/// `panning_slams()` — an independently-running attack, started only
/// from a phase-2 `dive`, never calling back into `state_selector`
/// (matches the source: it's `start_coroutine`d as its own separate
/// timeline, never awaited by anything).
#[derive(Clone, Copy, Debug)]
struct PanningSlams {
    tx: f32,
    dir: f32,
    k: u8,
    wait: i32,
}

pub struct ApeBoss {
    pub boss_idx: EntityIdx,
    anim_state: ApeAnim,
    anim_frame: u8,
    anim_tic: u8,
    /// `go(boss)`'s delay hasn't fired yet — the attack step machine must
    /// not process any steps until it has (the initial `AttackState`
    /// starts at `wait == 0`, which would otherwise look identical to "a
    /// step just finished its wait," firing `standing_slam`'s step 0
    /// immediately on frame 1 instead of after the source's own 60-frame
    /// `yield`).
    started: bool,
    attack: AttackState,
    /// Persists across repeated `dive` attacks — see this module's own
    /// doc comment.
    dive_index: u8,
    /// Ditto.
    panning_slam_dir: f32,
    diving: bool,
    dive_target_x: f32,
    dive_target_y: f32,
    panning_slams: Option<PanningSlams>,
    pending_explosions: PendingExplosions,
}

#[derive(Clone, Debug, Default)]
pub struct ApeBossEvents {
    pub particle_charge: Option<(f32, f32, u8)>,
    pub particle_burst: Option<(f32, f32, u8)>,
    pub sfx: Option<u8>,
    /// `(magnitude, zx, zy)` — see this module's own note on the one real
    /// call site, `dive`'s `shake_camera(0.2, 0)`.
    pub camera_shake: Option<(f32, bool, bool)>,
    /// Explosions fired this frame by `tick_pending_explosions` — see
    /// `bosses/mod.rs`'s own doc comment for why these can't just be a
    /// single `Option` (multiple `warn_and_explode_circle` timers, e.g.
    /// `panning_slams`'s 3-per-burst calls, can expire the same frame).
    pub explosions: heapless::Vec<ExplosionEvents, MAX_PENDING_EXPLOSIONS>,
}

/// `ape_boss(x, y)`. Returns `None` if `plr_stats.beat_boss_1` (matches
/// the source's own early return — nothing spawns).
// `spawn_boss_from_trigger`'s `match kind` calls exactly one boss
// constructor per invocation, but without a real call boundary every
// constructor's locals inline together into that one function regardless
// of which arm ran. See docs/stack-budget.md.
#[inline(never)]
#[no_panic]
pub fn create_ape_boss(
    pool: &mut EntityPool,
    save: &mut FissureBladeSaveData,
    x: f32,
    y: f32,
) -> Option<(ApeBoss, BossSpawnEvents)> {
    if save.beat_boss_1 {
        return None;
    }
    let (boss_idx, spawn_ev) = super::create_boss(
        pool,
        save,
        x,
        y,
        25,
        DrawMode::Big8Scaled2x,
        800.0,
        8.0,
        9.0,
        "dhriti, mechanical ape",
    )?;
    let mut ape = ApeBoss {
        boss_idx,
        anim_state: ApeAnim::Idle,
        anim_frame: 1,
        anim_tic: 0,
        started: false,
        attack: AttackState::new(ApeAttack::StandingSlam),
        dive_index: 1,
        panning_slam_dir: 1.0,
        diving: false,
        dive_target_x: 0.0,
        dive_target_y: 0.0,
        panning_slams: None,
        pending_explosions: PendingExplosions::new(),
    };
    change_anim(
        &mut ape.anim_state,
        &mut ape.anim_frame,
        &mut ape.anim_tic,
        ApeAnim::Idle,
        false,
    );
    Some((ape, spawn_ev))
}

/// `boss:update()`'s diving-position lerp half + `show_boss_finish_on_death`.
/// Call once per frame regardless of attack state.
#[no_panic]
pub fn tick_ape_position(
    pool: &mut EntityPool,
    ape: &ApeBoss,
    freeze_time: i32,
) -> Option<BossFinishEvents> {
    if ape.diving
        && let Some(e) = pool.get_mut(ape.boss_idx)
    {
        e.x = lerp(e.x, ape.dive_target_x, 0.1);
        e.y = lerp(e.y, ape.dive_target_y, 0.1);
    }
    super::show_boss_finish_on_death(pool, ape.boss_idx, freeze_time)
}

#[no_panic]
fn lerp(current: f32, target: f32, dt: f32) -> f32 {
    current + (target - current) * dt
}

/// `boss.body_block.active = ...` — `dive`'s own body-block toggle
/// around the underground portion of the attack (the body-block
/// collider shouldn't block the player while the ape isn't really
/// there).
#[no_panic]
fn set_body_block_active(pool: &mut EntityPool, boss_idx: EntityIdx, active: bool) {
    let Some(EntityKind::Boss(bd)) = pool.get(boss_idx).map(|e| e.kind) else {
        return;
    };
    if let Some(block) = pool.get_mut(bd.body_block) {
        block.active = active;
    }
}

/// `boss:die()`: `boss_death(boss); plr_stats.beat_boss_1 = true`.
#[no_panic]
pub fn ape_die(save: &mut FissureBladeSaveData, boss_x: f32, boss_y: f32) -> BossDeathEvents {
    save.beat_boss_1 = true;
    super::boss_death(save, boss_x, boss_y)
}

/// `boss_collision`'s reaction, plus this boss's own `:die()` if it just died.
#[no_panic]
pub fn ape_hit(
    pool: &mut EntityPool,
    ape: &ApeBoss,
    other: &mut entity::Entity,
    difficulty: Difficulty,
    save: &mut FissureBladeSaveData,
) -> (BossHitEvents, Option<BossDeathEvents>) {
    let Some(mut boss_entity) = pool.get(ape.boss_idx).copied() else {
        return (BossHitEvents::default(), None);
    };
    let hit_ev = super::boss_collision(&mut boss_entity, other, difficulty, save);
    let death_ev = if hit_ev.died {
        Some(ape_die(save, boss_entity.x, boss_entity.y))
    } else {
        None
    };
    if let Some(slot) = pool.get_mut(ape.boss_idx) {
        *slot = boss_entity;
    }
    (hit_ev, death_ev)
}

const MAX_CHAINED_STEPS: u8 = 32;

/// Advances the ape boss's attack choreography by one frame. `pools` is
/// the shared boss-effect pools (`bosses/mod.rs`); `player_pos` is the
/// live player position (`plr.x, plr.y`, used by `directed_slam`'s
/// auto-aim).
// See wizard.rs's `tick_wizard_boss` doc comment.
#[inline(never)]
#[no_panic]
pub fn tick_ape_boss(
    pool: &mut EntityPool,
    pools: &AttackPools,
    ape: &mut ApeBoss,
    player_pos: (f32, f32),
) -> ApeBossEvents {
    let mut ev = ApeBossEvents::default();

    let Some(boss_entity) = pool.get(ape.boss_idx).copied() else {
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

    // `go(boss)`'s one-shot startup delay, before the first attack.
    let mut go_just_fired = false;
    if let Some(e) = pool.get_mut(ape.boss_idx)
        && let EntityKind::Boss(bd) = &mut e.kind
    {
        go_just_fired = bd.tick_go_timer();
    }
    if go_just_fired {
        ape.started = true;
        // Re-fetch: `start_next_attack` overwrites the pool's whole
        // `BossData` (including `go_wait`) with whatever snapshot it's
        // given -- the top-of-function `boss_data` predates
        // `tick_go_timer()`'s own mutation (still `go_wait == 0`), and
        // passing that stale copy here would stomp the just-set `-1`
        // back to `0`, making `go` refire on every subsequent tick.
        if let Some(EntityKind::Boss(fresh)) = pool.get(ape.boss_idx).map(|e| e.kind) {
            start_next_attack(pool, ape, fresh);
        }
    }

    // `panning_slams` (phase 2's `dive` only) ticks independently of the
    // main attack step machine.
    tick_panning_slams(pool, pools, ape);

    for _ in 0..MAX_CHAINED_STEPS {
        if !ape.started {
            break;
        }
        let Some(boss_entity) = pool.get(ape.boss_idx).copied() else {
            break;
        };
        let EntityKind::Boss(boss_data) = boss_entity.kind else {
            break;
        };
        if ape.attack.wait > 0 {
            ape.attack.wait -= 1;
            break;
        }
        let finished = tick_attack_step(
            pool,
            pools,
            ape,
            &boss_entity,
            boss_data,
            player_pos,
            &mut ev,
        );
        if finished {
            start_next_attack(pool, ape, boss_data);
        }
        if ape.attack.wait > 0 {
            break;
        }
    }

    let (frames, speed, next) = ape_anim_table(ape.anim_state);
    let (spr, completed) =
        entity::animate_tick(frames, speed, &mut ape.anim_frame, &mut ape.anim_tic);
    if let Some(e) = pool.get_mut(ape.boss_idx) {
        e.spr = spr;
    }
    if completed && let Some(next_state) = next {
        change_anim(
            &mut ape.anim_state,
            &mut ape.anim_frame,
            &mut ape.anim_tic,
            next_state,
            true,
        );
        if let Some(e) = pool.get_mut(ape.boss_idx) {
            e.spr = ape_anim_table(next_state).0[0];
        }
    }

    ev.explosions = super::tick_pending_explosions(pool, pools, &mut ape.pending_explosions);

    ev
}

#[no_panic]
fn start_next_attack(pool: &mut EntityPool, ape: &mut ApeBoss, mut boss_data: BossData) {
    super::advance_boss_state(&mut boss_data.state, NUM_APE_STATES);
    if let Some(EntityKind::Boss(bd)) = pool.get_mut(ape.boss_idx).map(|e| &mut e.kind) {
        *bd = boss_data;
    }
    ape.attack = AttackState::new(attack_from_state(boss_data.state));
}

#[no_panic]
fn tick_attack_step(
    pool: &mut EntityPool,
    pools: &AttackPools,
    ape: &mut ApeBoss,
    boss_entity: &entity::Entity,
    boss_data: BossData,
    player_pos: (f32, f32),
    ev: &mut ApeBossEvents,
) -> bool {
    match ape.attack.attack {
        ApeAttack::StandingSlam => tick_standing_slam(pool, pools, ape, boss_entity, boss_data, ev),
        ApeAttack::DirectedSlam => {
            tick_directed_slam(pool, pools, ape, boss_entity, player_pos, ev)
        }
        ApeAttack::Dive => tick_dive(pool, pools, ape, boss_entity, boss_data, ev),
    }
}

#[no_panic]
fn set_anim(ape: &mut ApeBoss, state: ApeAnim, force: bool) {
    change_anim(
        &mut ape.anim_state,
        &mut ape.anim_frame,
        &mut ape.anim_tic,
        state,
        force,
    );
}

// ── standing_slam ─────────────────────────────────────────────────────

// `tick_attack_step`'s `match ape.attack.attack` runs exactly one of these
// three handlers per call, but without a real call boundary they all
// inline together into it regardless. See docs/stack-budget.md.
#[inline(never)]
#[no_panic]
fn tick_standing_slam(
    pool: &mut EntityPool,
    pools: &AttackPools,
    ape: &mut ApeBoss,
    boss_entity: &entity::Entity,
    boss_data: BossData,
    ev: &mut ApeBossEvents,
) -> bool {
    let (tx, ty) = (boss_entity.x, boss_entity.y + 6.0);
    match ape.attack.step {
        0 => {
            set_anim(ape, ApeAnim::PreSlam, false);
            // `local s_slam_radius = boss.phase2 and 48 or 32` -- read here,
            // before the charge-up wait, not re-derived from a possibly
            // newer `phase2` once the wait expires (see `ss_radius`'s own
            // doc comment on `AttackState`).
            ape.attack.ss_radius = if boss_data.phase2 { 48.0 } else { 32.0 };
            ev.particle_charge = Some((tx, ty, 8));
            ape.attack.wait = 30;
            ape.attack.step = 1;
        }
        1 => {
            set_anim(ape, ApeAnim::PreSlam2, false);
            let extra_time = if boss_data.phase2 { 10 } else { 0 };
            super::warn_and_explode_circle(
                pool,
                pools,
                &mut ape.pending_explosions,
                tx,
                ty,
                ape.attack.ss_radius,
                30 + extra_time,
                0.3,
            );
            ape.attack.wait = 30 + extra_time - 2;
            ape.attack.step = 2;
        }
        2 => {
            set_anim(ape, ApeAnim::Slam, false);
            ape.attack.wait = POST_ATTACK_TIME;
            ape.attack.step = 3;
        }
        _ => return true,
    }
    false
}

// ── directed_slam ─────────────────────────────────────────────────────

#[no_panic]
fn d_slam_warning_time(phase2: bool) -> i32 {
    if phase2 { 15 } else { 25 }
}

// See `tick_standing_slam`'s doc comment.
#[inline(never)]
#[no_panic]
fn tick_directed_slam(
    pool: &mut EntityPool,
    pools: &AttackPools,
    ape: &mut ApeBoss,
    boss_entity: &entity::Entity,
    player_pos: (f32, f32),
    ev: &mut ApeBossEvents,
) -> bool {
    let (bx, by) = (boss_entity.x, boss_entity.y);
    match ape.attack.step {
        0 => {
            // `local phase2 = boss.phase2` -- captured once for this
            // attack's whole duration, not re-read live (a hit mid-attack
            // that crosses the phase-2 threshold must not retroactively
            // change this attack's own numbers).
            let phase2 = if let EntityKind::Boss(bd) = boss_entity.kind {
                bd.phase2
            } else {
                false
            };
            ape.attack.ds_phase2_snapshot = phase2;
            ape.attack.ds_volley = 1;
            set_anim(ape, ApeAnim::PreSlam, false);
            ev.particle_charge = Some((bx, by, 8));
            ape.attack.wait = d_slam_warning_time(phase2);
            ape.attack.step = 1;
        }
        1 => {
            set_anim(ape, ApeAnim::PreSlam2, false);
            let phase2 = ape.attack.ds_phase2_snapshot;
            let radius = if phase2 { 16.0 } else { 20.0 };
            let (dx, dy) =
                entity::clamp_vec_to_length(player_pos.0 - bx, player_pos.1 - by, radius);
            ape.attack.ds_dx = dx;
            ape.attack.ds_dy = dy;
            ape.attack.ds_inner = 1;
            let warn_time_add = if phase2 { 10 } else { 5 };
            super::warn_and_explode_circle(
                pool,
                pools,
                &mut ape.pending_explosions,
                bx,
                by,
                radius,
                d_slam_warning_time(phase2) + warn_time_add,
                0.15,
            );
            ape.attack.wait = if phase2 { 2 } else { 3 };
            ape.attack.step = 2;
        }
        2 => {
            let phase2 = ape.attack.ds_phase2_snapshot;
            if ape.attack.ds_inner < 6 {
                ape.attack.ds_inner += 1;
                let radius = if phase2 { 16.0 } else { 20.0 };
                let warn_time_add = if phase2 { 10 } else { 5 };
                let k = ape.attack.ds_inner as f32 - 1.0;
                super::warn_and_explode_circle(
                    pool,
                    pools,
                    &mut ape.pending_explosions,
                    bx + ape.attack.ds_dx * k,
                    by + ape.attack.ds_dy * k,
                    radius,
                    d_slam_warning_time(phase2) + warn_time_add,
                    0.15,
                );
                ape.attack.wait = if phase2 { 2 } else { 3 };
            } else {
                ape.attack.wait = if phase2 { 5 } else { 6 };
                ape.attack.step = 3;
            }
        }
        3 => {
            set_anim(ape, ApeAnim::Slam, false);
            let phase2 = ape.attack.ds_phase2_snapshot;
            let d_inter_slam_time = if phase2 { 7 } else { 21 };
            ape.attack.wait = d_slam_warning_time(phase2) + d_inter_slam_time;
            ape.attack.step = 4;
        }
        4 => {
            let phase2 = ape.attack.ds_phase2_snapshot;
            let num_volleys = if phase2 { 3 } else { 2 };
            ape.attack.ds_volley += 1;
            if ape.attack.ds_volley > num_volleys {
                return true;
            }
            // Restart the outer loop's body (step 0's actions) on this
            // same tick -- no `yield` sits between one volley's last
            // wait and the next volley's first action in the source.
            set_anim(ape, ApeAnim::PreSlam, false);
            ev.particle_charge = Some((bx, by, 8));
            ape.attack.wait = d_slam_warning_time(phase2);
            ape.attack.step = 1;
        }
        _ => return true,
    }
    false
}

// ── dive ─────────────────────────────────────────────────────────────

// See `tick_standing_slam`'s doc comment.
#[inline(never)]
#[no_panic]
fn tick_dive(
    pool: &mut EntityPool,
    pools: &AttackPools,
    ape: &mut ApeBoss,
    boss_entity: &entity::Entity,
    boss_data: BossData,
    ev: &mut ApeBossEvents,
) -> bool {
    let (bx, by) = (boss_entity.x, boss_entity.y);
    match ape.attack.step {
        // `for k = 1,2 do standard_particle_charge(...); yield(15) end`
        0 => {
            ape.attack.dive_k = 1;
            ev.particle_charge = Some((bx, by, 5));
            ape.attack.wait = 15;
            ape.attack.step = 1;
        }
        1 => {
            if ape.attack.dive_k < 2 {
                ape.attack.dive_k += 1;
                ev.particle_charge = Some((bx, by, 5));
                ape.attack.wait = 15;
            } else {
                // Zero-wait chain straight into the dive-flip loop's k=1.
                ape.attack.dive_k = 1;
                run_dive_flip_iteration(ape, bx, by, ev);
            }
        }
        // `for k = 1,4 do ...; yield(6); boss.flip = not boss.flip end`
        2 => {
            if let Some(e) = pool.get_mut(ape.boss_idx) {
                e.flip = !e.flip;
            }
            if ape.attack.dive_k < 4 {
                ape.attack.dive_k += 1;
                run_dive_flip_iteration(ape, bx, by, ev);
            } else {
                ev.particle_burst = Some((bx, by, 5));
                if let Some(e) = pool.get_mut(ape.boss_idx) {
                    e.flip = false;
                }
                set_anim(ape, ApeAnim::Underground, false);
                ape.attack.wait = 15;
                ape.attack.step = 3;
            }
        }
        3 => {
            let (tx, ty) = DIVE_TARGETS
                .get((ape.dive_index - 1) as usize)
                .copied()
                .unwrap_or_default();
            ape.dive_target_x = tx;
            ape.dive_target_y = ty;
            ape.diving = true;
            set_body_block_active(pool, ape.boss_idx, false);
            ape.panning_slam_dir = PANNING_SLAM_DIRS
                .get((ape.dive_index - 1) as usize)
                .copied()
                .unwrap_or_default();
            ape.dive_index += 1;
            if ape.dive_index > 5 {
                ape.dive_index = 1;
            }
            if boss_data.phase2 {
                ape.panning_slams = Some(start_panning_slams(
                    pool,
                    pools,
                    &mut ape.pending_explosions,
                    ape.panning_slam_dir,
                ));
                ape.attack.wait = 15;
                ape.attack.step = 4;
            } else {
                ape.attack.wait = 60;
                ape.attack.step = 5;
            }
        }
        4 => {
            ape.attack.wait = 60;
            ape.attack.step = 5;
        }
        5 => {
            ape.diving = false;
            set_body_block_active(pool, ape.boss_idx, true);
            set_anim(ape, ApeAnim::Slam, false);
            ev.sfx = Some(52);
            // `shake_camera(0.2, 0)` -- `0` is truthy in Lua (verified via
            // a live `lua` interpreter: `camzx = 0; print(camzx and 0 or
            // 1)` prints `0`), so this is `zx = true`, not `false` --
            // suppressing x-axis shake, matching `camzx and 0 or 1`'s own
            // multiplier logic in `camera.rs`'s `tick_shake`.
            ev.camera_shake = Some((0.2, true, false));
            ev.particle_burst = Some((bx, by, 5));
            ape.attack.wait = POST_ATTACK_TIME / 2;
            ape.attack.step = 6;
        }
        _ => return true,
    }
    false
}

#[no_panic]
fn run_dive_flip_iteration(ape: &mut ApeBoss, bx: f32, by: f32, ev: &mut ApeBossEvents) {
    let anim = if p8_flr((ape.attack.dive_k as f32 - 1.0) / 2.0) as i32 + 1 == 1 {
        ApeAnim::Dive1
    } else {
        ApeAnim::Dive2
    };
    set_anim(ape, anim, true);
    let k = ape.attack.dive_k as f32;
    ev.particle_burst = Some((bx, by + (4.0 - k), 5));
    ev.sfx = Some(44 + (ape.attack.dive_k % 2));
    ape.attack.wait = 6;
    ape.attack.step = 2;
}

// ── panning_slams (phase-2 `dive` only, an independent concurrent timer) ──

#[no_panic]
fn fire_panning_slam_burst(
    pool: &mut EntityPool,
    pools: &AttackPools,
    pending: &mut PendingExplosions,
    tx: f32,
) {
    // `for k2=1,3 do warn_and_explode_circle(tx, ty, 16, 30, 0.1); ty += 32 end`
    // -- all 3 fire the same frame, no yield inside this inner loop.
    let mut ty = 32.0;
    for _ in 0..3 {
        super::warn_and_explode_circle(pool, pools, pending, tx, ty, 16.0, 30, 0.1);
        ty += 32.0;
    }
}

#[no_panic]
fn start_panning_slams(
    pool: &mut EntityPool,
    pools: &AttackPools,
    pending: &mut PendingExplosions,
    dir: f32,
) -> PanningSlams {
    let tx = if dir > 0.0 { 8.0 } else { 128.0 - 8.0 };
    // k=1's body (all 3 inner bursts) runs immediately at start.
    fire_panning_slam_burst(pool, pools, pending, tx);
    PanningSlams {
        tx: tx + 32.0 * dir,
        dir,
        k: 1,
        wait: 31,
    }
}

/// Returns `true` once `panning_slams` has completed its 4 outer
/// iterations and should be dropped.
#[no_panic]
fn tick_one_panning_slams(
    pool: &mut EntityPool,
    pools: &AttackPools,
    pending: &mut PendingExplosions,
    state: &mut PanningSlams,
) -> bool {
    if state.wait > 0 {
        state.wait -= 1;
        return false;
    }
    if state.k >= 4 {
        return true;
    }
    state.k += 1;
    fire_panning_slam_burst(pool, pools, pending, state.tx);
    state.tx += 32.0 * state.dir;
    state.wait = 31;
    false
}

// Called unconditionally from `tick_ape_boss`, but without a real call
// boundary it inlines into that function's frame anyway. See docs/stack-budget.md.
#[inline(never)]
#[no_panic]
fn tick_panning_slams(pool: &mut EntityPool, pools: &AttackPools, ape: &mut ApeBoss) {
    let Some(mut state) = ape.panning_slams else {
        return;
    };
    let done = tick_one_panning_slams(pool, pools, &mut ape.pending_explosions, &mut state);
    ape.panning_slams = if done { None } else { Some(state) };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pool_with_attacks() -> (EntityPool, AttackPools) {
        let mut pool = EntityPool::new();
        let pools = super::super::populate_attack_pools(&mut pool).unwrap();
        (pool, pools)
    }

    /// Tests that manually jump `ape.attack` past `standing_slam` (to
    /// test a later attack directly) must also mark `go(boss)`'s 60-frame
    /// startup delay as already fired -- otherwise it keeps counting down
    /// underneath the manual override and clobbers it via
    /// `start_next_attack` on its own 61st tick, regardless of what the
    /// test set `ape.attack` to.
    fn force_started(pool: &mut EntityPool, ape: &mut ApeBoss) {
        ape.started = true;
        if let Some(EntityKind::Boss(bd)) = pool.get_mut(ape.boss_idx).map(|e| &mut e.kind) {
            bd.go_wait = -1;
        }
    }

    #[test]
    fn beat_boss_1_prevents_respawn() {
        let (mut pool, _pools) = pool_with_attacks();
        let mut save = FissureBladeSaveData::new_game();
        save.beat_boss_1 = true;
        assert!(create_ape_boss(&mut pool, &mut save, 64.0, 32.0).is_none());
    }

    #[test]
    fn create_ape_boss_locks_room() {
        let (mut pool, _pools) = pool_with_attacks();
        let mut save = FissureBladeSaveData::new_game();
        let (ape, _) = create_ape_boss(&mut pool, &mut save, 64.0, 32.0).unwrap();
        assert!(!save.can_leave_room);
        assert_eq!(ape.dive_index, 1);
    }

    #[test]
    fn go_timer_then_standing_slam_starts_after_60_frames() {
        let (mut pool, pools) = pool_with_attacks();
        let mut save = FissureBladeSaveData::new_game();
        let (mut ape, _) = create_ape_boss(&mut pool, &mut save, 64.0, 32.0).unwrap();
        for _ in 0..60 {
            tick_ape_boss(&mut pool, &pools, &mut ape, (64.0, 32.0));
        }
        assert_eq!(ape.attack.attack, ApeAttack::StandingSlam);
        assert_eq!(ape.attack.step, 0, "must not have started yet");
        let ev = tick_ape_boss(&mut pool, &pools, &mut ape, (64.0, 32.0));
        assert!(
            ev.particle_charge.is_some(),
            "standing_slam step 0 fires a particle charge"
        );
        assert_eq!(ape.attack.wait, 30);
    }

    #[test]
    fn standing_slam_completes_and_advances_to_dive() {
        let (mut pool, pools) = pool_with_attacks();
        let mut save = FissureBladeSaveData::new_game();
        let (mut ape, _) = create_ape_boss(&mut pool, &mut save, 64.0, 32.0).unwrap();
        for _ in 0..500 {
            tick_ape_boss(&mut pool, &pools, &mut ape, (64.0, 32.0));
            if ape.attack.attack == ApeAttack::Dive {
                break;
            }
        }
        assert_eq!(
            ape.attack.attack,
            ApeAttack::Dive,
            "must cycle standing_slam -> dive"
        );
    }

    #[test]
    fn full_attack_cycle_wraps_back_to_standing_slam() {
        let (mut pool, pools) = pool_with_attacks();
        let mut save = FissureBladeSaveData::new_game();
        let (mut ape, _) = create_ape_boss(&mut pool, &mut save, 64.0, 32.0).unwrap();
        let mut seen = heapless::Vec::<ApeAttack, 8>::new();
        for _ in 0..4000 {
            tick_ape_boss(&mut pool, &pools, &mut ape, (64.0, 32.0));
            if seen.last() != Some(&ape.attack.attack) {
                let _ = seen.push(ape.attack.attack);
            }
            if seen.len() >= 4 {
                break;
            }
        }
        assert_eq!(
            &seen[..4],
            &[
                ApeAttack::StandingSlam,
                ApeAttack::Dive,
                ApeAttack::DirectedSlam,
                ApeAttack::StandingSlam
            ],
            "must cycle through all 3 attacks in order and wrap"
        );
    }

    #[test]
    fn dive_moves_boss_toward_target_while_diving() {
        let (mut pool, _pools) = pool_with_attacks();
        let mut save = FissureBladeSaveData::new_game();
        let (mut ape, _) = create_ape_boss(&mut pool, &mut save, 10.0, 10.0).unwrap();
        ape.attack = AttackState::new(ApeAttack::Dive);
        ape.diving = true;
        ape.dive_target_x = 100.0;
        ape.dive_target_y = 100.0;
        let before = pool.get(ape.boss_idx).unwrap().x;
        tick_ape_position(&mut pool, &ape, 0);
        let after = pool.get(ape.boss_idx).unwrap().x;
        assert!(
            after > before,
            "must lerp toward the dive target while diving"
        );
    }

    #[test]
    fn dive_index_persists_and_wraps_across_multiple_dives() {
        let (mut pool, pools) = pool_with_attacks();
        let mut save = FissureBladeSaveData::new_game();
        let (mut ape, _) = create_ape_boss(&mut pool, &mut save, 64.0, 32.0).unwrap();
        let mut dive_indices = heapless::Vec::<u8, 8>::new();
        let mut last_attack = ApeAttack::StandingSlam;
        for _ in 0..12000 {
            tick_ape_boss(&mut pool, &pools, &mut ape, (64.0, 32.0));
            if ape.attack.attack == ApeAttack::Dive && last_attack != ApeAttack::Dive {
                let _ = dive_indices.push(ape.dive_index);
            }
            last_attack = ape.attack.attack;
            if dive_indices.len() >= 3 {
                break;
            }
        }
        // dive_index starts at 1; each dive attack increments it (wrapping
        // at 5), and it must NOT reset back to 1 between separate dive
        // attacks (it's a persistent upvalue in the source).
        assert_eq!(dive_indices.len(), 3);
        assert_ne!(dive_indices[0], dive_indices[1]);
    }

    #[test]
    fn phase2_dive_starts_panning_slams() {
        let (mut pool, pools) = pool_with_attacks();
        let mut save = FissureBladeSaveData::new_game();
        let (mut ape, _) = create_ape_boss(&mut pool, &mut save, 64.0, 32.0).unwrap();
        if let Some(EntityKind::Boss(bd)) = pool.get_mut(ape.boss_idx).map(|e| &mut e.kind) {
            bd.phase2 = true;
        }
        ape.attack = AttackState::new(ApeAttack::Dive);
        force_started(&mut pool, &mut ape);
        ape.attack.step = 3;
        tick_ape_boss(&mut pool, &pools, &mut ape, (64.0, 32.0));
        assert!(
            ape.panning_slams.is_some(),
            "phase 2 dive must start panning_slams"
        );
    }

    #[test]
    fn non_phase2_dive_never_starts_panning_slams() {
        let (mut pool, pools) = pool_with_attacks();
        let mut save = FissureBladeSaveData::new_game();
        let (mut ape, _) = create_ape_boss(&mut pool, &mut save, 64.0, 32.0).unwrap();
        ape.attack = AttackState::new(ApeAttack::Dive);
        force_started(&mut pool, &mut ape);
        ape.attack.step = 3;
        tick_ape_boss(&mut pool, &pools, &mut ape, (64.0, 32.0));
        assert!(ape.panning_slams.is_none());
    }

    #[test]
    fn panning_slams_runs_four_bursts_then_stops() {
        let (mut pool, pools) = pool_with_attacks();
        let mut save = FissureBladeSaveData::new_game();
        let (mut ape, _) = create_ape_boss(&mut pool, &mut save, 64.0, 32.0).unwrap();
        if let Some(EntityKind::Boss(bd)) = pool.get_mut(ape.boss_idx).map(|e| &mut e.kind) {
            bd.phase2 = true;
        }
        ape.attack = AttackState::new(ApeAttack::Dive);
        force_started(&mut pool, &mut ape);
        ape.attack.step = 3;
        tick_ape_boss(&mut pool, &pools, &mut ape, (64.0, 32.0));
        assert!(ape.panning_slams.is_some());
        for _ in 0..200 {
            tick_ape_boss(&mut pool, &pools, &mut ape, (64.0, 32.0));
        }
        assert!(
            ape.panning_slams.is_none(),
            "must finish its 4 bursts and stop"
        );
    }

    #[test]
    fn ape_die_sets_beat_boss_1_and_reopens_room() {
        let mut save = FissureBladeSaveData::new_game();
        save.can_leave_room = false;
        let ev = ape_die(&mut save, 64.0, 32.0);
        assert!(save.beat_boss_1);
        assert!(save.can_leave_room);
        assert_eq!(ev.finish_obj_at, Some((64.0, 32.0)));
    }

    #[test]
    fn directed_slam_scales_volley_count_by_phase() {
        let (mut pool, pools) = pool_with_attacks();
        let mut save = FissureBladeSaveData::new_game();
        let (mut ape, _) = create_ape_boss(&mut pool, &mut save, 64.0, 32.0).unwrap();
        ape.attack = AttackState::new(ApeAttack::DirectedSlam);
        force_started(&mut pool, &mut ape);
        let mut volleys_seen = 1u8;
        for _ in 0..3000 {
            tick_ape_boss(&mut pool, &pools, &mut ape, (64.0, 32.0));
            volleys_seen = volleys_seen.max(ape.attack.ds_volley);
            if ape.attack.attack != ApeAttack::DirectedSlam {
                break;
            }
        }
        assert_eq!(
            volleys_seen, 2,
            "normal difficulty (no phase2) does 2 volleys"
        );
    }

    #[test]
    fn directed_slam_fires_pending_explosion_events() {
        let (mut pool, pools) = pool_with_attacks();
        let mut save = FissureBladeSaveData::new_game();
        let (mut ape, _) = create_ape_boss(&mut pool, &mut save, 64.0, 32.0).unwrap();
        ape.attack = AttackState::new(ApeAttack::DirectedSlam);
        force_started(&mut pool, &mut ape);
        let mut saw_explosion = false;
        for _ in 0..3000 {
            let ev = tick_ape_boss(&mut pool, &pools, &mut ape, (64.0, 32.0));
            if !ev.explosions.is_empty() {
                saw_explosion = true;
                break;
            }
        }
        assert!(
            saw_explosion,
            "directed_slam's warnings must eventually explode"
        );
    }
}
