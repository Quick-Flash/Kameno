/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Boss shared helpers — port of `bosses.lua`'s non-boss-specific first
//! section (everything before `ape_boss`). Per-boss attack choreography
//! (`ape_boss`/`wizard_boss`/`sword_boss`) lands in `ape.rs`/`wizard.rs`/
//! `sword.rs` (Phases 7-9), built on top of what's here.
//!
//! **Pool sizing**: the source's `create_enemy_attack_pools()` (called
//! both at cart boot and every `reset()`/room load) pre-spawns 20
//! explosions + 20 warnings + 30 projectiles + 10 swords + 10 arena
//! lasers (each with 8 hitbox sub-entities = 90) = 160 entities, on top
//! of everything else a room needs. Unlike `world.rs`'s `is_top_layer`
//! bug (hundreds of *extra*, never-intended entities every room, no way
//! to avoid short of not reproducing the bug), these pool sizes are the
//! source's genuine, intentional design — so `entity::MAX_ENTITIES` was
//! raised (not these pools shrunk) to fit them faithfully; see its own
//! doc comment for the byte-budget math.
//!
//! **`state_selector`/`go`/`stop_all_states`** (the attack-cycling
//! machinery) are represented here only as the generic
//! [`BossData::tick_go_timer`] and [`advance_boss_state`] — actually
//! *starting* a specific attack's own step machine is boss-specific
//! (Phase 7-9's own `match` on `state`).
//!
//! **`warn_and_explode_circle`** is itself a `start_coroutine` in the
//! source — critically, a *fire-and-forget, independently-running* one
//! (the source increments a unique `exp_circle_id` per call specifically
//! because several can be in flight concurrently: e.g. `directed_slam`'s
//! inner loop spawns a new warning every 2-3 frames while each previous
//! one's own ~15-35 frame warn-then-explode timer is still counting
//! down). This is *not* the same shape as the player's death sequence or
//! a boss's own attack-cycling — those are one sequential timeline each;
//! this needs multiple independent timers ticking at once, unrelated to
//! whatever attack step machine triggered them. So unlike this crate's
//! usual "fold it into the caller's own step/wait fields" rule, this one
//! gets its own tiny bounded concurrent-timer pool: [`PendingExplosions`]
//! together with [`warn_and_explode_circle`] (spawns the warning
//! immediately via [`activate_circle_warning`] and registers a pending
//! timer) and [`tick_pending_explosions`] (called once per frame
//! regardless of any specific attack, fires [`activate_explosion`] when
//! each timer expires). [`activate_circle_warning`]/[`activate_explosion`]
//! stay exposed too, for the rare case a boss attack needs the two
//! halves on its own explicit timeline instead (none currently do).

pub mod ape;
pub mod sword;
pub mod wizard;

#[derive(Clone, Copy, Debug)]
pub struct ParticleBurstSpec {
    pub x: f32,
    pub y: f32,
    pub num: u8,
    pub min_speed: f32,
    pub max_speed: f32,
    pub drag: f32,
    pub radius: f32,
    pub radius_fade: f32,
    pub color: u8,
    pub lifetime: i32,
}

use super::Difficulty;
use super::entity::{
    Collider, DrawMode, Entity, EntityIdx, EntityKind, EntityPool, clamp_vec_to_length, layer,
};
use super::save::FissureBladeSaveData;
use crate::pico8::math::{p8_cos, p8_sin};
use supren_no_panic::no_panic;

// ── Boss ─────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug)]
pub struct BossData {
    pub phase2: bool,
    pub max_hp: f32,
    pub current_hp: f32,
    pub body_block: EntityIdx,
    pub dying: bool,
    /// `state_selector`'s `boss.state` — 1-indexed, matching the source.
    pub state: u8,
    /// `go(boss)`'s one-shot startup delay. `-1` once it has fired.
    go_wait: i32,
    /// `name` argument to `create_boss` — shown in the boss healthbar.
    pub name: &'static str,
}

impl BossData {
    /// `go(boss)`: `yield(60)` then `state_selector(boss)`. Returns
    /// `true` exactly once, the frame the delay expires — the caller
    /// should then call [`advance_boss_state`] and start that attack.
    #[no_panic]
    pub fn tick_go_timer(&mut self) -> bool {
        if self.go_wait < 0 {
            return false;
        }
        if self.go_wait == 0 {
            self.go_wait = -1;
            return true;
        }
        self.go_wait -= 1;
        false
    }
}

/// `state_selector(boss)`'s advance-and-wrap half.
#[no_panic]
pub fn advance_boss_state(state: &mut u8, num_states: u8) {
    *state += 1;
    if *state > num_states {
        *state = 1;
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BossSpawnEvents {
    pub play_track: Option<i32>,
    pub camera_flash: Option<(u8, i32)>,
    pub sfx: Option<u8>,
}

/// `create_boss(x, y, spr, big, hp, name, bodyblock_size, collider_size)`.
/// `big` (`nil`/`1`/`2` in the source, selecting `new_gameobject`'s
/// draw-size branch) is taken here as the already-resolved [`DrawMode`] —
/// `ape_boss`/`wizard_boss` both pass `2` (`DrawMode::Big8Scaled2x`), the
/// finale boss passes `nil` (`DrawMode::Normal`). `name` (the healthbar
/// label) isn't modeled yet — healthbar rendering is deferred along with
/// the rest of `game_utils.lua`'s UI helpers. Sets `save.can_leave_room =
/// false` directly (matching `checkpoint_touched`'s own precedent of
/// mutating save state directly rather than through an event). Setting
/// the source's global `current_boss` (used by the player's charged-shot
/// auto-aim) is the caller's job — this port threads that through as an
/// explicit parameter to `update_player`, not a global.
// Shared by all four create_<boss>_boss constructors; without a real call
// boundary it inlines separately into each of them. See docs/stack-budget.md.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
#[no_panic]
pub fn create_boss(
    pool: &mut EntityPool,
    save: &mut FissureBladeSaveData,
    x: f32,
    y: f32,
    spr: i32,
    draw_mode: DrawMode,
    hp: f32,
    bodyblock_size: f32,
    collider_size: f32,
    name: &'static str,
) -> Option<(EntityIdx, BossSpawnEvents)> {
    save.can_leave_room = false;
    let mut e = Entity::new(x, y, spr).with_draw_mode(draw_mode);
    e.collider = Some(Collider::new(collider_size, layer::BOSS).colliding_with(&[layer::SLASH]));
    e.kind = EntityKind::Boss(BossData {
        phase2: false,
        max_hp: hp,
        current_hp: hp,
        body_block: 0,
        dying: false,
        state: 0,
        go_wait: 60,
        name,
    });
    let boss_idx = pool.spawn(e)?;
    let body_block = super::entity::create_enemy_bodyblock(pool, boss_idx, bodyblock_size, 4.0)?;
    if let Some(EntityKind::Boss(bd)) = pool.get_mut(boss_idx).map(|e| &mut e.kind) {
        bd.body_block = body_block;
    }
    Some((
        boss_idx,
        BossSpawnEvents {
            play_track: Some(0),
            camera_flash: Some((7, 5)),
            sfx: Some(49),
        },
    ))
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BossHitEvents {
    pub particle_burst: Option<(f32, f32, u8)>,
    pub sfx: Option<u8>,
    pub camera_shake: Option<(f32, bool)>,
    pub freeze_time: Option<i32>,
    pub play_track: Option<i32>,
    /// A second, smaller/shorter `boss_finish_obj` flash on the
    /// phase-2 transition: `(x, y, lifetime)`.
    pub phase2_finish_flash: Option<(f32, f32, i32)>,
    /// The boss just reached 0 HP for the first time — caller should
    /// call that specific boss's own `:die()` (sets its own
    /// `beat_bossN` flag) and then [`boss_death`].
    pub died: bool,
}

/// `boss_collision(obj, other)`. `other` is the `SlashObj` or
/// `Projectile` that touched the boss — `other.parent` in the source
/// (truthy only for the melee slash hitbox) becomes `matches!(other.kind,
/// EntityKind::SlashObj(_))` here. Deactivates `other` directly for a
/// projectile hit (`other.active = false`), matching the source.
#[no_panic]
pub fn boss_collision(
    boss_entity: &mut Entity,
    other: &mut Entity,
    difficulty: Difficulty,
    save: &mut FissureBladeSaveData,
) -> BossHitEvents {
    let is_melee = matches!(other.kind, EntityKind::SlashObj(_));
    let mut ev = BossHitEvents::default();

    let EntityKind::Boss(boss) = &mut boss_entity.kind else {
        return ev;
    };

    let base_dmg = if difficulty == Difficulty::Normal {
        10.0
    } else {
        15.0
    };
    boss.current_hp -= base_dmg * if is_melee { 1.0 } else { 0.5 };
    ev.particle_burst = Some((
        (other.x + boss_entity.x) / 2.0,
        (other.y + boss_entity.y) / 2.0,
        11,
    ));
    ev.sfx = Some(47);

    if is_melee {
        save.ammo = (save.ammo + 1).min(4);
    } else {
        other.active = false;
    }

    if !boss.phase2 && boss.current_hp < boss.max_hp / 2.0 {
        ev.play_track = Some(12);
        ev.camera_shake = Some((0.25, false));
        boss.phase2 = true;
        ev.freeze_time = Some(30);
        ev.phase2_finish_flash = Some((boss_entity.x, boss_entity.y, 2));
    } else {
        ev.camera_shake = Some((0.07, false));
        ev.freeze_time = Some(if is_melee { 3 } else { 1 });
    }

    if boss.current_hp <= 0.0 && !boss.dying {
        boss.dying = true;
        ev.died = true;
    }
    ev
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BossDeathEvents {
    pub freeze_time: Option<i32>,
    pub bg_color: Option<i32>,
    /// `boss_finish_obj(boss.x, boss.y)`'s position, default 10-frame lifetime.
    pub finish_obj_at: Option<(f32, f32)>,
}

/// `boss_death(boss)`. Stopping the boss's own attack-state coroutines
/// (`stop_all_states`) is implicit in this port: a dying boss's own
/// Phase 7-9 update function simply stops advancing its attack step
/// machine once `dying` is set, rather than needing an explicit
/// "coroutine table" cleanup.
#[no_panic]
pub fn boss_death(save: &mut FissureBladeSaveData, boss_x: f32, boss_y: f32) -> BossDeathEvents {
    save.can_leave_room = true;
    BossDeathEvents {
        freeze_time: Some(60),
        bg_color: Some(0),
        finish_obj_at: Some((boss_x, boss_y)),
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BossFinishEvents {
    pub camera_flash: Option<(u8, i32)>,
    pub camera_shake: Option<f32>,
    pub stop_music: bool,
    pub bg_color: Option<i32>,
}

/// `show_boss_finish_on_death(boss)` — called every frame for a dying
/// boss; fires once, when `freeze_time` (tracked by the caller) has run
/// out. `body_block_idx` gets deactivated directly (matches
/// `boss.body_block.active = false`); `player_iframes` should be set to
/// `120` by the caller (this game state lives in `PlayerData`, not here).
#[no_panic]
pub fn show_boss_finish_on_death(
    pool: &mut EntityPool,
    boss_idx: EntityIdx,
    freeze_time: i32,
) -> Option<BossFinishEvents> {
    let boss = pool.get(boss_idx)?;
    if !boss.active {
        return None;
    }
    let EntityKind::Boss(bd) = boss.kind else {
        return None;
    };
    if !bd.dying || freeze_time > 0 {
        return None;
    }
    if let Some(b) = pool.get_mut(boss_idx) {
        b.active = false;
    }
    if let Some(block) = pool.get_mut(bd.body_block) {
        block.active = false;
    }
    Some(BossFinishEvents {
        camera_flash: Some((7, 5)),
        camera_shake: Some(0.4),
        stop_music: true,
        bg_color: Some(-1),
    })
}

/// `boss_finish_obj(x, y, lt)` — a fading double-line X telegraph.
/// `lt` defaults to `10` (the source's `lt or 10`).
#[no_panic]
pub fn spawn_boss_finish_obj(pool: &mut EntityPool, x: f32, y: f32, lt: i32) -> Option<EntityIdx> {
    let mut e = Entity::new(x, y, -1).with_lt(lt);
    e.kind = EntityKind::BossFinishLine;
    pool.spawn(e)
}

// ── Pools ────────────────────────────────────────────────────────────

pub const EXPLOSION_POOL_SIZE: u16 = 20;
pub const WARNING_POOL_SIZE: u16 = 20;
pub const PROJECTILE_POOL_SIZE: u16 = 30;
pub const SWORD_POOL_SIZE: u16 = 10;
pub const ARENA_LASER_POOL_SIZE: u16 = 10;

/// A contiguous run of pre-spawned pool entities — `get_from_pool`'s
/// "first inactive slot, else fall back to the last slot scanned"
/// behavior (the source's `create_pool`/`get_from_pool` never returns
/// nil, even when every slot is active: it just silently reuses the
/// last one, cutting short whatever was using it).
#[derive(Clone, Copy, Debug)]
pub struct PoolRange {
    pub start: EntityIdx,
    pub len: u16,
}

impl PoolRange {
    #[no_panic]
    pub fn get_from_pool(&self, pool: &EntityPool) -> EntityIdx {
        let mut last = self.start;
        for i in 0..self.len {
            let idx = self.start + i;
            last = idx;
            if let Some(e) = pool.get(idx)
                && !e.active
            {
                return idx;
            }
        }
        last
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AttackPools {
    pub explosions: PoolRange,
    pub warnings: PoolRange,
    pub projectiles: PoolRange,
    pub swords: PoolRange,
    pub arena_lasers: PoolRange,
}

#[no_panic]
fn spawn_inactive(
    pool: &mut EntityPool,
    kind: EntityKind,
    collider: Option<Collider>,
) -> Option<EntityIdx> {
    let mut e = Entity::new(0.0, 0.0, -1);
    e.active = false;
    e.collider = collider;
    e.kind = kind;
    pool.spawn(e)
}

/// `create_enemy_attack_pools()` — called both at cart boot and on
/// every `reset()`/room load in the source; call this once per
/// `World::load_room` the same way.
#[no_panic]
pub fn populate_attack_pools(pool: &mut EntityPool) -> Option<AttackPools> {
    let explosions_start = pool.next_index();
    for _ in 0..EXPLOSION_POOL_SIZE {
        // `add_circle_collider(explosion, 1, 4, {})` — radius overwritten
        // to `r_max` on activation (`activate_explosion`).
        spawn_inactive(
            pool,
            EntityKind::Explosion,
            Some(Collider::new(1.0, layer::ENEMY_ATTACK)),
        )?;
    }
    let warnings_start = pool.next_index();
    for _ in 0..WARNING_POOL_SIZE {
        spawn_inactive(
            pool,
            EntityKind::CircleWarning {
                r: 0.0,
                r_max: 0.0,
                rate: 5.0,
            },
            None,
        )?;
    }
    let projectiles_start = pool.next_index();
    for _ in 0..PROJECTILE_POOL_SIZE {
        spawn_inactive(
            pool,
            EntityKind::Projectile(ProjectileData {
                is_player_owned: false,
                radial: None,
            }),
            Some(Collider::new(1.0, layer::ENEMY_ATTACK)),
        )?;
    }
    let swords_start = pool.next_index();
    for _ in 0..SWORD_POOL_SIZE {
        spawn_inactive(
            pool,
            EntityKind::Sword(SwordData {
                cx: 0.0,
                cy: 0.0,
                time: 0.0,
                spin_speed: 0.0,
                swinging: false,
            }),
            Some(Collider::new(9.0, layer::ENEMY_ATTACK)),
        )?;
    }
    // The 10 *main* laser entities are spawned first, contiguously, so
    // `PoolRange` (which assumes one pool "slot" is one consecutive
    // entity) can scan them directly -- their 8 hitboxes each go
    // afterward and are never independently pool-scanned, only ever
    // reached via the owning main entity's own `hitboxes` indices, so
    // they don't need to be contiguous with anything.
    let arena_lasers_start = pool.next_index();
    for _ in 0..ARENA_LASER_POOL_SIZE {
        spawn_inactive(
            pool,
            EntityKind::ArenaLaser(ArenaLaserData {
                hitboxes: [0; 8],
                axis: Axis::X,
            }),
            None,
        )?;
    }
    for i in 0..ARENA_LASER_POOL_SIZE {
        let main_idx = arena_lasers_start + i;
        let mut hitboxes = [0 as EntityIdx; 8];
        for hb in hitboxes.iter_mut() {
            *hb = spawn_inactive(
                pool,
                EntityKind::Deco,
                Some(Collider::new(8.0, layer::ENEMY_ATTACK)),
            )?;
        }
        if let Some(EntityKind::ArenaLaser(ld)) = pool.get_mut(main_idx).map(|e| &mut e.kind) {
            ld.hitboxes = hitboxes;
        }
    }
    Some(AttackPools {
        explosions: PoolRange {
            start: explosions_start,
            len: EXPLOSION_POOL_SIZE,
        },
        warnings: PoolRange {
            start: warnings_start,
            len: WARNING_POOL_SIZE,
        },
        projectiles: PoolRange {
            start: projectiles_start,
            len: PROJECTILE_POOL_SIZE,
        },
        swords: PoolRange {
            start: swords_start,
            len: SWORD_POOL_SIZE,
        },
        arena_lasers: PoolRange {
            start: arena_lasers_start,
            len: ARENA_LASER_POOL_SIZE,
        },
    })
}

// ── Circle warning / explosion ──────────────────────────────────────

/// The warning half of `warn_and_explode_circle` —
/// `deal(circle_warning_pool:get_from_pool(), "x,y,r_max,rate,lt,r,active", {x,y,r_max,5,warn_time,0,true})`.
/// `rate` is always `5` at this, the only real call site.
#[no_panic]
pub fn activate_circle_warning(
    pool: &mut EntityPool,
    pools: &AttackPools,
    x: f32,
    y: f32,
    r_max: f32,
    warn_time: i32,
) -> EntityIdx {
    let idx = pools.warnings.get_from_pool(pool);
    if let Some(e) = pool.get_mut(idx) {
        e.x = x;
        e.y = y;
        e.lt = Some(warn_time);
        e.active = true;
        e.kind = EntityKind::CircleWarning {
            r: 0.0,
            r_max,
            rate: 5.0,
        };
    }
    idx
}

/// The explosion half of `warn_and_explode_circle` —
/// `deal(explosion, "x,y,r,lt,active,col_radius", {x,y,r_max,5,true,r_max})`.
/// Returns the events the source's own two remaining lines
/// (`particle_burst`, `shake_camera`, `sfx"52"`) would have triggered.
#[no_panic]
pub fn activate_explosion(
    pool: &mut EntityPool,
    pools: &AttackPools,
    x: f32,
    y: f32,
    r_max: f32,
    shake: f32,
) -> (EntityIdx, ExplosionEvents) {
    let idx = pools.explosions.get_from_pool(pool);
    if let Some(e) = pool.get_mut(idx) {
        e.x = x;
        e.y = y;
        e.lt = Some(5);
        e.active = true;
        if let Some(c) = e.collider.as_mut() {
            c.radius = r_max;
        }
    }
    (
        idx,
        ExplosionEvents {
            particle_burst: (x, y, 8),
            camera_shake: shake,
            sfx: 52,
        },
    )
}

#[derive(Clone, Copy, Debug)]
pub struct ExplosionEvents {
    pub particle_burst: (f32, f32, u8),
    pub camera_shake: f32,
    pub sfx: u8,
}

/// How many `warn_and_explode_circle` calls can have their explosion
/// still pending at once — a generous bound on real concurrent usage
/// (the busiest real call site, `directed_slam`'s inner loop, spawns at
/// most 6 warnings roughly 2-3 frames apart with a ~15-35 frame fuse
/// each, so at most a handful are ever in flight together), not a
/// literal translation of anything in the source (Lua's `coroutines`
/// table has no such cap).
pub const MAX_PENDING_EXPLOSIONS: usize = 8;

#[derive(Clone, Copy, Debug, Default)]
struct PendingExplosion {
    x: f32,
    y: f32,
    r_max: f32,
    shake: f32,
    wait: i32,
    active: bool,
}

/// Tracks `warn_and_explode_circle` calls whose explosion hasn't fired
/// yet — see this module's own doc comment for why this needs to be a
/// small concurrent-timer pool rather than folded into any one attack's
/// step machine.
#[derive(Default)]
pub struct PendingExplosions {
    slots: [PendingExplosion; MAX_PENDING_EXPLOSIONS],
}

impl PendingExplosions {
    #[no_panic]
    pub const fn new() -> Self {
        Self {
            slots: [PendingExplosion {
                x: 0.0,
                y: 0.0,
                r_max: 0.0,
                shake: 0.0,
                wait: 0,
                active: false,
            }; MAX_PENDING_EXPLOSIONS],
        }
    }
}

/// `warn_and_explode_circle(x, y, r_max, warn_time, shake)`. `shake`
/// defaults to `0.25` when omitted (every real call site passes one
/// explicitly, so this takes it as a required argument).
#[allow(clippy::too_many_arguments)]
#[no_panic]
pub fn warn_and_explode_circle(
    pool: &mut EntityPool,
    pools: &AttackPools,
    pending: &mut PendingExplosions,
    x: f32,
    y: f32,
    r_max: f32,
    warn_time: i32,
    shake: f32,
) {
    activate_circle_warning(pool, pools, x, y, r_max, warn_time);
    // Reuse the first inactive slot, or (if all `MAX_PENDING_EXPLOSIONS`
    // are somehow busy at once) silently drop this one -- matching this
    // port's general "gracefully degrade rather than panic" rule for
    // every other fixed-capacity pool in this game.
    if let Some(slot) = pending.slots.iter_mut().find(|s| !s.active) {
        *slot = PendingExplosion {
            x,
            y,
            r_max,
            shake,
            wait: warn_time,
            active: true,
        };
    }
}

/// Advances every pending explosion timer one frame; fires
/// [`activate_explosion`] (returning its events) for each one that just
/// expired. Call once per frame, unconditionally (not tied to any one
/// boss or attack).
// Shared by all three bosses' tick_<boss>_boss entry points; without a
// real call boundary it inlines separately into each of them. See
// docs/stack-budget.md.
#[inline(never)]
#[no_panic]
pub fn tick_pending_explosions(
    pool: &mut EntityPool,
    pools: &AttackPools,
    pending: &mut PendingExplosions,
) -> heapless::Vec<ExplosionEvents, MAX_PENDING_EXPLOSIONS> {
    let mut fired = heapless::Vec::new();
    for slot in pending.slots.iter_mut() {
        if !slot.active {
            continue;
        }
        if slot.wait > 0 {
            slot.wait -= 1;
            continue;
        }
        slot.active = false;
        let (_, ev) = activate_explosion(pool, pools, slot.x, slot.y, slot.r_max, slot.shake);
        let _ = fired.push(ev);
    }
    fired
}

/// `warning:update()` — grows `r` toward `r_max` at `rate`/frame. Call
/// once per frame for every active `CircleWarning` entity.
#[no_panic]
pub fn tick_circle_warning(pool: &mut EntityPool, idx: EntityIdx) {
    let Some(e) = pool.get_mut(idx) else { return };
    if !e.active {
        return;
    }
    let EntityKind::CircleWarning { mut r, r_max, rate } = e.kind else {
        return;
    };
    r = if r < r_max { r + rate } else { r_max };
    e.kind = EntityKind::CircleWarning { r, r_max, rate };
}

// ── Projectiles ──────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug)]
pub struct RadialMotion {
    pub radial_dist: f32,
    pub d_rad: f32,
    pub cx: f32,
    pub cy: f32,
    pub radial_offset: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct ProjectileData {
    /// `plr` — whether this projectile was fired by the player (charged
    /// shot) rather than a boss. Governs both its collision layer
    /// (`col_layer = plr and 2 or 4`) and draw color (11 vs 8).
    pub is_player_owned: bool,
    /// `None` unless a boss's radial-projectile attack (`wizard_boss`'s
    /// `radial_projectiles`, Phase 8) put this instance into orbiting
    /// motion — absent for an ordinary `shoot_projectile` shot (the
    /// source's own `deal()` call there has one fewer value than prop
    /// name, explicitly nil-ing `radial_dist` in case this pooled
    /// instance was previously used in radial mode).
    pub radial: Option<RadialMotion>,
}

/// `shoot_projectile(x, y, tx, ty, speed, r, plr)`. `plr` defaults to
/// `false` when omitted (every boss call site omits it; only the
/// player's own charged shot passes `true`).
#[allow(clippy::too_many_arguments)]
#[no_panic]
pub fn shoot_projectile(
    pool: &mut EntityPool,
    pools: &AttackPools,
    x: f32,
    y: f32,
    tx: f32,
    ty: f32,
    speed: f32,
    r: f32,
    plr: bool,
) -> EntityIdx {
    let idx = pools.projectiles.get_from_pool(pool);
    let (vx, vy) = clamp_vec_to_length(tx - x, ty - y, speed);
    if let Some(e) = pool.get_mut(idx) {
        e.x = x;
        e.y = y;
        e.active = true;
        e.vx = vx;
        e.vy = vy;
        if let Some(c) = e.collider.as_mut() {
            c.radius = r;
            c.layer = if plr {
                layer::SLASH
            } else {
                layer::ENEMY_ATTACK
            };
        }
        e.kind = EntityKind::Projectile(ProjectileData {
            is_player_owned: plr,
            radial: None,
        });
    }
    idx
}

/// `projectile:update()`. Radial motion uses PICO-8 turns (`cos`/`sin`
/// take `game_time/70 + radial_offset`, a fraction of a full turn, not
/// radians). Deactivates (matching `die_on_exit`) once it drifts off
/// the 0..128 screen — no particle-burst event on this path, matching
/// the source's own `die_on_exit` calling `:die()` only for the
/// *non-radial* exit case in practice (radial projectiles orbit inside
/// bounds and only ever deactivate via the `radial_dist < 1` return-trip
/// case below, never by exiting the screen).
#[no_panic]
pub fn tick_projectile(
    pool: &mut EntityPool,
    idx: EntityIdx,
    game_time: f32,
) -> Option<(f32, f32)> {
    let e = pool.get_mut(idx)?;
    if !e.active {
        return None;
    }
    let EntityKind::Projectile(mut pd) = e.kind else {
        return None;
    };
    let mut died_at = None;
    if let Some(mut r) = pd.radial {
        let angle = game_time / 70.0 + r.radial_offset;
        e.x = r.cx + p8_cos(angle) * r.radial_dist;
        e.y = r.cy + p8_sin(angle) * r.radial_dist;
        r.radial_dist += r.d_rad;
        if r.radial_dist > 56.0 && r.d_rad > 0.0 {
            r.d_rad = -0.5;
        }
        if r.radial_dist < 1.0 && r.d_rad < 0.0 {
            r.d_rad = 0.5;
            e.active = false;
        }
        pd.radial = Some(r);
        e.kind = EntityKind::Projectile(pd);
    } else if e.x < 0.0 || e.x > 128.0 || e.y < 0.0 || e.y > 128.0 {
        e.active = false;
        died_at = Some((e.x, e.y));
    }
    died_at
}

// ── Sword ────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug)]
pub struct SwordData {
    pub cx: f32,
    pub cy: f32,
    /// Current angle, in PICO-8 turns (0..1 = full circle).
    pub time: f32,
    pub spin_speed: f32,
    pub swinging: bool,
}

impl SwordData {
    /// `sword.compute_pos(radius)` — `radius` defaults to `20` when
    /// omitted (the source's `radius = radius or 20`), though every
    /// real call site passes one explicitly.
    #[no_panic]
    pub fn compute_pos(&self, radius: f32) -> (f32, f32) {
        (
            self.cx + p8_cos(self.time) * radius,
            self.cy + p8_sin(self.time) * radius,
        )
    }
}

/// `create_sword()`'s activation (the source constructs swords
/// pre-populated into `sword_pool`; `sword_boss`'s own `sword_slash`
/// attack, Phase 9, is what actually configures `cx, cy, time` on a
/// pool slot via `sword_pool:get_from_pool()`).
#[no_panic]
pub fn get_sword_from_pool(pools: &AttackPools, pool: &EntityPool) -> EntityIdx {
    pools.swords.get_from_pool(pool)
}

/// `sword:update()`'s position half (`sword.x, y = compute_pos(18)`,
/// `if swinging then time += spin_speed end`) — the 6-point particle
/// trail is deferred (no particle system yet); returns the 6 trail
/// point positions for whichever future phase wires that up.
#[no_panic]
pub fn tick_sword(pool: &mut EntityPool, idx: EntityIdx) -> Option<[(f32, f32); 6]> {
    let e = pool.get_mut(idx)?;
    if !e.active {
        return None;
    }
    let EntityKind::Sword(mut sd) = e.kind else {
        return None;
    };
    (e.x, e.y) = sd.compute_pos(18.0);
    let mut trail = [(0.0, 0.0); 6];
    for (k, slot) in trail.iter_mut().enumerate() {
        let k = k as f32 + 1.0;
        *slot = sd.compute_pos(20.0 - (k - 3.0) * 5.0);
    }
    if sd.swinging {
        sd.time += sd.spin_speed;
    }
    e.kind = EntityKind::Sword(sd);
    Some(trail)
}

// ── Arena laser ──────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
}

#[derive(Clone, Copy, Debug)]
pub struct ArenaLaserData {
    pub hitboxes: [EntityIdx; 8],
    /// `dir_str` — the axis the whole beam travels *along* (the source's
    /// `shoot_arena_laser(dir, speed)`'s own `dir` parameter; the 8
    /// hitboxes are spread across the *other* axis).
    pub axis: Axis,
}

/// `shoot_arena_laser(dir, speed)` + `create_arena_laser`'s `gm:shoot`.
#[no_panic]
pub fn shoot_arena_laser(
    pool: &mut EntityPool,
    pools: &AttackPools,
    dir: Axis,
    speed: f32,
) -> EntityIdx {
    let idx = pools.arena_lasers.get_from_pool(pool);
    let Some(EntityKind::ArenaLaser(mut ld)) = pool.get(idx).map(|e| e.kind) else {
        return idx;
    };
    ld.axis = dir;
    let hitboxes = ld.hitboxes;
    for (k, &hb) in hitboxes.iter().enumerate() {
        let along = (k as f32 + 0.5) * 16.0;
        if let Some(h) = pool.get_mut(hb) {
            match dir {
                Axis::X => {
                    h.x = if speed > 0.0 { 0.0 } else { 128.0 };
                    h.y = along;
                    h.vx = speed;
                    h.vy = 0.0;
                }
                Axis::Y => {
                    h.y = if speed > 0.0 { 0.0 } else { 128.0 };
                    h.x = along;
                    h.vy = speed;
                    h.vx = 0.0;
                }
            }
            h.active = true;
        }
    }
    if let Some(gm) = pool.get_mut(idx) {
        match dir {
            Axis::X => {
                gm.x = if speed > 0.0 { 0.0 } else { 128.0 };
                gm.y = 64.0;
                gm.vx = speed;
                gm.vy = 0.0;
            }
            Axis::Y => {
                gm.y = if speed > 0.0 { 0.0 } else { 128.0 };
                gm.x = 64.0;
                gm.vy = speed;
                gm.vx = 0.0;
            }
        }
        gm.active = true;
        gm.kind = EntityKind::ArenaLaser(ld);
    }
    idx
}

/// `gm:update()`/hitbox `:update()` — both just `die_on_exit`. Deactivates
/// the whole laser (main beam + all 8 hitboxes) once the main beam
/// exits the screen, matching the source's `gm:die()`.
#[no_panic]
pub fn tick_arena_laser(pool: &mut EntityPool, idx: EntityIdx) {
    let Some(gm) = pool.get(idx) else { return };
    if !gm.active {
        return;
    }
    let EntityKind::ArenaLaser(ld) = gm.kind else {
        return;
    };
    let out_of_bounds = gm.x < 0.0 || gm.x > 128.0 || gm.y < 0.0 || gm.y > 128.0;
    if out_of_bounds {
        if let Some(gm) = pool.get_mut(idx) {
            gm.active = false;
        }
        for hb in ld.hitboxes {
            if let Some(h) = pool.get_mut(hb) {
                h.active = false;
            }
        }
    }
}

// ── Ending montage stand-in ──────────────────────────────────────────

/// `create_fake_boss(x, y, noflash)`.
// See ape.rs's `create_ape_boss` doc comment.
#[inline(never)]
#[no_panic]
pub fn create_fake_boss(
    pool: &mut EntityPool,
    x: f32,
    y: f32,
    noflash: bool,
) -> (Option<EntityIdx>, bool) {
    let mut e = Entity::new(x, y, 60);
    e.flip = true;
    e.kind = EntityKind::FakeBoss { frame: 0, tic: 0 };
    let idx = pool.spawn(e);
    (idx, !noflash)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fissure_blade::{data, entity};

    fn pool_with_attacks() -> (EntityPool, AttackPools) {
        let mut pool = EntityPool::new();
        let pools = populate_attack_pools(&mut pool).unwrap();
        (pool, pools)
    }

    #[test]
    fn pools_populate_expected_counts() {
        let (pool, pools) = pool_with_attacks();
        assert_eq!(pools.explosions.len, EXPLOSION_POOL_SIZE);
        assert_eq!(pools.warnings.len, WARNING_POOL_SIZE);
        assert_eq!(pools.projectiles.len, PROJECTILE_POOL_SIZE);
        assert_eq!(pools.swords.len, SWORD_POOL_SIZE);
        assert_eq!(pools.arena_lasers.len, ARENA_LASER_POOL_SIZE);
        let expected_total = EXPLOSION_POOL_SIZE
            + WARNING_POOL_SIZE
            + PROJECTILE_POOL_SIZE
            + SWORD_POOL_SIZE
            + ARENA_LASER_POOL_SIZE * 9; // main + 8 hitboxes each
        // Every pool entity starts *inactive* (matches the source: pools
        // are pre-spawned but idle until `get_from_pool`'d) -- so count
        // total spawned, not active.
        assert_eq!(pool.next_index(), expected_total);
    }

    #[test]
    fn get_from_pool_prefers_inactive_slot() {
        let (mut pool, pools) = pool_with_attacks();
        // Activate the first explosion; the next get_from_pool call must
        // skip it and return the second (still-inactive) one.
        let first = pools.explosions.get_from_pool(&pool);
        pool.get_mut(first).unwrap().active = true;
        let second = pools.explosions.get_from_pool(&pool);
        assert_ne!(first, second);
    }

    #[test]
    fn get_from_pool_falls_back_to_last_slot_when_all_active() {
        let (mut pool, pools) = pool_with_attacks();
        for i in 0..pools.warnings.len {
            pool.get_mut(pools.warnings.start + i).unwrap().active = true;
        }
        let idx = pools.warnings.get_from_pool(&pool);
        assert_eq!(idx, pools.warnings.start + pools.warnings.len - 1);
    }

    #[test]
    fn create_boss_locks_room_and_wires_body_block() {
        let mut pool = EntityPool::new();
        let mut save = FissureBladeSaveData::new_game();
        let (boss_idx, ev) = create_boss(
            &mut pool,
            &mut save,
            64.0,
            64.0,
            60,
            DrawMode::Normal,
            600.0,
            8.0,
            9.0,
            "",
        )
        .unwrap();
        assert!(!save.can_leave_room);
        assert_eq!(ev.play_track, Some(0));
        let EntityKind::Boss(bd) = pool.get(boss_idx).unwrap().kind else {
            panic!()
        };
        let block = pool.get(bd.body_block).unwrap();
        assert!(matches!(block.kind, EntityKind::BodyBlock { .. }));
    }

    #[test]
    fn boss_collision_melee_deals_full_damage_and_refills_ammo() {
        let mut pool = EntityPool::new();
        let mut save = FissureBladeSaveData::new_game();
        save.ammo = 2;
        let (boss_idx, _) = create_boss(
            &mut pool,
            &mut save,
            64.0,
            64.0,
            60,
            DrawMode::Normal,
            600.0,
            8.0,
            9.0,
            "",
        )
        .unwrap();
        let mut slash = Entity::new(64.0, 64.0, 104);
        slash.kind = EntityKind::SlashObj(Default::default());
        let mut boss_entity = *pool.get(boss_idx).unwrap();
        let ev = boss_collision(&mut boss_entity, &mut slash, Difficulty::Normal, &mut save);
        let EntityKind::Boss(bd) = boss_entity.kind else {
            panic!()
        };
        assert_eq!(bd.current_hp, 590.0);
        assert_eq!(save.ammo, 3);
        assert_eq!(ev.sfx, Some(47));
        assert!(slash.active, "melee hitbox itself isn't deactivated");
    }

    #[test]
    fn boss_collision_projectile_deals_half_damage_and_deactivates_it() {
        let mut pool = EntityPool::new();
        let mut save = FissureBladeSaveData::new_game();
        let (boss_idx, _) = create_boss(
            &mut pool,
            &mut save,
            64.0,
            64.0,
            60,
            DrawMode::Normal,
            600.0,
            8.0,
            9.0,
            "",
        )
        .unwrap();
        let mut proj = Entity::new(64.0, 64.0, 0);
        proj.kind = EntityKind::Projectile(ProjectileData {
            is_player_owned: true,
            radial: None,
        });
        proj.active = true;
        let mut boss_entity = *pool.get(boss_idx).unwrap();
        boss_collision(&mut boss_entity, &mut proj, Difficulty::Normal, &mut save);
        let EntityKind::Boss(bd) = boss_entity.kind else {
            panic!()
        };
        assert_eq!(bd.current_hp, 595.0);
        assert!(!proj.active, "projectile is consumed on impact");
        assert_eq!(save.ammo, 4, "projectile hits never refill ammo");
    }

    #[test]
    fn boss_collision_crossing_half_hp_triggers_phase2_once() {
        let mut pool = EntityPool::new();
        let mut save = FissureBladeSaveData::new_game();
        // hp=15, melee dmg=10 -> 5, which is < 7.5 (strictly less than
        // half; the source's own check is `<`, not `<=`).
        let (boss_idx, _) = create_boss(
            &mut pool,
            &mut save,
            64.0,
            64.0,
            60,
            DrawMode::Normal,
            15.0,
            8.0,
            9.0,
            "",
        )
        .unwrap();
        let mut slash = Entity::new(64.0, 64.0, 104);
        slash.kind = EntityKind::SlashObj(Default::default());
        let mut boss_entity = *pool.get(boss_idx).unwrap();
        let ev = boss_collision(&mut boss_entity, &mut slash, Difficulty::Normal, &mut save);
        assert_eq!(ev.play_track, Some(12));
        assert!(ev.phase2_finish_flash.is_some());
        let EntityKind::Boss(bd) = boss_entity.kind else {
            panic!()
        };
        assert!(bd.phase2);

        // A second hit while already in phase2 must not re-trigger it.
        let ev2 = boss_collision(&mut boss_entity, &mut slash, Difficulty::Normal, &mut save);
        assert_eq!(ev2.play_track, None);
        assert!(ev2.phase2_finish_flash.is_none());
    }

    #[test]
    fn boss_collision_lethal_hit_marks_dying_once() {
        let mut pool = EntityPool::new();
        let mut save = FissureBladeSaveData::new_game();
        let (boss_idx, _) = create_boss(
            &mut pool,
            &mut save,
            64.0,
            64.0,
            60,
            DrawMode::Normal,
            5.0,
            8.0,
            9.0,
            "",
        )
        .unwrap();
        let mut slash = Entity::new(64.0, 64.0, 104);
        slash.kind = EntityKind::SlashObj(Default::default());
        let mut boss_entity = *pool.get(boss_idx).unwrap();
        let ev = boss_collision(&mut boss_entity, &mut slash, Difficulty::Normal, &mut save);
        assert!(ev.died);
        let EntityKind::Boss(bd) = boss_entity.kind else {
            panic!()
        };
        assert!(bd.dying);
    }

    #[test]
    fn boss_death_reopens_the_room() {
        let mut save = FissureBladeSaveData::new_game();
        save.can_leave_room = false;
        let ev = boss_death(&mut save, 10.0, 20.0);
        assert!(save.can_leave_room);
        assert_eq!(ev.finish_obj_at, Some((10.0, 20.0)));
        assert_eq!(ev.freeze_time, Some(60));
    }

    #[test]
    fn show_boss_finish_on_death_fires_once_freeze_expires() {
        let mut pool = EntityPool::new();
        let mut save = FissureBladeSaveData::new_game();
        let (boss_idx, _) = create_boss(
            &mut pool,
            &mut save,
            64.0,
            64.0,
            60,
            DrawMode::Normal,
            10.0,
            8.0,
            9.0,
            "",
        )
        .unwrap();
        if let EntityKind::Boss(bd) = &mut pool.get_mut(boss_idx).unwrap().kind {
            bd.dying = true;
        }
        assert!(
            show_boss_finish_on_death(&mut pool, boss_idx, 1).is_none(),
            "still frozen"
        );
        let ev = show_boss_finish_on_death(&mut pool, boss_idx, 0);
        assert!(ev.is_some());
        assert!(!pool.get(boss_idx).unwrap().active);
        let EntityKind::Boss(bd) = pool.get(boss_idx).unwrap().kind else {
            panic!()
        };
        assert!(!pool.get(bd.body_block).unwrap().active);
    }

    #[test]
    fn go_timer_fires_exactly_once_after_60_frames() {
        let mut bd = BossData {
            phase2: false,
            max_hp: 1.0,
            current_hp: 1.0,
            body_block: 0,
            dying: false,
            state: 0,
            go_wait: 60,
            name: "",
        };
        let mut fires = 0;
        for _ in 0..65 {
            if bd.tick_go_timer() {
                fires += 1;
            }
        }
        assert_eq!(fires, 1);
    }

    #[test]
    fn advance_boss_state_wraps() {
        let mut state = 0u8;
        advance_boss_state(&mut state, 3);
        assert_eq!(state, 1);
        advance_boss_state(&mut state, 3);
        advance_boss_state(&mut state, 3);
        assert_eq!(state, 3);
        advance_boss_state(&mut state, 3);
        assert_eq!(state, 1, "must wrap back to 1");
    }

    #[test]
    fn circle_warning_grows_to_r_max_and_stops() {
        let (mut pool, pools) = pool_with_attacks();
        let idx = activate_circle_warning(&mut pool, &pools, 10.0, 20.0, 32.0, 30);
        for _ in 0..20 {
            tick_circle_warning(&mut pool, idx);
        }
        let EntityKind::CircleWarning { r, r_max, .. } = pool.get(idx).unwrap().kind else {
            panic!()
        };
        assert_eq!(r, r_max);
    }

    #[test]
    fn explosion_activates_with_matching_draw_and_collision_radius() {
        let (mut pool, pools) = pool_with_attacks();
        let (idx, ev) = activate_explosion(&mut pool, &pools, 5.0, 6.0, 24.0, 0.3);
        let e = pool.get(idx).unwrap();
        assert!(e.active);
        assert_eq!(e.collider.unwrap().radius, 24.0);
        assert_eq!(ev.sfx, 52);
        assert_eq!(ev.camera_shake, 0.3);
    }

    #[test]
    fn shoot_projectile_player_owned_uses_slash_layer() {
        let (mut pool, pools) = pool_with_attacks();
        let idx = shoot_projectile(&mut pool, &pools, 0.0, 0.0, 10.0, 0.0, 5.0, 2.0, true);
        let e = pool.get(idx).unwrap();
        assert_eq!(e.collider.unwrap().layer, layer::SLASH);
        assert!(e.vx > 0.0);
    }

    #[test]
    fn shoot_projectile_boss_owned_uses_enemy_attack_layer() {
        let (mut pool, pools) = pool_with_attacks();
        let idx = shoot_projectile(&mut pool, &pools, 0.0, 0.0, 10.0, 0.0, 5.0, 2.0, false);
        let e = pool.get(idx).unwrap();
        assert_eq!(e.collider.unwrap().layer, layer::ENEMY_ATTACK);
    }

    #[test]
    fn projectile_deactivates_past_screen_bounds() {
        // A non-radial projectile's straight-line motion comes from the
        // *generic* rigidbody physics pass (`create_projectile`'s own
        // `add_rigidbody`), not `projectile:update()` itself -- which
        // only handles the radial-mode override and the bounds check.
        // `tick_projectile` alone never moves a regular shot; the real
        // game loop calls both every frame.
        let (mut pool, pools) = pool_with_attacks();
        let idx = shoot_projectile(&mut pool, &pools, 0.0, 64.0, -100.0, 64.0, 10.0, 2.0, false);
        let live_map = [0u8; data::MAP_W * data::MAP_H];
        for _ in 0..30 {
            if let Some(e) = pool.get_mut(idx) {
                entity::update_physics(&live_map, 0, 0, e);
            }
            tick_projectile(&mut pool, idx, 0.0);
        }
        assert!(!pool.get(idx).unwrap().active);
    }

    #[test]
    fn radial_projectile_orbits_without_leaving_via_screen_bounds() {
        let (mut pool, pools) = pool_with_attacks();
        let idx = pools.projectiles.get_from_pool(&pool);
        if let Some(e) = pool.get_mut(idx) {
            e.active = true;
            e.x = 64.0;
            e.y = 64.0;
            e.kind = EntityKind::Projectile(ProjectileData {
                is_player_owned: false,
                radial: Some(RadialMotion {
                    radial_dist: 1.0,
                    d_rad: 0.5,
                    cx: 64.0,
                    cy: 64.0,
                    radial_offset: 0.0,
                }),
            });
        }
        // ~110 ticks to grow from radial_dist=1 to >56 (step 0.5), then
        // ~110 more shrinking back down to <1 -- give it comfortable room.
        for _ in 0..280 {
            tick_projectile(&mut pool, idx, 0.0);
        }
        // Should have completed the out-and-back cycle and deactivated
        // via `radial_dist < 1`, never via the screen-bounds check.
        assert!(!pool.get(idx).unwrap().active);
    }

    #[test]
    fn sword_orbits_around_pivot() {
        let (mut pool, pools) = pool_with_attacks();
        let idx = get_sword_from_pool(&pools, &pool);
        if let Some(e) = pool.get_mut(idx) {
            e.active = true;
            e.kind = EntityKind::Sword(SwordData {
                cx: 64.0,
                cy: 64.0,
                time: 0.0,
                spin_speed: 0.1,
                swinging: true,
            });
        }
        tick_sword(&mut pool, idx);
        let e = pool.get(idx).unwrap();
        // At time=0, compute_pos(18) = (cx + 18, cy) since cos(0)=1, sin(0)=0.
        assert!((e.x - 82.0).abs() < 0.01);
        assert!((e.y - 64.0).abs() < 0.01);
        let EntityKind::Sword(sd) = e.kind else {
            panic!()
        };
        assert!(sd.time > 0.0, "swinging must advance time");
    }

    #[test]
    fn arena_laser_shoot_sets_up_hitboxes_across_the_axis() {
        let (mut pool, pools) = pool_with_attacks();
        let idx = shoot_arena_laser(&mut pool, &pools, Axis::Y, 1.5);
        let gm = pool.get(idx).unwrap();
        assert!(gm.active);
        assert_eq!(gm.y, 0.0);
        assert_eq!(gm.vy, 1.5);
        let EntityKind::ArenaLaser(ld) = gm.kind else {
            panic!()
        };
        for (k, &hb) in ld.hitboxes.iter().enumerate() {
            let h = pool.get(hb).unwrap();
            assert!(h.active);
            assert_eq!(h.x, (k as f32 + 0.5) * 16.0);
        }
    }

    #[test]
    fn arena_laser_deactivates_whole_group_on_exit() {
        let (mut pool, pools) = pool_with_attacks();
        let idx = shoot_arena_laser(&mut pool, &pools, Axis::Y, 1.5);
        if let Some(gm) = pool.get_mut(idx) {
            gm.y = 200.0; // force out of bounds
        }
        tick_arena_laser(&mut pool, idx);
        assert!(!pool.get(idx).unwrap().active);
        let EntityKind::ArenaLaser(ld) = pool.get(idx).unwrap().kind else {
            panic!()
        };
        for hb in ld.hitboxes {
            assert!(!pool.get(hb).unwrap().active);
        }
    }

    #[test]
    fn create_fake_boss_flashes_unless_told_not_to() {
        let mut pool = EntityPool::new();
        let (idx, flashes) = create_fake_boss(&mut pool, 76.0, 96.0, false);
        assert!(idx.is_some());
        assert!(flashes);
        let (_, no_flash) = create_fake_boss(&mut pool, 76.0, 96.0, true);
        assert!(!no_flash);
    }

    #[test]
    fn warn_and_explode_circle_fires_explosion_after_warn_time() {
        let (mut pool, pools) = pool_with_attacks();
        let mut pending = PendingExplosions::new();
        warn_and_explode_circle(&mut pool, &pools, &mut pending, 10.0, 20.0, 32.0, 5, 0.3);
        // Warning is active immediately.
        let warning_idx = pools.warnings.start;
        assert!(pool.get(warning_idx).unwrap().active);

        let mut fired_count = 0;
        for _ in 0..10 {
            fired_count += tick_pending_explosions(&mut pool, &pools, &mut pending).len();
        }
        assert_eq!(fired_count, 1, "must fire exactly one explosion");
        let explosion_idx = pools.explosions.start;
        assert!(pool.get(explosion_idx).unwrap().active);
    }

    #[test]
    fn multiple_pending_explosions_tick_independently() {
        let (mut pool, pools) = pool_with_attacks();
        let mut pending = PendingExplosions::new();
        // Stagger two calls a few frames apart, like `directed_slam`'s
        // inner loop spawning a new warning every 2-3 frames while a
        // previous one is still counting down.
        warn_and_explode_circle(&mut pool, &pools, &mut pending, 0.0, 0.0, 20.0, 5, 0.15);
        for _ in 0..3 {
            tick_pending_explosions(&mut pool, &pools, &mut pending);
        }
        warn_and_explode_circle(&mut pool, &pools, &mut pending, 50.0, 50.0, 20.0, 5, 0.15);

        let mut total_fired = 0;
        for _ in 0..10 {
            total_fired += tick_pending_explosions(&mut pool, &pools, &mut pending).len();
        }
        assert_eq!(
            total_fired, 2,
            "both pending explosions must eventually fire"
        );
    }
}
