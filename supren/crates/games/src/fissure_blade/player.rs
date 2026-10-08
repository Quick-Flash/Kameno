/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Player — port of `player.lua`. Movement, slash combo + hitbox,
//! charged shoot, dash + i-frames, charged heal, hurt/death/respawn,
//! water hazard, checkpoints.
//!
//! Systems that don't exist yet (particle pool, projectile pool, room
//! reload) are represented as [`PlayerFrameEvents`] fields instead of
//! silently dropped calls — later phases consume them once those
//! systems land. Camera shake/flash (`engine/camera.lua`) is small and
//! self-contained enough to be ported now (`camera.rs`) and applied
//! directly rather than deferred.

use super::Difficulty;
use super::camera::CameraFx;
use super::entity::{
    self, Buttons, Collider, DrawMode, Entity, EntityIdx, EntityKind, EntityPool,
    clamp_vec_to_length, layer, map_collision,
};
use super::save::FissureBladeSaveData;
use crate::pico8::math::p8_flr;
use supren_no_panic::no_panic;

// ── Constants (`player.lua`'s own locals) ──────────────────────────────

const SLASH_ANIM_SPEED: u8 = 3;
const PLR_SPEED: f32 = 1.5;
const DASH_SPEED: f32 = 11.0;
const ATK_COOLDOWN: i32 = 3 * SLASH_ANIM_SPEED as i32;
const ATK_TIME: i32 = 3 * SLASH_ANIM_SPEED as i32;
const DASH_TIME: i32 = 7;
const HURT_TIME: i32 = 24;
const DASH_COOLDOWN: i32 = 15;
const SLASH_OBJ_OFFSET: f32 = 6.0;
const WATER_ENTRY_TIME: i32 = 3;
const MAX_IFRAMES: i32 = 45;
const HEAL_CHARGE_TIME: i32 = 60;
const SHOOT_CHARGE_TIME: i32 = 5;

const SLASH_OBJ_MAX_LT: i32 = 2 * SLASH_ANIM_SPEED as i32;
const SLASH_OBJ_FRAMES: [i32; 2] = [108, 110];

#[no_panic]
fn decrement(v: &mut i32) {
    if *v > 0 {
        *v -= 1;
    }
}

// ── Animation ───────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerAnim {
    Idle,
    RunSide,
    RunUp,
    Slash1,
    Slash2,
    DashSide,
    DashDown,
    DashUp,
    Hurt,
}

/// `add_animation`'s per-state table: `(frames, speed, next_anim)`.
#[no_panic]
fn anim_table(state: PlayerAnim) -> (&'static [i32], u8, Option<PlayerAnim>) {
    match state {
        PlayerAnim::Idle => (&[1, 1, 2, 3, 2, 3, 2, 1, 1, 1, 1, 2, 1, 1, 1], 3, None),
        PlayerAnim::RunSide => (&[4, 5, 6, 7, 8, 9], 2, None),
        PlayerAnim::RunUp => (&[19, 20, 21, 22, 23, 24], 2, None),
        PlayerAnim::Slash1 => (&[10, 11, 12], SLASH_ANIM_SPEED, Some(PlayerAnim::Idle)),
        PlayerAnim::Slash2 => (&[13, 14, 15], SLASH_ANIM_SPEED, Some(PlayerAnim::Idle)),
        PlayerAnim::DashSide => (&[16], 3, None),
        PlayerAnim::DashDown => (&[17], 3, None),
        PlayerAnim::DashUp => (&[18], 3, None),
        PlayerAnim::Hurt => (
            &[
                38, 38, 39, 41, 40, 41, 40, 41, 85, 86, 86, 86, 86, 86, 86, 86, 86, 86, 86, 86, 86,
            ],
            4,
            None,
        ),
    }
}

#[no_panic]
fn change_animation(pd: &mut PlayerData, state: PlayerAnim, force: bool) {
    if pd.anim_state != state || force {
        pd.anim_state = state;
        pd.anim_tic = 0;
        pd.anim_frame = 1;
    }
}

// ── Data ────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug)]
pub struct PlayerData {
    pub anim_state: PlayerAnim,
    anim_frame: u8,
    anim_tic: u8,
    pub heal_charge_time: i32,
    pub hurt_time: i32,
    pub iframes: i32,
    pub trail_interval: i32,
    pub slash_index: u8,
    pub atk_cooldown: i32,
    pub atk_time: i32,
    pub dash_time: i32,
    pub dash_cooldown: i32,
    pub dash_x: f32,
    pub dash_y: f32,
    pub last_safe_x: f32,
    pub last_safe_y: f32,
    pub just_healed: bool,
    pub just_shot: bool,
    pub shoot_charge_time: i32,
    /// `plr.dying` — purely a "freeze `plr:update()`'s body" flag in the
    /// source (`if plr.dying then return end`), set from *three* places:
    /// a real lethal hit (`plr_collision_enter`, alongside starting the
    /// respawn coroutine), `cutscenes.lua`'s `run_cutscene` (`plr.dying =
    /// colors ~= "3"` — any multi-speaker cutscene freezes the player,
    /// not just death), and `bosses.lua`'s `create_fake_boss` (the ending
    /// montage's ghost stand-in). Only the *first* of those also starts
    /// the death/respawn coroutine — this port folds that coroutine into
    /// `update_player` itself (see its own doc comment), so it needs a
    /// way to tell "frozen for a cutscene" apart from "frozen because
    /// `death_sequence_active`" without re-triggering a fake respawn
    /// every time a cutscene sets this flag. The source doesn't need
    /// this distinction: its coroutine only ever progresses if actually
    /// registered, regardless of how many times `dying` gets set true
    /// afterward.
    pub dying: bool,
    death_sequence_active: bool,
    death_step: u8,
    death_wait: i32,
    pub slash_obj: EntityIdx,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SlashObjData {
    offset_x: f32,
    offset_y: f32,
    anim_frame: u8,
    anim_tic: u8,
}

/// `checkpoint`'s room-position destination, and `plr_stats.checkpoint_map_x/y`
/// converted to the room-shift a future room/world system (Phase 4) will
/// apply — see `RoomTransition`/`RespawnTarget` docs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomTransition {
    /// Room-origin shift, in tiles (`map_x, map_y = map_x + dx, map_y + dy`).
    pub dx: i32,
    pub dy: i32,
    /// New room-local spawn position (`plr_stats.entry_x/y`).
    pub entry_x: f32,
    pub entry_y: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RespawnTarget {
    pub map_x: i16,
    pub map_y: i16,
    pub entry_x: f32,
    pub entry_y: f32,
}

/// Every side effect this frame's player update would have triggered in
/// the source but that this port can't yet apply directly (no particle
/// pool, projectile pool, or room-reload system exists yet) — later
/// phases consume these instead of the calls being silently dropped.
#[derive(Clone, Copy, Debug, Default)]
pub struct PlayerFrameEvents {
    /// `freeze_time = N` (global hitstop, `main.lua`'s `_update` skip).
    pub freeze_time: Option<i32>,
    /// A single `sfx(id)` call (never more than one per frame from this
    /// module — the call sites that could fire in the same frame are
    /// mutually exclusive branches).
    pub sfx: Option<u8>,
    /// `standard_particle_charge(x, y, c)`.
    pub particle_charge: Option<(f32, f32, u8)>,
    /// `standard_particle_burst(x, y, c)`.
    pub particle_burst: Option<(f32, f32, u8)>,
    /// `trail_on_interval(plr, 0, 3)` firing this frame (dash afterimage;
    /// lifetime is always `3` at this call site).
    pub trail_spawn_at: Option<(f32, f32)>,
    /// Charged shot fired: `(from_x, from_y, target_x, target_y)`.
    pub shot_fired: Option<(f32, f32, f32, f32)>,
    pub stop_music: bool,
    /// `bg_color = N` (death fade).
    pub bg_color: Option<i32>,
    pub respawn: Option<RespawnTarget>,
    /// `load_level = true`.
    pub load_level: bool,
    pub room_transition: Option<RoomTransition>,
    /// `flash_camera(color, time)` — screen-fill flash overlay.
    pub camera_flash: Option<(u8, i32)>,
}

// ── Construction ────────────────────────────────────────────────────────

/// `create_player(x, y)`.
#[no_panic]
pub fn create_player(pool: &mut EntityPool, x: f32, y: f32) -> Option<(EntityIdx, PlayerData)> {
    let mut e = Entity::new(x, y, 1);
    e.collider = Some(
        Collider::new(3.0, layer::PLAYER).colliding_with(&[layer::ENEMY_ATTACK, layer::BODY_BLOCK]),
    );
    e.collide_with_map = true;
    e.kind = EntityKind::Player;
    let player_idx = pool.spawn(e)?;
    // `post_create`: `plr.slash_obj = create_slash_obj(plr)`.
    let slash_idx = create_slash_obj(pool)?;
    let pd = PlayerData {
        anim_state: PlayerAnim::Idle,
        anim_frame: 1,
        anim_tic: 0,
        heal_charge_time: 0,
        hurt_time: 0,
        iframes: 0,
        trail_interval: 0,
        slash_index: 1,
        atk_cooldown: 0,
        atk_time: 0,
        dash_time: 0,
        dash_cooldown: 0,
        dash_x: 0.0,
        dash_y: 0.0,
        // `deal(plr, ..., "last_safe_x,last_safe_y", ..., {..., 64, 64, ...})`
        // — hardcoded to (64, 64) in the source regardless of spawn
        // position, not the player's actual `x, y`. Ported verbatim.
        last_safe_x: 64.0,
        last_safe_y: 64.0,
        just_healed: false,
        just_shot: false,
        shoot_charge_time: SHOOT_CHARGE_TIME * 3,
        dying: false,
        death_sequence_active: false,
        death_step: 0,
        death_wait: 0,
        slash_obj: slash_idx,
    };
    Some((player_idx, pd))
}

/// `create_slash_obj(parent)`.
#[no_panic]
pub fn create_slash_obj(pool: &mut EntityPool) -> Option<EntityIdx> {
    let mut e = Entity::new(32.0, 32.0, 104).with_draw_mode(DrawMode::Big16);
    e.active = false;
    // `add_circle_collider(slash_obj, 10, 2, "")` — empty collide list ->
    // static (never initiates a scan; only gets scanned by bosses looking
    // for layer 2 hits).
    e.collider = Some(Collider::new(10.0, layer::SLASH));
    e.kind = EntityKind::SlashObj(SlashObjData::default());
    pool.spawn(e)
}

/// `checkpoint(x, y)`. Layer `2` here is the *same numeric layer* as the
/// player's slash hitbox (`add_circle_collider(gm, 16, 2, {1})` in the
/// source) — a real coincidence in the source, not a typo we should
/// "fix": nothing in this game ever scans for layer 2 except bosses
/// (looking for slash hits) and checkpoints never coexist with boss
/// arenas, so it's harmless in practice. Ported as-is.
#[no_panic]
pub fn spawn_checkpoint(pool: &mut EntityPool, x: f32, y: f32) -> Option<EntityIdx> {
    let mut e = Entity::new(x, y, 103);
    e.collider = Some(Collider::new(16.0, layer::SLASH).colliding_with(&[layer::PLAYER]));
    e.kind = EntityKind::Checkpoint;
    pool.spawn(e)
}

// ── Per-frame update ────────────────────────────────────────────────────

/// `plr:update()`, plus the independent death-sequence coroutine (in the
/// source, a separate `start_coroutine` registered by
/// [`player_hit`]/`plr_collision_enter`, advanced every frame by
/// `update_coroutines()` regardless of `plr:update()`'s own early
/// return) — folded into one call for a simpler call site: still dying?
/// only the death sequence advances, matching the source's
/// `if plr.dying then return end` short-circuit for the *rest* of this
/// function specifically.
#[allow(clippy::too_many_arguments)]
#[no_panic]
pub fn update_player(
    pool: &mut EntityPool,
    player_idx: EntityIdx,
    pd: &mut PlayerData,
    save: &mut FissureBladeSaveData,
    buttons: Buttons,
    live_map: &entity::LiveMap,
    room_tile_x: i32,
    room_tile_y: i32,
    boss_target: Option<(f32, f32)>,
    camera: &mut CameraFx,
) -> PlayerFrameEvents {
    let Some(entity) = pool.get(player_idx) else {
        return PlayerFrameEvents::default();
    };
    let mut e = *entity;

    if pd.dying {
        // `if plr.dying then return end` -- frozen either way; only run
        // the respawn coroutine if a real death actually started it (see
        // `dying`'s own doc comment for why these aren't the same thing).
        let ev = if pd.death_sequence_active {
            tick_death_sequence(pd, save)
        } else {
            PlayerFrameEvents::default()
        };
        if let Some(slot) = pool.get_mut(player_idx) {
            *slot = e;
        }
        return ev;
    }

    let mut ev = PlayerFrameEvents::default();
    let (mut vx, mut vy) = (0.0f32, 0.0f32);
    let (mut dx, mut dy) = (0.0f32, 0.0f32);

    if pd.dash_time <= 0 && pd.hurt_time <= 0 {
        if buttons.is_held(0) {
            dx = -1.0;
            e.flip = true;
        } else if buttons.is_held(1) {
            dx = 1.0;
            e.flip = false;
        }
        if buttons.is_held(2) {
            dy = -1.0;
        } else if buttons.is_held(3) {
            dy = 1.0;
        }

        if dx != 0.0 || dy != 0.0 {
            if pd.atk_time <= 0 {
                let anim = if dy < 0.0 {
                    PlayerAnim::RunUp
                } else {
                    PlayerAnim::RunSide
                };
                change_animation(pd, anim, false);
            }
            let speed = if pd.atk_time > 0 {
                PLR_SPEED / 4.0
            } else {
                PLR_SPEED
            };
            (vx, vy) = clamp_vec_to_length(dx, dy, speed);
        } else if pd.atk_time <= 0 {
            change_animation(pd, PlayerAnim::Idle, false);
        }
        e.vx = vx;
        e.vy = vy;

        if buttons.released(5) && pd.atk_cooldown <= 0 && !pd.just_shot {
            let slash_anim = if pd.slash_index == 1 {
                PlayerAnim::Slash1
            } else {
                PlayerAnim::Slash2
            };
            change_animation(pd, slash_anim, false);
            ev.sfx = Some(43 + pd.slash_index);
            let down_slash = dy > 0.0 || (dy == 0.0 && pd.slash_index == 1);
            let ox = if dx != 0.0 {
                dx
            } else if e.flip {
                -1.0
            } else {
                1.0
            };
            let (slash_offset_x, slash_offset_y_raw) = clamp_vec_to_length(
                ox * SLASH_OBJ_OFFSET,
                dy * SLASH_OBJ_OFFSET,
                SLASH_OBJ_OFFSET,
            );
            let slash_offset_y = slash_offset_y_raw
                - if dy == 0.0 && pd.slash_index == 2 {
                    3.0
                } else {
                    0.0
                };
            activate_slash_obj(
                pool,
                pd.slash_obj,
                e.x,
                e.y,
                e.flip,
                !down_slash,
                slash_offset_x,
                slash_offset_y,
            );
            pd.slash_index = if pd.slash_index == 2 { 1 } else { 2 };
            pd.atk_cooldown = ATK_COOLDOWN;
            pd.atk_time = ATK_TIME;
            pd.shoot_charge_time = SHOOT_CHARGE_TIME * 3;
        } else if buttons.is_held(5) && save.ammo > 0 {
            decrement(&mut pd.shoot_charge_time);
            if pd.shoot_charge_time <= 0 {
                save.ammo -= 1;
                if let Some((tx, ty)) = boss_target {
                    ev.shot_fired = Some((e.x, e.y, tx, ty));
                }
                change_animation(
                    pd,
                    if save.ammo.is_multiple_of(2) {
                        PlayerAnim::Slash1
                    } else {
                        PlayerAnim::Slash2
                    },
                    false,
                );
                pd.shoot_charge_time = SHOOT_CHARGE_TIME;
                pd.atk_time = SHOOT_CHARGE_TIME;
                pd.just_shot = true;
            }
        }
        if buttons.released(5) {
            pd.just_shot = false;
        }
    } else {
        (e.vx, e.vy) = clamp_vec_to_length(
            pd.dash_x,
            pd.dash_y,
            DASH_SPEED * pd.dash_time as f32 / DASH_TIME as f32,
        );
    }

    if buttons.is_held(4) && pd.hurt_time <= 0 && save.num_heals > 0 {
        pd.heal_charge_time += 1;
        if pd.heal_charge_time % 15 == 0 {
            ev.particle_charge = Some((e.x, e.y, 11));
            ev.sfx = Some(51);
        } else if pd.heal_charge_time >= HEAL_CHARGE_TIME {
            ev.particle_burst = Some((e.x, e.y, 11));
            ev.freeze_time = Some(3);
            camera.shake(0.2, true, false);
            pd.heal_charge_time = -30;
            save.num_heals -= 1;
            save.current_hp = save.max_hp;
            pd.just_healed = true;
            ev.sfx = Some(50);
        }
    }

    if buttons.released(4)
        && pd.dash_cooldown <= 0
        && (dx != 0.0 || dy != 0.0)
        && pd.hurt_time <= 0
        && (pd.heal_charge_time < 15 && !pd.just_healed)
    {
        let anim = if dy > 0.0 {
            PlayerAnim::DashDown
        } else if dy < 0.0 {
            PlayerAnim::DashUp
        } else {
            PlayerAnim::DashSide
        };
        change_animation(pd, anim, true);
        pd.dash_cooldown = DASH_COOLDOWN;
        pd.dash_time = DASH_TIME;
        pd.dash_x = dx;
        pd.dash_y = dy;
        pd.last_safe_x = e.x;
        pd.last_safe_y = e.y;
        pd.trail_interval = 0;
        ev.sfx = Some(46);
    }

    if buttons.released(4) {
        pd.heal_charge_time = 0;
        pd.just_healed = false;
    }

    decrement(&mut pd.atk_cooldown);
    decrement(&mut pd.atk_time);
    e.can_enter_water = pd.dash_time > (DASH_TIME - WATER_ENTRY_TIME);
    if pd.dash_time > 0 {
        if pd.trail_interval > 0 {
            pd.trail_interval -= 1;
        } else {
            ev.trail_spawn_at = Some((e.x, e.y));
            pd.trail_interval = 0; // `trail_on_interval(plr, 0, 3)`'s `interval` arg.
        }
        pd.dash_time -= 1;
    }
    decrement(&mut pd.dash_cooldown);
    decrement(&mut pd.iframes);
    decrement(&mut pd.hurt_time);

    let (_, curr_map_flag) = map_collision(live_map, room_tile_x, room_tile_y, e.x, e.y);
    e.in_water = curr_map_flag == 3;
    if e.in_water && pd.dash_time <= 0 {
        ev.sfx = Some(49);
        ev.camera_flash = Some((8, 3));
        save.current_hp = (save.current_hp - 4).clamp(1, 1000);
        e.x = pd.last_safe_x;
        e.y = pd.last_safe_y;
        e.in_water = false;
    }

    if save.can_leave_room {
        ev.room_transition = map_entry_exit(e.x, e.y);
    } else {
        e.x = e.x.clamp(0.0, 128.0);
        e.y = e.y.clamp(0.0, 128.0);
    }

    if let Some(slot) = pool.get_mut(player_idx) {
        *slot = e;
    }
    update_slash_obj(pool, pd.slash_obj, e.x, e.y);
    ev
}

/// `create_slash_obj`'s `slash_obj:update()` — tracks the parent's
/// position + its own activation offset every frame, and advances its
/// own 2-frame animation while active.
#[no_panic]
fn update_slash_obj(pool: &mut EntityPool, slash_idx: EntityIdx, parent_x: f32, parent_y: f32) {
    let Some(slot) = pool.get_mut(slash_idx) else {
        return;
    };
    if !slot.active {
        return;
    }
    let EntityKind::SlashObj(sd) = slot.kind else {
        return;
    };
    slot.x = parent_x + sd.offset_x;
    slot.y = parent_y + sd.offset_y;
}

/// `animate_all()`'s player and slash-object entries run after collisions.
#[no_panic]
pub fn animate_player_objects(
    pool: &mut EntityPool,
    player_idx: Option<EntityIdx>,
    player_data: &mut Option<PlayerData>,
) {
    if let (Some(idx), Some(pd)) = (player_idx, player_data.as_mut())
        && let Some(e) = pool.get_mut(idx)
    {
        let (frames, speed, next) = anim_table(pd.anim_state);
        let (spr, completed) =
            entity::animate_tick(frames, speed, &mut pd.anim_frame, &mut pd.anim_tic);
        e.spr = spr;
        if completed && let Some(next_state) = next {
            change_animation(pd, next_state, true);
            e.spr = anim_table(next_state).0[0];
        }
        animate_slash(pool, pd.slash_obj);
    }
}

#[no_panic]
fn animate_slash(pool: &mut EntityPool, slash_idx: EntityIdx) {
    let Some(slot) = pool.get_mut(slash_idx) else {
        return;
    };
    if !slot.active {
        return;
    }
    let EntityKind::SlashObj(mut sd) = slot.kind else {
        return;
    };
    let (spr, _) = entity::animate_tick(
        &SLASH_OBJ_FRAMES,
        SLASH_ANIM_SPEED,
        &mut sd.anim_frame,
        &mut sd.anim_tic,
    );
    slot.spr = spr;
    slot.kind = EntityKind::SlashObj(sd);
}

/// `slash_obj:activate(flipx, flipy, offset_x, offset_y)`, plus the
/// extra line right after it's called in `plr:update()`:
/// `plr.slash_obj.x, plr.slash_obj.y = plr.x, plr.y` — which immediately
/// overwrites the offset-based position `activate` itself just set, back
/// to the player's plain position, for this one activation frame only
/// (subsequent frames re-apply the offset via `update_slash_obj` above).
/// Looks like it could be an oversight, but ported verbatim per the 1:1
/// requirement — the visible effect is the slash hitbox starts centered
/// on the player for one frame before snapping to its swing offset.
#[allow(clippy::too_many_arguments)]
#[no_panic]
fn activate_slash_obj(
    pool: &mut EntityPool,
    slash_idx: EntityIdx,
    parent_x: f32,
    parent_y: f32,
    flip_x: bool,
    flip_y: bool,
    offset_x: f32,
    offset_y: f32,
) {
    let Some(slot) = pool.get_mut(slash_idx) else {
        return;
    };
    let EntityKind::SlashObj(mut sd) = slot.kind else {
        return;
    };
    sd.offset_x = offset_x;
    sd.offset_y = offset_y;
    slot.lt = Some(SLASH_OBJ_MAX_LT);
    sd.anim_frame = 1;
    sd.anim_tic = 0;
    slot.flip = flip_x;
    slot.flipy = flip_y;
    slot.active = true;
    slot.x = parent_x; // see doc comment: overwrites the offset immediately.
    slot.y = parent_y;
    slot.kind = EntityKind::SlashObj(sd);
}

/// `map_entry_exit(x, y)`. `x, y` are the player's room-local position.
#[no_panic]
fn map_entry_exit(x: f32, y: f32) -> Option<RoomTransition> {
    let (mut dx, mut dy) = (0, 0);
    let (mut entry_x, mut entry_y) = (x, y);
    if x > 128.0 {
        dx = 16;
        entry_x = 6.0;
    } else if x < 0.0 {
        dx = -16;
        entry_x = 122.0;
    } else if y > 128.0 {
        dy = 16;
        entry_y = 6.0;
    } else if y < 0.0 {
        dy = -16;
        entry_y = 122.0;
    }
    if dx != 0 || dy != 0 {
        Some(RoomTransition {
            dx,
            dy,
            entry_x,
            entry_y,
        })
    } else {
        None
    }
}

/// The death sequence's independent "coroutine" (see [`update_player`]'s
/// own doc comment for why it's folded in here instead of the source's
/// separate `start_coroutine`).
#[no_panic]
fn tick_death_sequence(pd: &mut PlayerData, save: &mut FissureBladeSaveData) -> PlayerFrameEvents {
    let mut ev = PlayerFrameEvents::default();
    if pd.death_wait > 0 {
        pd.death_wait -= 1;
        return ev;
    }
    match pd.death_step {
        0 => {
            ev.camera_flash = Some((7, 5));
            pd.death_wait = 4;
            pd.death_step = 1;
        }
        1 => {
            ev.camera_flash = Some((0, 30));
            pd.death_wait = 29;
            pd.death_step = 2;
        }
        2 => {
            ev.camera_flash = Some((7, 5));
            // `map_x,map_y = plr_stats.checkpoint_map_x, plr_stats.
            // checkpoint_map_y` in the source, unconditionally — safe
            // there only because the starting room's own checkpoint tile
            // sits right at the spawn point, so `checkpoint_x/y` (the
            // "never checkpointed" `(0,0)` sentinel from `reset_plr_
            // stats`) gets overwritten with a real value within the
            // first few frames of real play, before death is reachable.
            // This port can't rely on that same timing (the title screen
            // alone delays real gameplay by several frames), so dying
            // before ever touching a real checkpoint falls back to the
            // same true starting room `FissureBladeGame::new()` uses,
            // instead of respawning into room (0,0) -- a room with no
            // checkpoint in it at all.
            let never_checkpointed = save.checkpoint_x == 0 && save.checkpoint_y == 0;
            // Source `deal(..., "entry_x,entry_y,can_leave_room", ... true)`
            // unlocks room exits when death respawn starts. Without this,
            // dying during a boss fight leaves checkpoint room locked.
            save.can_leave_room = true;
            ev.respawn = Some(if never_checkpointed {
                RespawnTarget {
                    map_x: 0,
                    map_y: 48,
                    entry_x: 64.0,
                    entry_y: 64.0,
                }
            } else {
                RespawnTarget {
                    map_x: save.checkpoint_map_x,
                    map_y: save.checkpoint_map_y,
                    entry_x: save.checkpoint_x as f32,
                    entry_y: save.checkpoint_y as f32,
                }
            });
            pd.death_wait = 3;
            pd.death_step = 3;
        }
        3 => {
            ev.load_level = true;
            pd.death_step = 4;
        }
        _ => {}
    }
    ev
}

/// `plr_collision`: continuous push-out from a boss's body-block
/// (`other.col_layer == 5`). `dash_time <= 0` gates it (matches the
/// source: dashing lets the player pass through).
#[no_panic]
pub fn resolve_body_block_push(
    player: &mut Entity,
    dash_time: i32,
    other_x: f32,
    other_y: f32,
    other_radius: f32,
    player_radius: f32,
) {
    if dash_time > 0 {
        return;
    }
    let (dx, dy) = clamp_vec_to_length(
        other_x - player.x,
        other_y - player.y,
        p8_flr(other_radius + player_radius),
    );
    player.x = other_x - dx;
    player.y = other_y - dy;
}

/// `plr_collision_enter`: reacts to an `ENEMY_ATTACK`-layer collider
/// touching the player.
#[no_panic]
pub fn player_hit(
    pd: &mut PlayerData,
    save: &mut FissureBladeSaveData,
    difficulty: Difficulty,
) -> PlayerFrameEvents {
    // `plr_collision_enter` itself has no `not plr.dying` guard -- only
    // `other.col_layer==4 and plr.dash_time<=0 and plr.iframes<=0`
    // (checked by the caller before invoking this). That's not a gap in
    // practice: once a real death starts, `plr:update()` never runs
    // again, so `iframes` (set to `MAX_IFRAMES` by this very function)
    // never decays back to <=0 -- the *existing* guard already prevents
    // re-triggering during an active death sequence, without needing a
    // separate `dying` check here.
    let mut ev = PlayerFrameEvents::default();
    save.current_hp -= if difficulty == Difficulty::Normal {
        7
    } else {
        4
    };
    ev.sfx = Some(49);
    ev.camera_flash = Some((8, 2));
    pd.iframes = MAX_IFRAMES;
    pd.hurt_time = HURT_TIME;
    change_animation(pd, PlayerAnim::Hurt, false);
    if save.current_hp <= 0 {
        ev.stop_music = true;
        ev.bg_color = Some(8);
        pd.dying = true;
        pd.death_sequence_active = true;
        pd.death_step = 0;
        pd.death_wait = 90;
    }
    ev
}

/// `checkpoint`'s `col_on_collision_enter` closure.
#[no_panic]
pub fn checkpoint_touched(
    save: &mut FissureBladeSaveData,
    camera: &mut CameraFx,
    map_x: i16,
    map_y: i16,
    x: f32,
    y: f32,
) -> PlayerFrameEvents {
    save.checkpoint_map_x = map_x;
    save.checkpoint_map_y = map_y;
    save.current_hp = save.max_hp;
    save.num_heals = save.max_num_heals;
    save.checkpoint_x = x as i16;
    save.checkpoint_y = y as i16;
    camera.shake(0.1, false, false);
    PlayerFrameEvents {
        sfx: Some(50),
        particle_burst: Some((x, y, 11)),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buttons(bits: u8, prev: u8) -> Buttons {
        Buttons { held: bits, prev }
    }

    fn blank_map() -> entity::LiveMap {
        [0; super::super::data::MAP_W * super::super::data::MAP_H]
    }

    #[test]
    fn create_player_wires_slash_obj() {
        let mut pool = EntityPool::new();
        let (idx, pd) = create_player(&mut pool, 64.0, 64.0).unwrap();
        assert!(matches!(pool.get(idx).unwrap().kind, EntityKind::Player));
        let slash = pool.get(pd.slash_obj).unwrap();
        assert!(matches!(slash.kind, EntityKind::SlashObj(_)));
        assert!(!slash.active, "slash obj starts inactive");
    }

    #[test]
    fn holding_right_moves_player_right_and_unflips() {
        let mut pool = EntityPool::new();
        let (idx, mut pd) = create_player(&mut pool, 64.0, 64.0).unwrap();
        let mut save = FissureBladeSaveData::new_game();
        let mut camera = CameraFx::new();
        let b = buttons(1 << 1, 0);
        update_player(
            &mut pool,
            idx,
            &mut pd,
            &mut save,
            b,
            &blank_map(),
            0,
            0,
            None,
            &mut camera,
        );
        let e = pool.get(idx).unwrap();
        assert!(e.vx > 0.0);
        assert!(!e.flip);
    }

    #[test]
    fn holding_left_flips_and_moves_left() {
        let mut pool = EntityPool::new();
        let (idx, mut pd) = create_player(&mut pool, 64.0, 64.0).unwrap();
        let mut save = FissureBladeSaveData::new_game();
        let mut camera = CameraFx::new();
        let b = buttons(1, 0);
        update_player(
            &mut pool,
            idx,
            &mut pd,
            &mut save,
            b,
            &blank_map(),
            0,
            0,
            None,
            &mut camera,
        );
        let e = pool.get(idx).unwrap();
        assert!(e.vx < 0.0);
        assert!(e.flip);
    }

    #[test]
    fn slash_release_activates_slash_obj_and_sets_cooldown() {
        let mut pool = EntityPool::new();
        let (idx, mut pd) = create_player(&mut pool, 64.0, 64.0).unwrap();
        let mut save = FissureBladeSaveData::new_game();
        let mut camera = CameraFx::new();
        // Held last frame, released this frame -> `get_btn_released(5)`.
        let b = buttons(0, 1 << 5);
        let ev = update_player(
            &mut pool,
            idx,
            &mut pd,
            &mut save,
            b,
            &blank_map(),
            0,
            0,
            None,
            &mut camera,
        );
        assert_eq!(ev.sfx, Some(44)); // 43 + slash_index(1)
        // `decrement_timer(plr, "atk_cooldown")` runs later in this same
        // update, unconditionally -- so the cooldown set this frame is
        // already one lower by the time the frame ends. Matches the source.
        assert_eq!(pd.atk_cooldown, ATK_COOLDOWN - 1);
        assert_eq!(pd.slash_index, 2, "toggles after firing");
        let slash = pool.get(pd.slash_obj).unwrap();
        assert!(slash.active);
    }

    #[test]
    fn charged_shot_consumes_ammo_and_reports_shot_fired() {
        let mut pool = EntityPool::new();
        let (idx, mut pd) = create_player(&mut pool, 64.0, 64.0).unwrap();
        let mut save = FissureBladeSaveData::new_game();
        save.ammo = 4;
        let mut camera = CameraFx::new();
        let b = buttons(1 << 5, 1 << 5); // held, was already held (no release edge)
        let mut ev = PlayerFrameEvents::default();
        // `shoot_charge_time` starts at `SHOOT_CHARGE_TIME * 3` (set by
        // `create_player`, matching the source's own initial value) --
        // that many held frames are needed to bring it down to firing.
        for _ in 0..(SHOOT_CHARGE_TIME * 3) {
            ev = update_player(
                &mut pool,
                idx,
                &mut pd,
                &mut save,
                b,
                &blank_map(),
                0,
                0,
                Some((10.0, 20.0)),
                &mut camera,
            );
        }
        assert_eq!(save.ammo, 3);
        assert_eq!(ev.shot_fired, Some((64.0, 64.0, 10.0, 20.0)));
    }

    #[test]
    fn charged_shot_does_nothing_without_ammo() {
        let mut pool = EntityPool::new();
        let (idx, mut pd) = create_player(&mut pool, 64.0, 64.0).unwrap();
        let mut save = FissureBladeSaveData::new_game();
        save.ammo = 0;
        let mut camera = CameraFx::new();
        let b = buttons(1 << 5, 1 << 5);
        let ev = update_player(
            &mut pool,
            idx,
            &mut pd,
            &mut save,
            b,
            &blank_map(),
            0,
            0,
            Some((10.0, 20.0)),
            &mut camera,
        );
        assert_eq!(ev.shot_fired, None);
    }

    #[test]
    fn dash_release_sets_dash_state_and_ivelocity() {
        let mut pool = EntityPool::new();
        let (idx, mut pd) = create_player(&mut pool, 64.0, 64.0).unwrap();
        let mut save = FissureBladeSaveData::new_game();
        let mut camera = CameraFx::new();
        // Move right + release button 4 (dash trigger needs dx/dy set this frame).
        let b = buttons(1 << 1, 1 << 4);
        let ev = update_player(
            &mut pool,
            idx,
            &mut pd,
            &mut save,
            b,
            &blank_map(),
            0,
            0,
            None,
            &mut camera,
        );
        assert_eq!(ev.sfx, Some(46));
        // Both timers get set this frame, then unconditionally decremented
        // once more later in this same update (`decrement_timer` /
        // the dash-countdown block) -- matches the source.
        assert_eq!(pd.dash_time, DASH_TIME - 1);
        assert_eq!(pd.dash_cooldown, DASH_COOLDOWN - 1);
        assert_eq!(pd.dash_x, 1.0);
    }

    #[test]
    fn heal_hold_charges_and_completes_after_threshold() {
        let mut pool = EntityPool::new();
        let (idx, mut pd) = create_player(&mut pool, 64.0, 64.0).unwrap();
        let mut save = FissureBladeSaveData::new_game();
        save.current_hp = 10;
        save.num_heals = 3;
        let mut camera = CameraFx::new();
        let b = buttons(1 << 4, 1 << 4); // held continuously
        let mut last_ev = PlayerFrameEvents::default();
        // Completion needs `heal_charge_time >= HEAL_CHARGE_TIME` in an
        // `elseif` *after* the `% 15 == 0` particle-tick branch -- since
        // `HEAL_CHARGE_TIME` (60) is itself divisible by 15, the tick
        // branch wins on the frame it would otherwise complete, so
        // completion actually lands one frame later (61), not at 60
        // exactly. Matches the source's own `if ... elseif` precedence.
        for _ in 0..(HEAL_CHARGE_TIME + 1) {
            last_ev = update_player(
                &mut pool,
                idx,
                &mut pd,
                &mut save,
                b,
                &blank_map(),
                0,
                0,
                None,
                &mut camera,
            );
        }
        assert_eq!(save.current_hp, save.max_hp);
        assert_eq!(save.num_heals, 2);
        assert_eq!(last_ev.sfx, Some(50));
        assert!(last_ev.particle_burst.is_some());
        assert_eq!(last_ev.freeze_time, Some(3));
    }

    #[test]
    fn heal_does_nothing_with_no_charges() {
        let mut pool = EntityPool::new();
        let (idx, mut pd) = create_player(&mut pool, 64.0, 64.0).unwrap();
        let mut save = FissureBladeSaveData::new_game();
        save.num_heals = 0;
        save.current_hp = 10;
        let mut camera = CameraFx::new();
        let b = buttons(1 << 4, 1 << 4);
        for _ in 0..HEAL_CHARGE_TIME {
            update_player(
                &mut pool,
                idx,
                &mut pd,
                &mut save,
                b,
                &blank_map(),
                0,
                0,
                None,
                &mut camera,
            );
        }
        assert_eq!(save.current_hp, 10, "no heals available -> no healing");
    }

    #[test]
    fn player_hit_applies_normal_difficulty_damage() {
        let mut pool = EntityPool::new();
        let (_idx, mut pd) = create_player(&mut pool, 64.0, 64.0).unwrap();
        let mut save = FissureBladeSaveData::new_game();
        let ev = player_hit(&mut pd, &mut save, Difficulty::Normal);
        assert_eq!(save.current_hp, 25 - 7);
        assert_eq!(pd.iframes, MAX_IFRAMES);
        assert_eq!(pd.hurt_time, HURT_TIME);
        assert_eq!(ev.sfx, Some(49));
        assert!(!pd.dying);
    }

    #[test]
    fn player_hit_easy_difficulty_deals_less_damage() {
        let mut pool = EntityPool::new();
        let (_idx, mut pd) = create_player(&mut pool, 64.0, 64.0).unwrap();
        let mut save = FissureBladeSaveData::new_game();
        player_hit(&mut pd, &mut save, Difficulty::Easy);
        assert_eq!(save.current_hp, 25 - 4);
    }

    #[test]
    fn lethal_hit_starts_death_sequence() {
        let mut pool = EntityPool::new();
        let (_idx, mut pd) = create_player(&mut pool, 64.0, 64.0).unwrap();
        let mut save = FissureBladeSaveData::new_game();
        save.current_hp = 5;
        let ev = player_hit(&mut pd, &mut save, Difficulty::Normal);
        assert!(pd.dying);
        assert!(ev.stop_music);
        assert_eq!(ev.bg_color, Some(8));
    }

    #[test]
    fn cutscene_style_dying_without_death_sequence_just_freezes() {
        // Regression test: `cutscenes.lua`'s `run_cutscene` sets
        // `plr.dying = true` too (for any multi-speaker cutscene), but
        // that must NOT run the respawn coroutine -- only a real lethal
        // hit (`death_sequence_active`) should. Before this fix,
        // `update_player` checked only `pd.dying` and would have started
        // firing fake respawn/load_level events during an ordinary
        // cutscene freeze.
        let mut pool = EntityPool::new();
        let (idx, mut pd) = create_player(&mut pool, 64.0, 64.0).unwrap();
        let mut save = FissureBladeSaveData::new_game();
        let checkpoint_map_x_before = save.checkpoint_map_x;
        pd.dying = true; // matches `plr.dying = colors ~= "3"`, no death coroutine started
        let mut camera = CameraFx::new();
        let mut saw_any_event = false;
        for _ in 0..200 {
            let ev = update_player(
                &mut pool,
                idx,
                &mut pd,
                &mut save,
                Buttons::default(),
                &blank_map(),
                0,
                0,
                None,
                &mut camera,
            );
            if ev.respawn.is_some() || ev.load_level {
                saw_any_event = true;
            }
        }
        assert!(
            !saw_any_event,
            "a cutscene-style dying flag must never fire the respawn sequence"
        );
        assert_eq!(save.checkpoint_map_x, checkpoint_map_x_before);
    }

    #[test]
    fn death_sequence_reaches_respawn_then_load_level() {
        let mut save = FissureBladeSaveData::new_game();
        save.can_leave_room = false;
        save.checkpoint_map_x = 32;
        save.checkpoint_map_y = 16;
        save.checkpoint_x = 12;
        save.checkpoint_y = 34;
        let mut pd = PlayerData {
            anim_state: PlayerAnim::Idle,
            anim_frame: 1,
            anim_tic: 0,
            heal_charge_time: 0,
            hurt_time: 0,
            iframes: 0,
            trail_interval: 0,
            slash_index: 1,
            atk_cooldown: 0,
            atk_time: 0,
            dash_time: 0,
            dash_cooldown: 0,
            dash_x: 0.0,
            dash_y: 0.0,
            last_safe_x: 64.0,
            last_safe_y: 64.0,
            just_healed: false,
            just_shot: false,
            shoot_charge_time: 0,
            dying: true,
            death_sequence_active: true,
            death_step: 0,
            death_wait: 90,
            slash_obj: 0,
        };
        let mut saw_respawn = false;
        let mut saw_load = false;
        // Each `yield(n)` costs `n` calls to exhaust its wait, plus one
        // more call for the step body that follows it to actually fire:
        // 90 (initial wait) + 1 (step0 fires) + 4 + 1 (step1) + 29 + 1
        // (step2/respawn) + 3 + 1 (step3/load_level) = 130.
        for _ in 0..130 {
            let ev = tick_death_sequence(&mut pd, &mut save);
            if let Some(r) = ev.respawn {
                saw_respawn = true;
                assert_eq!(r.map_x, 32);
                assert_eq!(r.map_y, 16);
                assert_eq!(r.entry_x, 12.0);
                assert_eq!(r.entry_y, 34.0);
            }
            if ev.load_level {
                saw_load = true;
            }
        }
        assert!(saw_respawn, "must reach the respawn step");
        assert!(saw_load, "must reach load_level");
        assert!(save.can_leave_room, "death respawn must unlock room exits");
    }

    #[test]
    fn death_before_any_checkpoint_respawns_at_the_real_starting_room() {
        // `checkpoint_x/y` still at their fresh-save sentinel (0, 0) --
        // dying here must not respawn into room (0,0), which has no
        // checkpoint tile in it at all.
        let mut save = FissureBladeSaveData::new_game();
        let mut pd = PlayerData {
            anim_state: PlayerAnim::Idle,
            anim_frame: 1,
            anim_tic: 0,
            heal_charge_time: 0,
            hurt_time: 0,
            iframes: 0,
            trail_interval: 0,
            slash_index: 1,
            atk_cooldown: 0,
            atk_time: 0,
            dash_time: 0,
            dash_cooldown: 0,
            dash_x: 0.0,
            dash_y: 0.0,
            last_safe_x: 64.0,
            last_safe_y: 64.0,
            just_healed: false,
            just_shot: false,
            shoot_charge_time: 0,
            dying: true,
            death_sequence_active: true,
            death_step: 0,
            death_wait: 90,
            slash_obj: 0,
        };
        let mut saw_respawn = false;
        for _ in 0..130 {
            let ev = tick_death_sequence(&mut pd, &mut save);
            if let Some(r) = ev.respawn {
                saw_respawn = true;
                assert_eq!((r.map_x, r.map_y), (0, 48));
                assert_eq!((r.entry_x, r.entry_y), (64.0, 64.0));
            }
        }
        assert!(saw_respawn, "must reach the respawn step");
    }

    #[test]
    fn checkpoint_touch_sets_save_state() {
        let mut save = FissureBladeSaveData::new_game();
        save.current_hp = 3;
        save.num_heals = 0;
        let mut camera = CameraFx::new();
        let ev = checkpoint_touched(&mut save, &mut camera, 48, 16, 70.0, 40.0);
        assert_eq!(save.checkpoint_map_x, 48);
        assert_eq!(save.checkpoint_map_y, 16);
        assert_eq!(save.checkpoint_x, 70);
        assert_eq!(save.checkpoint_y, 40);
        assert_eq!(save.current_hp, save.max_hp);
        assert_eq!(save.num_heals, save.max_num_heals);
        assert_eq!(ev.sfx, Some(50));
    }

    #[test]
    fn map_entry_exit_wraps_at_right_edge() {
        let t = map_entry_exit(129.0, 64.0).unwrap();
        assert_eq!((t.dx, t.dy), (16, 0));
        assert_eq!((t.entry_x, t.entry_y), (6.0, 64.0));
    }

    #[test]
    fn map_entry_exit_none_when_in_bounds() {
        assert!(map_entry_exit(64.0, 64.0).is_none());
    }

    #[test]
    fn no_leave_room_clamps_instead_of_transitioning() {
        let mut pool = EntityPool::new();
        let (idx, mut pd) = create_player(&mut pool, 64.0, 64.0).unwrap();
        let mut save = FissureBladeSaveData::new_game();
        save.can_leave_room = false;
        pool.get_mut(idx).unwrap().x = 200.0;
        let mut camera = CameraFx::new();
        // Room origin pushed far out of the real 128x64 map so the
        // A blank (all-zero, non-water) live map isolates the clamp
        // behavior under test from the water-hazard tile lookup.
        let ev = update_player(
            &mut pool,
            idx,
            &mut pd,
            &mut save,
            Buttons::default(),
            &blank_map(),
            0,
            0,
            None,
            &mut camera,
        );
        assert!(ev.room_transition.is_none());
        assert_eq!(pool.get(idx).unwrap().x, 128.0);
    }

    #[test]
    fn body_block_push_respects_dash() {
        let mut pool = EntityPool::new();
        let (idx, _pd) = create_player(&mut pool, 10.0, 10.0).unwrap();
        let mut e = *pool.get(idx).unwrap();
        resolve_body_block_push(&mut e, 5, 12.0, 10.0, 4.0, 3.0);
        assert_eq!(
            (e.x, e.y),
            (10.0, 10.0),
            "dashing must pass through untouched"
        );
        resolve_body_block_push(&mut e, 0, 12.0, 10.0, 4.0, 3.0);
        assert_ne!((e.x, e.y), (10.0, 10.0), "not dashing must get pushed");
    }
}
