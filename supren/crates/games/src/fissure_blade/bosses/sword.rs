/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Sword boss — vishwa — port of `bosses.lua`'s `sword_boss`. Fought
//! twice: phase-1 (`true_phase2 == false`, 600 HP, 5 attacks) and
//! phase-2 (`true_phase2 == true`, 850 HP, 12 attacks). The standard
//! `BossData::phase2` HP-threshold still fires at 50% (track change /
//! camera flash) but attacks always use `true_phase2` instead.
//!
//! `sword_t_dir` persists across `sword_slash` attacks (init = 1.0).
//! Four projectile spawner `Deco` entities are created at corners and
//! reused by `projectile_volley`.

use super::super::Difficulty;
use super::super::entity::{self, DrawMode, EntityIdx, EntityKind, EntityPool, layer};
use super::super::save::FissureBladeSaveData;
use super::{
    AttackPools, Axis, BossData, BossDeathEvents, BossHitEvents, BossSpawnEvents, ExplosionEvents,
    MAX_PENDING_EXPLOSIONS, PendingExplosions, ProjectileData, RadialMotion, get_sword_from_pool,
    shoot_arena_laser, shoot_projectile, warn_and_explode_circle,
};
use crate::pico8::math::{Pico8Rng, p8_rnd};
use supren_no_panic::no_panic;

const MAX_CHAINED_STEPS: u8 = 48;

/// PICO-8's `atan2(dx, dy)` — angle in turns such that `p8_cos(t)` gives
/// the normalized x-component and `p8_sin(t)` gives the normalized y-component.
#[inline]
#[no_panic]
fn p8_atan2(dx: f32, dy: f32) -> f32 {
    let rad = supren_math::atan2(-dy, dx);
    let t = rad / core::f32::consts::TAU;
    t - supren_math::floor(t) as f32
}

// ── Spawner positions (sword boss's `projectile_positions`) ───────────
const SPAWNER_POSITIONS: [(f32, f32); 4] =
    [(28.0, 36.0), (100.0, 36.0), (100.0, 76.0), (28.0, 76.0)];

// ── Animation ────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SwordAnim {
    Idle,
    Slam,
    PrepQuickPulse,
    QuickPulse,
    PrepSwordUp,
    SwordSlashUp,
    PrepSwordDown,
    SwordSlashDown,
    Jumped,
    Float,
}

#[no_panic]
fn sword_anim_table(a: SwordAnim) -> (&'static [i32], u8, Option<SwordAnim>) {
    // `add_animation`'s own default `max_tic` (speed) is 3, not 6, when
    // omitted -- every state below explicitly passes 3 in the source
    // anyway (either via the 4th arg or by omission).
    match a {
        SwordAnim::Idle => (
            &[60, 60, 61, 62, 61, 62, 61, 60, 60, 60, 61, 60, 60, 60],
            3,
            None,
        ),
        SwordAnim::Slam => (&[63, 63, 64, 65], 3, Some(SwordAnim::Idle)),
        SwordAnim::PrepQuickPulse => (&[66], 3, None),
        SwordAnim::QuickPulse => (&[67, 68, 69], 3, Some(SwordAnim::PrepQuickPulse)),
        SwordAnim::PrepSwordUp => (&[74], 3, None),
        SwordAnim::SwordSlashUp => (&[74, 75, 76, 77], 3, Some(SwordAnim::Idle)),
        SwordAnim::PrepSwordDown => (&[70], 3, None),
        SwordAnim::SwordSlashDown => (&[70, 71, 72, 73], 3, Some(SwordAnim::Idle)),
        SwordAnim::Jumped => (&[-1], 3, None),
        SwordAnim::Float => (&[79, 80, 81, 82, 82, 82, 79, 82, 82, 82], 3, None),
    }
}

#[no_panic]
fn change_anim(state: &mut SwordAnim, frame: &mut u8, tic: &mut u8, new: SwordAnim) {
    *state = new;
    *frame = 0;
    *tic = 0;
}

// ── Attack state machine ──────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SwordAttack {
    SwordSlash,
    ProjectileVolley,
    DivingSlams,
    UltimateLasers,
    QuickLaser,
}

/// Phase-1 sequence (5 states).
const P1_STATES: [SwordAttack; 5] = [
    SwordAttack::SwordSlash,
    SwordAttack::SwordSlash,
    SwordAttack::ProjectileVolley,
    SwordAttack::SwordSlash,
    SwordAttack::DivingSlams,
];
/// Phase-2 sequence (12 states).
const P2_STATES: [SwordAttack; 12] = [
    SwordAttack::UltimateLasers,
    SwordAttack::SwordSlash,
    SwordAttack::SwordSlash,
    SwordAttack::QuickLaser,
    SwordAttack::SwordSlash,
    SwordAttack::SwordSlash,
    SwordAttack::QuickLaser,
    SwordAttack::SwordSlash,
    SwordAttack::ProjectileVolley,
    SwordAttack::SwordSlash,
    SwordAttack::SwordSlash,
    SwordAttack::DivingSlams,
];

#[no_panic]
fn attack_from_state(state: u8, true_phase2: bool) -> SwordAttack {
    if true_phase2 {
        P2_STATES[(state as usize).saturating_sub(1).min(11)]
    } else {
        P1_STATES[(state as usize).saturating_sub(1).min(4)]
    }
}

#[no_panic]
fn num_states(true_phase2: bool) -> u8 {
    if true_phase2 { 12 } else { 5 }
}

#[derive(Clone, Copy, Debug)]
struct AttackState {
    attack: SwordAttack,
    step: u8,
    wait: i32,
    // sword_slash
    slash_k: u8,
    num_slashes: u8,
    wait_after_dash: i32,
    initial_dir: f32,
    sword_idx: EntityIdx,
    swing_up: bool,
    // projectile_volley
    pv_spawner_k: u8,
    pv_fire_k: u8,
    pv_num_fires: u8,
    // diving_slams
    ds_dx: f32,
    ds_dy: f32,
    ds_warn_k: u8,
    ds_slam_k: u8,
    // ultimate_lasers
    ul_k: u8,
    ul_speed: f32,
    ul_dir: Axis,
    // quick_laser
    ql_flip: bool,
    ql_target_x: f32,
}

impl AttackState {
    #[no_panic]
    fn new(attack: SwordAttack) -> Self {
        Self {
            attack,
            step: 0,
            wait: 0,
            slash_k: 0,
            num_slashes: 0,
            wait_after_dash: 0,
            initial_dir: 0.0,
            sword_idx: 0,
            swing_up: false,
            pv_spawner_k: 0,
            pv_fire_k: 0,
            pv_num_fires: 0,
            ds_dx: 0.0,
            ds_dy: 0.0,
            ds_warn_k: 0,
            ds_slam_k: 0,
            ul_k: 0,
            ul_speed: 0.0,
            ul_dir: Axis::X,
            ql_flip: false,
            ql_target_x: 0.0,
        }
    }
}

// ── Public types ──────────────────────────────────────────────────────

pub struct SwordBoss {
    pub boss_idx: EntityIdx,
    pub true_phase2: bool,
    sword_t_dir: f32,
    spawner_idxs: [EntityIdx; 4],
    /// Each spawner has its own `add_animator` in the source (idle /
    /// prep_quick_pulse / quick_pulse), independent of the boss's own
    /// animation state -- reuses `SwordAnim`/`sword_anim_table` since the
    /// 3 states involved are shared verbatim between spawner and boss.
    spawner_anim: [SwordAnim; 4],
    spawner_anim_frame: [u8; 4],
    spawner_anim_tic: [u8; 4],
    anim_state: SwordAnim,
    anim_frame: u8,
    anim_tic: u8,
    started: bool,
    attack: AttackState,
    pending_explosions: PendingExplosions,
    body_block_hidden: bool,
}

#[derive(Default)]
pub struct SwordBossEvents {
    pub particle_charge: Option<(f32, f32, u8)>,
    /// `projectile_volley`'s "charge all 4 spawners" step fires 4
    /// simultaneous particle charges in the same source frame -- a
    /// single `Option` would silently drop 3 of them, so that step uses
    /// this instead (see `bosses/mod.rs`'s own `explosions` field for
    /// the same reasoning).
    pub particle_charges: heapless::Vec<(f32, f32, u8), 4>,
    pub particle_burst: Option<(f32, f32, u8)>,
    pub particle_burst_ex: Option<super::ParticleBurstSpec>,
    pub sfx: Option<u8>,
    pub camera_shake: Option<(f32, bool)>,
    pub explosions: heapless::Vec<ExplosionEvents, MAX_PENDING_EXPLOSIONS>,
    pub trail: Option<(f32, f32, f32, f32, u8)>,
    /// On death + freeze expired: trigger map load to (112, 48).
    pub load_next_level: bool,
}

// ── Construction ─────────────────────────────────────────────────────

// See ape.rs's `create_ape_boss` doc comment.
#[inline(never)]
#[no_panic]
pub fn create_sword_boss(
    pool: &mut EntityPool,
    save: &mut FissureBladeSaveData,
    x: f32,
    y: f32,
    true_phase2: bool,
) -> Option<(SwordBoss, BossSpawnEvents)> {
    // `if plr_stats.beat_boss_3 and not phase2 then create_fake_boss(x, y);
    // run_cutscene(..., "let us finish this.", go_to_finalboss_phase2);
    // stop_music(); return end` -- re-entering the phase-1 room after
    // already beating phase 1 should show a short inline cutscene and hop
    // straight to the phase-2 room, not silently do nothing. Not
    // reproduced here: this needs the `run_cutscene`/dialogue system,
    // which isn't ported yet (tracked separately alongside the other
    // cutscenes -- `final_boss_transition_cutscene`, `ending_cutscene`).
    if save.beat_boss_3 && !true_phase2 {
        return None;
    }
    let hp = if true_phase2 { 850.0 } else { 600.0 };
    let name = if true_phase2 {
        "vishwa, the mechanist"
    } else {
        "???"
    };
    let (boss_idx, mut spawn_ev) =
        super::create_boss(pool, save, x, y, 60, DrawMode::Normal, hp, 4.0, 6.0, name)?;
    // `play_track(phase2 and 52 or 0)` -- `sword_boss`'s own explicit call,
    // right after `create_boss`'s internal `play_track(0)`, overriding it
    // for the phase-2 fight's own distinct music track. Was previously
    // dropped entirely, leaving `spawn_ev.play_track` stuck at `Some(0)`
    // (from `create_boss`) even for the phase-2 fight.
    if true_phase2 {
        spawn_ev.play_track = Some(52);
    }

    // Set initial flip (boss faces left)
    if let Some(e) = pool.get_mut(boss_idx) {
        e.flip = true;
    }

    // Spawner entities for projectile_volley
    let mut spawner_idxs = [0u16; 4];
    for (i, (sx, sy)) in SPAWNER_POSITIONS.iter().enumerate() {
        if let Some(e_idx) = pool.spawn({
            let mut e = entity::Entity::new(*sx, *sy, 60);
            e.active = false;
            e.flip = *sx > 64.0;
            e
        }) {
            spawner_idxs[i] = e_idx;
        }
    }

    Some((
        SwordBoss {
            boss_idx,
            true_phase2,
            sword_t_dir: 1.0,
            spawner_idxs,
            spawner_anim: [SwordAnim::Idle; 4],
            spawner_anim_frame: [1; 4],
            spawner_anim_tic: [0; 4],
            anim_state: SwordAnim::Idle,
            anim_frame: 1,
            anim_tic: 0,
            started: false,
            attack: AttackState::new(SwordAttack::SwordSlash),
            pending_explosions: PendingExplosions::new(),
            body_block_hidden: false,
        },
        spawn_ev,
    ))
}

// ── Hit / die ─────────────────────────────────────────────────────────

#[no_panic]
pub fn sword_die(
    save: &mut FissureBladeSaveData,
    boss_x: f32,
    boss_y: f32,
    true_phase2: bool,
) -> BossDeathEvents {
    if true_phase2 {
        save.beat_boss_3_phase2 = true;
    } else {
        save.beat_boss_3 = true;
    }
    super::boss_death(save, boss_x, boss_y)
}

#[no_panic]
pub fn sword_hit(
    pool: &mut EntityPool,
    sb: &SwordBoss,
    other: &mut entity::Entity,
    difficulty: Difficulty,
    save: &mut FissureBladeSaveData,
) -> (BossHitEvents, Option<BossDeathEvents>) {
    let Some(mut boss_entity) = pool.get(sb.boss_idx).copied() else {
        return (BossHitEvents::default(), None);
    };
    let hit_ev = super::boss_collision(&mut boss_entity, other, difficulty, save);
    let death_ev = if hit_ev.died {
        Some(sword_die(
            save,
            boss_entity.x,
            boss_entity.y,
            sb.true_phase2,
        ))
    } else {
        None
    };
    if let Some(slot) = pool.get_mut(sb.boss_idx) {
        *slot = boss_entity;
    }
    (hit_ev, death_ev)
}

// ── Tick ──────────────────────────────────────────────────────────────

/// Unlike ape/wizard, the source's `sword_boss:update()` does **not** call
/// `show_boss_finish_on_death` at all — this boss is fought via a map
/// transition (`map_x, map_y = 112, 48; load_level = true`), not the
/// flash/shake/deactivate/stop-music sequence the other two bosses use.
/// So `freeze_time` is threaded in here directly, matching the source's
/// own `if boss.dying and freeze_time <= 0 then ... end` literally,
/// rather than routing through `show_boss_finish_on_death`.
// See wizard.rs's `tick_wizard_boss` doc comment.
#[inline(never)]
#[no_panic]
pub fn tick_sword_boss(
    pool: &mut EntityPool,
    pools: &AttackPools,
    sb: &mut SwordBoss,
    player_pos: (f32, f32),
    rng: &mut Pico8Rng,
    freeze_time: i32,
) -> SwordBossEvents {
    let mut ev = SwordBossEvents::default();

    let Some(boss_entity) = pool.get(sb.boss_idx).copied() else {
        return ev;
    };
    if !boss_entity.active {
        return ev;
    }
    let EntityKind::Boss(boss_data) = boss_entity.kind else {
        return ev;
    };

    // `boss:update()`: `if boss.dying and freeze_time <= 0 then ... end`.
    if boss_data.dying {
        if freeze_time <= 0 {
            ev.load_next_level = true;
        }
        return ev;
    }

    let mut go_just_fired = false;
    if let Some(e) = pool.get_mut(sb.boss_idx)
        && let EntityKind::Boss(bd) = &mut e.kind
    {
        go_just_fired = bd.tick_go_timer();
    }
    if go_just_fired {
        sb.started = true;
        if let Some(EntityKind::Boss(fresh)) = pool.get(sb.boss_idx).map(|e| e.kind) {
            start_next_attack(pool, sb, fresh);
        }
    }

    for _ in 0..MAX_CHAINED_STEPS {
        if !sb.started {
            break;
        }
        let Some(boss_entity) = pool.get(sb.boss_idx).copied() else {
            break;
        };
        let EntityKind::Boss(boss_data) = boss_entity.kind else {
            break;
        };
        if sb.attack.wait > 0 {
            sb.attack.wait -= 1;
            break;
        }
        let finished = tick_attack_step(
            pool,
            pools,
            sb,
            &boss_entity,
            boss_data,
            player_pos,
            rng,
            &mut ev,
        );
        if finished {
            start_next_attack(pool, sb, boss_data);
        }
        if sb.attack.wait > 0 {
            break;
        }
    }

    // Animation tick
    let (frames, speed, next) = sword_anim_table(sb.anim_state);
    let (spr, completed) =
        entity::animate_tick(frames, speed, &mut sb.anim_frame, &mut sb.anim_tic);
    if let Some(e) = pool.get_mut(sb.boss_idx) {
        e.spr = spr;
    }
    if completed && let Some(next_state) = next {
        change_anim(
            &mut sb.anim_state,
            &mut sb.anim_frame,
            &mut sb.anim_tic,
            next_state,
        );
        if let Some(e) = pool.get_mut(sb.boss_idx) {
            e.spr = sword_anim_table(next_state).0[0];
        }
    }

    // Each projectile spawner has its own independent animator in the
    // source (`add_animator(gm)`), ticked every frame it's active.
    for k in 0..4 {
        let idx = sb.spawner_idxs[k];
        let is_active = pool.get(idx).map(|e| e.active).unwrap_or(false);
        if !is_active {
            continue;
        }
        let (frames, speed, next) = sword_anim_table(sb.spawner_anim[k]);
        let (spr, completed) = entity::animate_tick(
            frames,
            speed,
            &mut sb.spawner_anim_frame[k],
            &mut sb.spawner_anim_tic[k],
        );
        if let Some(e) = pool.get_mut(idx) {
            e.spr = spr;
        }
        if completed && let Some(next_state) = next {
            change_anim(
                &mut sb.spawner_anim[k],
                &mut sb.spawner_anim_frame[k],
                &mut sb.spawner_anim_tic[k],
                next_state,
            );
            if let Some(e) = pool.get_mut(idx) {
                e.spr = sword_anim_table(next_state).0[0];
            }
        }
    }

    ev.explosions = super::tick_pending_explosions(pool, pools, &mut sb.pending_explosions);
    ev
}

#[no_panic]
fn start_next_attack(pool: &mut EntityPool, sb: &mut SwordBoss, mut boss_data: BossData) {
    super::advance_boss_state(&mut boss_data.state, num_states(sb.true_phase2));
    if let Some(EntityKind::Boss(bd)) = pool.get_mut(sb.boss_idx).map(|e| &mut e.kind) {
        *bd = boss_data;
    }
    sb.attack = AttackState::new(attack_from_state(boss_data.state, sb.true_phase2));
}

#[allow(clippy::too_many_arguments)]
#[no_panic]
fn tick_attack_step(
    pool: &mut EntityPool,
    pools: &AttackPools,
    sb: &mut SwordBoss,
    boss_entity: &entity::Entity,
    boss_data: BossData,
    player_pos: (f32, f32),
    rng: &mut Pico8Rng,
    ev: &mut SwordBossEvents,
) -> bool {
    match sb.attack.attack {
        SwordAttack::SwordSlash => tick_sword_slash(pool, pools, sb, boss_entity, player_pos, ev),
        SwordAttack::ProjectileVolley => {
            tick_projectile_volley(pool, pools, sb, boss_entity, boss_data, player_pos, ev)
        }
        SwordAttack::DivingSlams => {
            tick_diving_slams(pool, pools, sb, boss_entity, boss_data, player_pos, rng, ev)
        }
        SwordAttack::UltimateLasers => tick_ultimate_lasers(pool, pools, sb, boss_entity, ev),
        SwordAttack::QuickLaser => tick_quick_laser(pool, pools, sb, boss_entity, ev),
    }
}

// ── dash_to_position helper ──────────────────────────────────────────
#[no_panic]
fn do_dash(
    pool: &mut EntityPool,
    sb: &mut SwordBoss,
    boss_entity: &entity::Entity,
    tx: f32,
    ty: f32,
    ev: &mut SwordBossEvents,
) {
    let bx = boss_entity.x;
    let by = boss_entity.y;
    if let Some(e) = pool.get_mut(sb.boss_idx) {
        e.flip = tx < bx;
        e.x = tx;
        e.y = ty;
    }
    ev.trail = Some((bx, by, tx, ty, 8));
    ev.sfx = Some(46);
}

// `tick_attack_step`'s `match sb.attack.attack` runs exactly one of these
// five handlers per call, but without a real call boundary they all inline
// together into it regardless. See docs/stack-budget.md.
// ── sword_slash ───────────────────────────────────────────────────────
#[inline(never)]
#[no_panic]
fn tick_sword_slash(
    pool: &mut EntityPool,
    pools: &AttackPools,
    sb: &mut SwordBoss,
    boss_entity: &entity::Entity,
    player_pos: (f32, f32),
    ev: &mut SwordBossEvents,
) -> bool {
    let (px, py) = player_pos;
    let bx = boss_entity.x;
    let by = boss_entity.y;
    match sb.attack.step {
        0 => {
            // Init
            sb.attack.num_slashes = if sb.true_phase2 { 1 } else { 2 };
            sb.attack.wait_after_dash = if sb.true_phase2 { 10 } else { 15 };
            sb.attack.slash_k = 1;
            sb.attack.initial_dir = 1.0;
            // First slash always dashes
            let (tx, ty) = dash_target(bx, by, px, py, sb.sword_t_dir);
            do_dash(pool, sb, boss_entity, tx, ty, ev);
            sb.attack.step = 1;
            sb.attack.wait = sb.attack.wait_after_dash;
            false
        }
        1 => {
            // After dash: flip sword_t_dir, spawn sword
            sb.sword_t_dir = -sb.sword_t_dir;
            let bx2 = pool.get(sb.boss_idx).map(|e| e.x).unwrap_or(bx);
            let by2 = pool.get(sb.boss_idx).map(|e| e.y).unwrap_or(by);
            let angle = p8_atan2(px - bx2, py - by2);
            if let Some(e) = pool.get_mut(sb.boss_idx) {
                e.flip = px < bx2;
            }
            let sword_idx = get_sword_from_pool(pools, pool);
            if let Some(e) = pool.get_mut(sword_idx) {
                e.active = true;
                if let EntityKind::Sword(ref mut sd) = e.kind {
                    sd.swinging = false;
                    sd.time = angle + sb.attack.initial_dir * 0.3;
                    sd.cx = bx2;
                    sd.cy = by2;
                    sd.spin_speed = 0.0;
                    // `sword.x, sword.y = sword.compute_pos()` -- called
                    // with no argument here, defaulting to radius 20 (NOT
                    // the 18 used by the sword's own regular per-frame
                    // `sword:update()`); this one-time spawn position is
                    // deliberately at the wider radius for exactly one frame.
                    let (sx, sy) = sd.compute_pos(20.0);
                    e.x = sx;
                    e.y = sy;
                    ev.particle_burst_ex = Some(super::ParticleBurstSpec {
                        x: sx,
                        y: sy,
                        num: 10,
                        min_speed: 7.0,
                        max_speed: 10.0,
                        drag: 0.7,
                        radius: 2.0,
                        radius_fade: 0.9,
                        color: 8,
                        lifetime: 10,
                    });
                }
            }
            sb.attack.sword_idx = sword_idx;
            ev.sfx = Some(58);
            ev.camera_shake = Some((0.05, false));
            sb.attack.step = 2;
            sb.attack.wait = 15;
            false
        }
        2 => {
            // Compute swing direction, start swing — read boss fields before
            // the mutable borrow of the sword to avoid a borrow conflict.
            let bx2 = pool.get(sb.boss_idx).map(|e| e.x).unwrap_or(bx);
            let by2 = pool.get(sb.boss_idx).map(|e| e.y).unwrap_or(by);
            let flip = pool.get(sb.boss_idx).map(|e| e.flip).unwrap_or(false);
            let swing_up = flip == (sb.attack.initial_dir > 0.0);
            sb.attack.swing_up = swing_up;
            let anim = if swing_up {
                SwordAnim::PrepSwordUp
            } else {
                SwordAnim::PrepSwordDown
            };
            change_anim(
                &mut sb.anim_state,
                &mut sb.anim_frame,
                &mut sb.anim_tic,
                anim,
            );
            if let Some(e) = pool.get_mut(sb.attack.sword_idx)
                && let EntityKind::Sword(ref mut sd) = e.kind
            {
                sd.swinging = true;
                sd.spin_speed = sb.attack.initial_dir / 30.0;
                // Update pivot to current boss pos
                sd.cx = bx2;
                sd.cy = by2;
            }
            sb.attack.step = 3;
            sb.attack.wait = 3;
            false
        }
        3 => {
            if let Some(e) = pool.get_mut(sb.attack.sword_idx)
                && let EntityKind::Sword(ref mut sd) = e.kind
            {
                sd.spin_speed = sb.attack.initial_dir / 100.0;
            }
            sb.attack.step = 4;
            sb.attack.wait = 3;
            false
        }
        4 => {
            if let Some(e) = pool.get_mut(sb.attack.sword_idx)
                && let EntityKind::Sword(ref mut sd) = e.kind
            {
                sd.spin_speed = 0.0;
            }
            sb.attack.step = 5;
            sb.attack.wait = 2;
            false
        }
        5 => {
            let anim = if sb.attack.swing_up {
                SwordAnim::SwordSlashUp
            } else {
                SwordAnim::SwordSlashDown
            };
            change_anim(
                &mut sb.anim_state,
                &mut sb.anim_frame,
                &mut sb.anim_tic,
                anim,
            );
            ev.sfx = Some(59);
            if let Some(e) = pool.get_mut(sb.attack.sword_idx)
                && let EntityKind::Sword(ref mut sd) = e.kind
            {
                sd.spin_speed = -sb.attack.initial_dir / 10.0;
            }
            sb.attack.initial_dir = -sb.attack.initial_dir;
            sb.attack.step = 6;
            sb.attack.wait = 7;
            false
        }
        6 => {
            if let Some(e) = pool.get_mut(sb.attack.sword_idx) {
                e.active = false;
            }
            let inter = if sb.true_phase2 { 8 } else { 18 };
            sb.attack.step = 7;
            sb.attack.wait = inter;
            false
        }
        7 => {
            // Check for another slash or end
            if sb.attack.slash_k < sb.attack.num_slashes {
                sb.attack.slash_k += 1;
                let bx2 = pool.get(sb.boss_idx).map(|e| e.x).unwrap_or(bx);
                let by2 = pool.get(sb.boss_idx).map(|e| e.y).unwrap_or(by);
                let dx = px - bx2;
                let dy = py - by2;
                let sq = dx * dx + dy * dy;
                if sq > 256.0 {
                    let boss_ent2 = pool.get(sb.boss_idx).copied();
                    if let Some(be2) = boss_ent2 {
                        let (tx, ty) = dash_target(bx2, by2, px, py, sb.sword_t_dir);
                        do_dash(pool, sb, &be2, tx, ty, ev);
                    }
                    sb.attack.step = 1;
                    sb.attack.wait = sb.attack.wait_after_dash;
                } else {
                    // No dash — zero-wait jump back to step 1
                    sb.attack.step = 1;
                    sb.attack.wait = 0;
                }
                false
            } else {
                let post = if sb.true_phase2 { 0 } else { 20 };
                sb.attack.step = 8;
                sb.attack.wait = post;
                false
            }
        }
        _ => true,
    }
}

#[no_panic]
fn dash_target(bx: f32, by: f32, px: f32, py: f32, sword_t_dir: f32) -> (f32, f32) {
    let (tx, ty) = super::super::entity::clamp_vec_to_length(px - bx, py - by, 16.0);
    let target_x = (px + tx * sword_t_dir).clamp(28.0, 100.0);
    let target_y = (py + ty * sword_t_dir).clamp(36.0, 76.0);
    (target_x, target_y)
}

// ── projectile_volley ─────────────────────────────────────────────────
// See `tick_sword_slash`'s doc comment.
#[inline(never)]
#[no_panic]
fn tick_projectile_volley(
    pool: &mut EntityPool,
    pools: &AttackPools,
    sb: &mut SwordBoss,
    boss_entity: &entity::Entity,
    _boss_data: BossData,
    player_pos: (f32, f32),
    ev: &mut SwordBossEvents,
) -> bool {
    let bx = boss_entity.x;
    let by = boss_entity.y;
    let (px, py) = player_pos;
    match sb.attack.step {
        0 => {
            // Visit spawner 0
            sb.attack.pv_spawner_k = 0;
            sb.attack.pv_num_fires = if sb.true_phase2 { 6 } else { 4 };
            sb.attack.pv_fire_k = 0;
            let (sx, sy) = SPAWNER_POSITIONS[0];
            let be = pool.get(sb.boss_idx).copied();
            if let Some(be) = be {
                do_dash(pool, sb, &be, sx, sy, ev);
            }
            if let Some(e) = pool.get_mut(sb.spawner_idxs[0]) {
                e.active = true;
                e.flip = sx > 64.0;
            }
            change_anim(
                &mut sb.spawner_anim[0],
                &mut sb.spawner_anim_frame[0],
                &mut sb.spawner_anim_tic[0],
                SwordAnim::Idle,
            );
            sb.attack.step = 1;
            sb.attack.wait = 10;
            false
        }
        1 => {
            // Visit remaining spawners 1..3
            sb.attack.pv_spawner_k += 1;
            let k = sb.attack.pv_spawner_k as usize;
            if k < 4 {
                let (sx, sy) = SPAWNER_POSITIONS[k];
                let be = pool.get(sb.boss_idx).copied();
                if let Some(be) = be {
                    do_dash(pool, sb, &be, sx, sy, ev);
                }
                if let Some(e) = pool.get_mut(sb.spawner_idxs[k]) {
                    e.active = true;
                    e.flip = sx > 64.0;
                }
                change_anim(
                    &mut sb.spawner_anim[k],
                    &mut sb.spawner_anim_frame[k],
                    &mut sb.spawner_anim_tic[k],
                    SwordAnim::Idle,
                );
                if k < 3 {
                    sb.attack.wait = 10;
                    // stay step 1
                } else {
                    sb.attack.step = 2;
                    sb.attack.wait = 10;
                }
            } else {
                sb.attack.step = 2;
                sb.attack.wait = 0;
            }
            false
        }
        2 => {
            // Dash to center
            let bx2 = pool.get(sb.boss_idx).map(|e| e.x).unwrap_or(bx);
            let by2 = pool.get(sb.boss_idx).map(|e| e.y).unwrap_or(by);
            let be = pool.get(sb.boss_idx).copied();
            if let Some(be) = be {
                do_dash(pool, sb, &be, 64.0, 64.0, ev);
                let _ = (bx2, by2);
            }
            sb.attack.step = 3;
            sb.attack.wait = 30;
            false
        }
        3 => {
            let bx2 = pool.get(sb.boss_idx).map(|e| e.x).unwrap_or(64.0);
            let by2 = pool.get(sb.boss_idx).map(|e| e.y).unwrap_or(64.0);
            ev.particle_charge = Some((bx2, by2, 8));
            ev.sfx = Some(53);
            sb.attack.step = 4;
            sb.attack.wait = 30;
            false
        }
        4 => {
            // Charge all 4 spawners simultaneously (same source frame) --
            // `ev.particle_charge` would only keep the last one.
            for (k, (sx, sy)) in SPAWNER_POSITIONS.iter().copied().enumerate() {
                let _ = ev.particle_charges.push((sx, sy, 8));
                ev.sfx = Some(53);
                change_anim(
                    &mut sb.spawner_anim[k],
                    &mut sb.spawner_anim_frame[k],
                    &mut sb.spawner_anim_tic[k],
                    SwordAnim::PrepQuickPulse,
                );
            }
            sb.attack.step = 5;
            sb.attack.wait = 30;
            false
        }
        5 => {
            // Fire one round from all spawners
            if sb.attack.pv_fire_k < sb.attack.pv_num_fires {
                sb.attack.pv_fire_k += 1;
                let last_round = sb.attack.pv_fire_k == sb.attack.pv_num_fires;
                for (k, (sx, sy)) in SPAWNER_POSITIONS.iter().copied().enumerate() {
                    shoot_projectile(pool, pools, sx, sy, px, py, 1.0, 2.0, false);
                    change_anim(
                        &mut sb.spawner_anim[k],
                        &mut sb.spawner_anim_frame[k],
                        &mut sb.spawner_anim_tic[k],
                        SwordAnim::QuickPulse,
                    );
                    if last_round && let Some(e) = pool.get_mut(sb.spawner_idxs[k]) {
                        e.active = false;
                    }
                }
                ev.camera_shake = Some((0.15, false));
                let extra = if sb.attack.pv_fire_k.is_multiple_of(2) {
                    23
                } else {
                    0
                };
                sb.attack.wait = 7 + extra;
                if last_round {
                    sb.attack.step = 6;
                    sb.attack.wait = 7 + extra;
                }
            } else {
                sb.attack.step = 6;
                sb.attack.wait = 90;
            }
            false
        }
        6 => {
            sb.attack.step = 7;
            sb.attack.wait = 90;
            false
        }
        _ => true,
    }
}

// ── diving_slams ──────────────────────────────────────────────────────
#[allow(clippy::too_many_arguments)]
// See `tick_sword_slash`'s doc comment.
#[inline(never)]
#[no_panic]
fn tick_diving_slams(
    pool: &mut EntityPool,
    pools: &AttackPools,
    sb: &mut SwordBoss,
    boss_entity: &entity::Entity,
    _boss_data: BossData,
    _player_pos: (f32, f32),
    rng: &mut Pico8Rng,
    ev: &mut SwordBossEvents,
) -> bool {
    let bx = boss_entity.x;
    let by = boss_entity.y;
    match sb.attack.step {
        0 => {
            ev.particle_charge = Some((bx, by, 8));
            sb.attack.step = 1;
            sb.attack.wait = 30;
            false
        }
        1 => {
            // Fly offscreen
            ev.trail = Some((bx, by, bx, -10.0, 8));
            ev.sfx = Some(44);
            // Source only draws a trail to y=-10. Boss position stays on
            // ground so its persistent shadow remains visible during jump.
            change_anim(
                &mut sb.anim_state,
                &mut sb.anim_frame,
                &mut sb.anim_tic,
                SwordAnim::Jumped,
            );
            // Hide body block
            if let Some(EntityKind::Boss(bd)) = pool.get(sb.boss_idx).map(|e| e.kind)
                && let Some(bb) = pool.get_mut(bd.body_block)
            {
                bb.active = false;
            }
            sb.body_block_hidden = true;
            // Choose random dx
            sb.attack.ds_dx = if p8_rnd(rng, 1.0) > 0.5 { 1.0 } else { -1.0 };
            sb.attack.ds_dy = -1.0;
            sb.attack.ds_warn_k = 0;
            sb.attack.step = 2;
            sb.attack.wait = 30;
            false
        }
        2 => {
            // Two warning circles
            if sb.attack.ds_warn_k < 2 {
                let wx = 64.0 + sb.attack.ds_dx * 24.0;
                let wy = 64.0 + 24.0 * sb.attack.ds_dy;
                // `warn_and_explode_circle(x,y,24,41)` -- `shake` is
                // omitted, defaulting to 0.25 in the source, not 0.15.
                warn_and_explode_circle(
                    pool,
                    pools,
                    &mut sb.pending_explosions,
                    wx,
                    wy,
                    24.0,
                    41,
                    0.25,
                );
                sb.attack.ds_dx = -sb.attack.ds_dx;
                sb.attack.ds_dy = -sb.attack.ds_dy;
                sb.attack.ds_warn_k += 1;
                sb.attack.wait = 20;
                if sb.attack.ds_warn_k >= 2 {
                    sb.attack.step = 3;
                    // No extra flip here -- after 2 flips in the warning loop,
                    // dx/dy are already back to their starting values, and the
                    // source's slam loop uses those same values directly for
                    // its own first iteration (so the first slam lands at the
                    // same spot as the first warning circle). An extra flip
                    // here would desync the slam locations from their own
                    // telegraphs.
                    sb.attack.ds_slam_k = 0;
                }
            } else {
                sb.attack.step = 3;
                sb.attack.wait = 0;
            }
            false
        }
        3 => {
            // Two slams
            if sb.attack.ds_slam_k < 2 {
                let tx = 64.0 + sb.attack.ds_dx * 24.0;
                let ty = 64.0 + sb.attack.ds_dy * 24.0;
                change_anim(
                    &mut sb.anim_state,
                    &mut sb.anim_frame,
                    &mut sb.anim_tic,
                    SwordAnim::Slam,
                );
                ev.trail = Some((tx, -10.0, tx, ty, 8));
                if let Some(e) = pool.get_mut(sb.boss_idx) {
                    e.x = tx;
                    e.y = ty;
                    e.spr = 63;
                }
                // 4 radial projectiles at this slam point
                for k2 in 1u8..=4 {
                    let idx = pools.projectiles.get_from_pool(pool);
                    if let Some(e) = pool.get_mut(idx) {
                        e.x = tx;
                        e.y = ty;
                        e.vx = 0.0;
                        e.vy = 0.0;
                        e.active = true;
                        if let Some(c) = e.collider.as_mut() {
                            c.radius = 3.0;
                            c.layer = layer::ENEMY_ATTACK;
                        }
                        e.kind = EntityKind::Projectile(ProjectileData {
                            is_player_owned: false,
                            radial: Some(RadialMotion {
                                radial_dist: 1.0,
                                d_rad: 0.5,
                                cx: tx,
                                cy: ty,
                                radial_offset: k2 as f32 / 4.0,
                            }),
                        });
                    }
                }
                ev.camera_shake = Some((0.3, true));
                sb.attack.ds_dx = -sb.attack.ds_dx;
                sb.attack.ds_dy = -sb.attack.ds_dy;
                sb.attack.ds_slam_k += 1;
                sb.attack.wait = 20;
                if sb.attack.ds_slam_k >= 2 {
                    sb.attack.step = 4;
                }
            } else {
                sb.attack.step = 4;
                sb.attack.wait = 0;
            }
            false
        }
        4 => {
            // Dash to center, restore body block
            let be = pool.get(sb.boss_idx).copied();
            if let Some(be) = be {
                do_dash(pool, sb, &be, 64.0, 64.0, ev);
            }
            if sb.body_block_hidden {
                if let Some(EntityKind::Boss(bd)) = pool.get(sb.boss_idx).map(|e| e.kind)
                    && let Some(bb) = pool.get_mut(bd.body_block)
                {
                    bb.active = true;
                }
                sb.body_block_hidden = false;
            }
            sb.attack.step = 5;
            sb.attack.wait = 30;
            false
        }
        5 => {
            let r_max = if sb.true_phase2 { 40.0 } else { 30.0 };
            // `warn_and_explode_circle(64,64,r_max,30)` -- `shake` omitted,
            // defaults to 0.25 in the source, not 0.15.
            warn_and_explode_circle(
                pool,
                pools,
                &mut sb.pending_explosions,
                64.0,
                64.0,
                r_max,
                30,
                0.25,
            );
            sb.attack.step = 6;
            sb.attack.wait = 30;
            false
        }
        6 => {
            change_anim(
                &mut sb.anim_state,
                &mut sb.anim_frame,
                &mut sb.anim_tic,
                SwordAnim::Slam,
            );
            ev.camera_shake = Some((0.3, true));
            sb.attack.step = 7;
            sb.attack.wait = 75;
            false
        }
        _ => true,
    }
}

// ── ultimate_lasers ───────────────────────────────────────────────────
// See `tick_sword_slash`'s doc comment.
#[inline(never)]
#[no_panic]
fn tick_ultimate_lasers(
    pool: &mut EntityPool,
    pools: &AttackPools,
    sb: &mut SwordBoss,
    boss_entity: &entity::Entity,
    ev: &mut SwordBossEvents,
) -> bool {
    let bx = boss_entity.x;
    let by = boss_entity.y;
    match sb.attack.step {
        0 => {
            // Dash to center
            let be = pool.get(sb.boss_idx).copied();
            if let Some(be) = be {
                do_dash(pool, sb, &be, 64.0, 64.0, ev);
            }
            sb.attack.step = 1;
            sb.attack.wait = 30;
            false
        }
        1 => {
            change_anim(
                &mut sb.anim_state,
                &mut sb.anim_frame,
                &mut sb.anim_tic,
                SwordAnim::Float,
            );
            ev.sfx = Some(56);
            ev.particle_charge = Some((bx, by, 8));
            sb.attack.step = 2;
            sb.attack.wait = 30;
            false
        }
        2 => {
            // Second charge
            let bx2 = pool.get(sb.boss_idx).map(|e| e.x).unwrap_or(bx);
            let by2 = pool.get(sb.boss_idx).map(|e| e.y).unwrap_or(by);
            ev.sfx = Some(56);
            ev.particle_charge = Some((bx2, by2, 8));
            sb.attack.ul_k = 0;
            sb.attack.ul_speed = 1.5;
            // `dirs = split("y,x")`, `dirs[k%2+1]` for 1-indexed k: k=1 ->
            // dirs[2]="x", k=2 -> dirs[1]="y", k=3 -> "x", ... i.e. odd k
            // (1-indexed) fires "x", even k fires "y".
            sb.attack.ul_dir = Axis::X;
            sb.attack.step = 3;
            sb.attack.wait = 30;
            false
        }
        3 => {
            // Fire one laser per step-3 pass
            if sb.attack.ul_k < 8 {
                // 0-indexed `ul_k` even <=> 1-indexed Lua `k` odd -> "x".
                let dir = if sb.attack.ul_k.is_multiple_of(2) {
                    Axis::X
                } else {
                    Axis::Y
                };
                shoot_arena_laser(pool, pools, dir, sb.attack.ul_speed);
                // speed flips sign every other shot
                if sb.attack.ul_k % 2 == 1 {
                    sb.attack.ul_speed = -sb.attack.ul_speed;
                }
                sb.attack.ul_k += 1;
                sb.attack.wait = 45;
                if sb.attack.ul_k >= 8 {
                    sb.attack.step = 4;
                }
            } else {
                sb.attack.step = 4;
                sb.attack.wait = 0;
            }
            false
        }
        4 => {
            sb.attack.step = 5;
            sb.attack.wait = 30;
            false
        }
        5 => {
            change_anim(
                &mut sb.anim_state,
                &mut sb.anim_frame,
                &mut sb.anim_tic,
                SwordAnim::Idle,
            );
            sb.attack.step = 6;
            sb.attack.wait = 30;
            false
        }
        _ => true,
    }
}

// ── quick_laser ───────────────────────────────────────────────────────
// See `tick_sword_slash`'s doc comment.
#[inline(never)]
#[no_panic]
fn tick_quick_laser(
    pool: &mut EntityPool,
    pools: &AttackPools,
    sb: &mut SwordBoss,
    boss_entity: &entity::Entity,
    ev: &mut SwordBossEvents,
) -> bool {
    let bx = boss_entity.x;
    let by = boss_entity.y;
    match sb.attack.step {
        0 => {
            // dash to left (28) or right (100) depending on current x
            let target_x = if bx > 64.0 { 28.0 } else { 100.0 };
            sb.attack.ql_target_x = target_x;
            let be = pool.get(sb.boss_idx).copied();
            if let Some(be) = be {
                do_dash(pool, sb, &be, target_x, 64.0, ev);
            }
            // After dash, boss.x = target_x
            // boss.flip = boss.x > 64 (after the dash)
            let flip = target_x > 64.0;
            sb.attack.ql_flip = flip;
            if let Some(e) = pool.get_mut(sb.boss_idx) {
                e.flip = flip;
            }
            sb.attack.step = 1;
            sb.attack.wait = 15;
            false
        }
        1 => {
            let bx2 = pool.get(sb.boss_idx).map(|e| e.x).unwrap_or(bx);
            let by2 = pool.get(sb.boss_idx).map(|e| e.y).unwrap_or(by);
            change_anim(
                &mut sb.anim_state,
                &mut sb.anim_frame,
                &mut sb.anim_tic,
                SwordAnim::PrepQuickPulse,
            );
            ev.sfx = Some(56);
            ev.particle_charge = Some((bx2, by2, 8));
            sb.attack.step = 2;
            sb.attack.wait = 15;
            false
        }
        2 => {
            change_anim(
                &mut sb.anim_state,
                &mut sb.anim_frame,
                &mut sb.anim_tic,
                SwordAnim::QuickPulse,
            );
            let speed = if sb.attack.ql_flip { -1.5 } else { 1.5 };
            shoot_arena_laser(pool, pools, Axis::X, speed);
            sb.attack.step = 3;
            sb.attack.wait = 30;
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

    fn pool_with_sword(true_phase2: bool) -> (EntityPool, AttackPools, SwordBoss) {
        let mut pool = EntityPool::new();
        let pools = populate_attack_pools(&mut pool).unwrap();
        let mut save = FissureBladeSaveData::new_game();
        let mut rng = Pico8Rng::new();
        rng.srand(42);
        let (sb, _ev) = create_sword_boss(&mut pool, &mut save, 64.0, 56.0, true_phase2).unwrap();
        (pool, pools, sb)
    }

    #[test]
    fn create_sword_boss_skip_if_beaten() {
        let mut pool = EntityPool::new();
        let mut save = FissureBladeSaveData::new_game();
        save.beat_boss_3 = true;
        assert!(create_sword_boss(&mut pool, &mut save, 64.0, 56.0, false).is_none());
    }

    #[test]
    fn create_sword_boss_phase2_always_spawns() {
        let mut pool = EntityPool::new();
        let mut save = FissureBladeSaveData::new_game();
        save.beat_boss_3 = true;
        assert!(create_sword_boss(&mut pool, &mut save, 64.0, 56.0, true).is_some());
    }

    #[test]
    fn sword_die_sets_correct_flag() {
        let (pool, _pools, sb) = pool_with_sword(false);
        let mut save = FissureBladeSaveData::new_game();
        let e = pool.get(sb.boss_idx).unwrap();
        sword_die(&mut save, e.x, e.y, false);
        assert!(save.beat_boss_3);
        assert!(!save.beat_boss_3_phase2);

        let mut save2 = FissureBladeSaveData::new_game();
        sword_die(&mut save2, e.x, e.y, true);
        assert!(save2.beat_boss_3_phase2);
    }

    #[test]
    fn p1_has_5_states_p2_has_12() {
        assert_eq!(num_states(false), 5);
        assert_eq!(num_states(true), 12);
    }

    #[test]
    fn p8_atan2_right_is_zero() {
        let t = p8_atan2(1.0, 0.0);
        assert!(t.abs() < 1e-5, "expected ~0, got {t}");
    }

    #[test]
    fn tick_sword_boss_before_started_no_level_load() {
        let (mut pool, pools, mut sb) = pool_with_sword(false);
        let mut rng = Pico8Rng::new();
        let ev = tick_sword_boss(&mut pool, &pools, &mut sb, (64.0, 64.0), &mut rng, 0);
        assert!(!ev.load_next_level);
    }
}
