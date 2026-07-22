/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Boss attack patterns — builds promise sequences for each boss action.
//!
//! Each function takes the game state and a boss entity index, constructs
//! the appropriate promise chain, and returns the final promise index.
//!
//! Also contains the action dispatcher that executes promise actions
//! requiring game state access.

use super::boss::{bd_mut, boss_hand_indices};
#[cfg(test)]
use super::boss::bd_ref;
use super::entity::{Easing, Entity, EntityIdx, EntityKind};
use super::promise::{Action, ActionResult, EntityMethod};
use super::JustOneBossGame;

// ── Action Dispatch ─────────────────────────────────────────────────────

/// Execute a pending promise action. Called from the update loop for each
/// promise that has started but not yet been given a result.
///
/// Returns the ActionResult to feed back into the promise pool.
pub fn dispatch_action(game: &mut JustOneBossGame, action: Action) -> ActionResult {
    match action {
        Action::Noop => ActionResult::Done,
        Action::Wait(f) => ActionResult::Wait(f),

        Action::MoveTo {
            entity,
            x,
            y,
            dur,
            easing,
            anchors,
            relative,
        } => {
            if let Some(e) = game.entities.get_mut(entity) {
                if relative {
                    e.start_move_relative(x, y, dur, easing, anchors);
                } else {
                    e.start_move(x, y, dur, easing, anchors);
                }
            }
            ActionResult::Wait(dur - 1)
        }

        Action::SetExpression { entity, expr } => {
            if let Some(e) = game.entities.get_mut(entity) {
                super::boss::boss_set_expression(e, Some(expr));
            }
            ActionResult::Done
        }

        Action::SetPose { entity, pose } => {
            if let Some(e) = game.entities.get_mut(entity) {
                super::boss::hand_set_pose(e, Some(pose));
            }
            ActionResult::Done
        }

        Action::Die { entity } => {
            if let Some(e) = game.entities.get_mut(entity) {
                e.die();
            }
            ActionResult::Done
        }

        Action::SetCurtainAnim { entity, anim } => {
            if let Some(e) = game.entities.get_mut(entity) {
                if let EntityKind::Curtains { anim: ref mut a, .. } = e.kind {
                    use super::entity::CurtainAnim;
                    *a = match anim {
                        1 => CurtainAnim::Open,
                        2 => CurtainAnim::Close,
                        _ => CurtainAnim::None,
                    };
                }
            }
            ActionResult::Done
        }

        Action::Poof { entity, dx, dy } => {
            if let Some(e) = game.entities.get(entity) {
                let x = e.x;
                let y = e.y;
                game.spawn_poof(x + dx, y + dy, 0.0, 0.0);
            }
            ActionResult::Wait(12)
        }

        Action::SetAllIdle { boss } => {
            super::boss::boss_set_all_idle(game, boss, true);
            ActionResult::Done
        }

        Action::SetIdle { entity, idle } => {
            // Set is_idle on boss (if boss entity) or note it for hands
            if let Some(e) = game.entities.get_mut(entity) {
                if let Some(bd) = bd_mut(e) {
                    bd.is_idle = idle;
                }
                // Hands don't store is_idle directly; idle_mult is driven
                // in their update from boss.is_idle. But for the promise
                // pattern `self.is_idle=false`, we can just set it:
                e.is_idle = idle;
            }
            ActionResult::Done
        }

        Action::SpawnPlayingCard { hand } => {
            if let Some(he) = game.entities.get(hand) {
                if let EntityKind::MagicMirrorHand { dir, .. } = &he.kind {
                    let d = *dir;
                    let hx = he.x;
                    let hy = he.y;
                    let card_x = hx - 7.0 * d as f32;
                    let vx = -1.5 * d as f32;
                    let is_red = game.rnd(1.0) < 0.5;
                    let sprite = if is_red { 1 } else { 0 };
                    let mut card = Entity::new(
                        17,
                        card_x,
                        hy,
                        EntityKind::PlayingCard { sprite },
                    );
                    card.vx = vx;
                    card.is_boss_generated = true;
                    card.hitbox_channel = 1; // hits player
                    game.entities.spawn(card);
                }
            }
            ActionResult::Done
        }

        Action::SetBouquet { hand, holding } => {
            if let Some(e) = game.entities.get_mut(hand) {
                if let EntityKind::MagicMirrorHand {
                    is_holding_bouquet, ..
                } = &mut e.kind
                {
                    *is_holding_bouquet = holding;
                }
            }
            ActionResult::Done
        }

        Action::SetWand { hand, holding } => {
            if let Some(e) = game.entities.get_mut(hand) {
                if let EntityKind::MagicMirrorHand {
                    is_holding_wand, ..
                } = &mut e.kind
                {
                    *is_holding_wand = holding;
                }
            }
            ActionResult::Done
        }

        Action::SetTopHat { boss, wearing } => {
            if let Some(e) = game.entities.get_mut(boss) {
                if let Some(bd) = bd_mut(e) {
                    bd.is_wearing_top_hat = wearing;
                }
            }
            ActionResult::Done
        }

        Action::SetCracked { boss, cracked } => {
            if let Some(e) = game.entities.get_mut(boss) {
                if let Some(bd) = bd_mut(e) {
                    bd.is_cracked = cracked;
                }
            }
            ActionResult::Done
        }

        Action::SpawnSpinningTopHat { boss } => {
            if let Some(e) = game.entities.get(boss) {
                let bx = e.x;
                let mut hat = Entity::new(
                    2,
                    bx,
                    -32.0,
                    EntityKind::SpinningTopHat {
                        parent: Some(boss),
                    },
                );
                hat.is_boss_generated = true;
                game.entities.spawn(hat);
            }
            ActionResult::Done
        }

        Action::SpawnMagicTile { frames } => {
            game.spawn_magic_tile(frames);
            ActionResult::Done
        }

        Action::StartBattle => {
            game.scene_frame = 0;
            if let Some(phi) = game.player_health {
                if let Some(e) = game.entities.get_mut(phi) {
                    if let EntityKind::PlayerHealth { visible, .. } = &mut e.kind {
                        *visible = true;
                    }
                }
            }
            ActionResult::Done
        }

        Action::FlourishEffect { entity } => {
            if let Some(e) = game.entities.get(entity) {
                let ex = e.x;
                let ey = e.y;
                game.spawn_particle_burst(ex, ey, 20.0, 20, 3, 10.0);
                game.freeze_and_shake_screen(0, 20);
            }
            ActionResult::Done
        }

        Action::SpawnHeart => {
            let col = game.rnd_int(3, 6);
            let x = 10.0 * col as f32 - 5.0;
            let y = 4.0;
            let mut heart = Entity::new(
                26,
                x,
                y,
                EntityKind::Heart {
                    occupies_tile: false,
                },
            );
            heart.hurtbox_channel = 2; // pickup
            heart.is_boss_generated = true;
            game.entities.spawn(heart);
            ActionResult::Done
        }

        Action::SetLaserCharge { boss, frames } => {
            if let Some(e) = game.entities.get_mut(boss) {
                e.default_counter = frames;
            }
            ActionResult::Done
        }

        Action::CoinLand { coin } => {
            // Get coin target position before mutating
            let (tx, ty) = game
                .entities
                .get(coin)
                .and_then(|e| {
                    if let EntityKind::Coin {
                        target_x, target_y, ..
                    } = e.kind
                    {
                        Some((target_x, target_y))
                    } else {
                        None
                    }
                })
                .unwrap_or((45.0, 20.0));

            if let Some(e) = game.entities.get_mut(coin) {
                if let EntityKind::Coin {
                    ref mut occupies_tile,
                    ..
                } = e.kind
                {
                    *occupies_tile = true;
                }
                e.hitbox_channel = 5; // player + coin channels
            }
            game.freeze_and_shake_screen(2, 2);
            // sfx(22,1) — coin land

            // Hard mode: spawn coin_slam in 4 cardinal directions
            if game.hard_mode {
                // dir, dx, dy: left(-1,0), right(1,0), up(0,-1), down(0,1)
                const DIRS: [(i32, f32, f32); 4] =
                    [(0, -1.0, 0.0), (1, 1.0, 0.0), (2, 0.0, -1.0), (3, 0.0, 1.0)];
                for &(dir, dx, dy) in &DIRS {
                    let sx = (tx + 10.0 * dx).clamp(5.0, 75.0);
                    let sy = (ty + 8.0 * dy).clamp(4.0, 36.0);
                    let mut slam =
                        Entity::new(20, sx, sy, EntityKind::CoinSlam { dir });
                    slam.hitbox_channel = 1; // hits player
                    slam.frames_to_death = 8;
                    game.entities.spawn(slam);
                }
            }
            ActionResult::Done
        }

        Action::CoinActivate { coin } => {
            if let Some(e) = game.entities.get_mut(coin) {
                e.hitbox_channel = 1; // player
                e.hurtbox_channel = 4; // coin
            }
            ActionResult::Done
        }

        Action::Music { track: _ } => {
            // TODO: audio system
            ActionResult::Done
        }

        Action::SpawnPlayerReflection => {
            game.spawn_player_reflection();
            ActionResult::Done
        }

        Action::SpawnBossReflection => {
            game.spawn_boss_reflection();
            // Move main boss home_x += 20 for phase 3
            if let Some(bi) = game.boss {
                if let Some(e) = game.entities.get_mut(bi) {
                    if let Some(bd) = bd_mut(e) {
                        bd.home_x += 20.0;
                    }
                }
            }
            ActionResult::Done
        }

        Action::FreezeShake { freeze, shake } => {
            game.freeze_and_shake_screen(freeze, shake);
            ActionResult::Done
        }

        Action::SpawnMirrorLaser { boss, long_duration } => {
            let (bx, by) = game
                .entities
                .get(boss)
                .map_or((40.0, 0.0), |e| (e.x, e.y));
            let mut laser = Entity::new(
                25,
                bx,
                by,
                EntityKind::MirrorLaser {
                    parent: Some(boss),
                    dir: 1,
                },
            );
            laser.hitbox_channel = 1; // hits player
            if long_duration {
                laser.frames_to_death = 150;
            } else {
                laser.frames_to_death = 30;
            }
            game.entities.spawn(laser);
            ActionResult::Done
        }

        Action::SpawnFlowerPatches { boss } => {
            spawn_flower_patches(game, boss);
            ActionResult::Done
        }

        Action::SpawnCoin { boss, target } => {
            spawn_coin_towards(game, boss, target);
            ActionResult::Done
        }

        Action::BloomFlowers { boss } => {
            // sfx(16,1) — flower bloom
            // Collect indices of all flower patches owned by this boss
            let mut flower_indices = [0u8; 40];
            let mut count = 0;
            for (i, e) in game.entities.iter_render_order() {
                if let EntityKind::FlowerPatch { parent: Some(p) } = e.kind {
                    if p == boss && count < 40 {
                        flower_indices[count] = i;
                        count += 1;
                    }
                }
            }
            for i in 0..count {
                super::supporting_entities::flower_bloom(game, flower_indices[i]);
            }
            ActionResult::Done
        }

        Action::EntityMethod { entity, method } => {
            dispatch_entity_method(game, entity, method)
        }
    }
}

/// Dispatch an EntityMethod. Most of these build promise sequences.
fn dispatch_entity_method(
    game: &mut JustOneBossGame,
    entity: u8,
    method: EntityMethod,
) -> ActionResult {
    match method {
        EntityMethod::Appear => {
            // Check if this is a boss or hand
            let is_boss = game
                .entities
                .get(entity)
                .map(|e| matches!(e.kind, EntityKind::MagicMirror(_) | EntityKind::MagicMirrorReflection(_)))
                .unwrap_or(false);
            if is_boss {
                super::boss::boss_appear(game, entity);
            } else {
                super::boss::hand_appear(game, entity);
            }
            ActionResult::Done
        }

        EntityMethod::Disappear => {
            let is_boss = game
                .entities
                .get(entity)
                .map(|e| matches!(e.kind, EntityKind::MagicMirror(_) | EntityKind::MagicMirrorReflection(_)))
                .unwrap_or(false);
            if is_boss {
                super::boss::boss_disappear(game, entity);
            } else {
                super::boss::hand_disappear(game, entity);
            }
            ActionResult::Done
        }

        EntityMethod::CancelEverything => {
            super::boss::boss_cancel_everything(game, entity);
            ActionResult::Done
        }

        EntityMethod::ReturnToReadyPosition { expression } => {
            let dur = super::boss::boss_return_to_ready_position(
                game,
                entity,
                Some(expression),
            );
            ActionResult::Wait(dur)
        }

        EntityMethod::DespawnCoins => {
            let wait = super::boss::boss_despawn_coins(game, entity);
            ActionResult::Wait(wait)
        }

        EntityMethod::Pound => {
            let wait = build_hand_pound(game, entity);
            ActionResult::Wait(wait)
        }

        EntityMethod::ThrowCards => {
            let wait = build_hand_throw_cards(game, entity);
            ActionResult::Wait(wait)
        }

        EntityMethod::FlourishWand => {
            let wait = build_hand_flourish_wand(game, entity);
            ActionResult::Wait(wait)
        }

        EntityMethod::MoveToTemple => {
            let wait = build_hand_move_to_temple(game, entity);
            ActionResult::Wait(wait)
        }

        EntityMethod::ThrowHat => {
            build_boss_throw_hat(game, entity);
            ActionResult::Done
        }

        EntityMethod::ThrowCoins { target_entity, num_coins } => {
            build_boss_throw_coins(game, entity, target_entity, num_coins);
            ActionResult::Done
        }

        EntityMethod::ShootLasers { sweep } => {
            build_boss_shoot_lasers(game, entity, sweep);
            ActionResult::Done
        }

        EntityMethod::ShootLaser { long_duration } => {
            let wait = build_shoot_laser(game, entity, long_duration);
            ActionResult::Wait(wait)
        }

        EntityMethod::ConjureFlowers { extra_delay } => {
            build_boss_conjure_flowers(game, entity, extra_delay);
            ActionResult::Done
        }

        EntityMethod::CastReflection { upgraded } => {
            build_boss_cast_reflection(game, entity, upgraded);
            ActionResult::Done
        }

        EntityMethod::Reel { times } => {
            build_boss_reel(game, entity, times);
            ActionResult::Done
        }

        EntityMethod::PhaseChange => {
            build_boss_phase_change(game, entity);
            ActionResult::Done
        }

        EntityMethod::DecideNextAction => {
            build_boss_decide_next_action(game, entity);
            ActionResult::Done
        }

        EntityMethod::Intro => {
            build_boss_intro(game, entity);
            ActionResult::Done
        }

        EntityMethod::CheckForActivation => {
            // Screen activation is handled in update_screen() during the entity update loop.
            ActionResult::Done
        }

        EntityMethod::Reform => {
            build_boss_reflection_reform(game, entity);
            ActionResult::Done
        }
    }
}

// ── Helper: ternary for hard mode ───────────────────────────────────────

fn ternary_hard_mode<T>(game: &JustOneBossGame, hard_val: T, normal_val: T) -> T {
    if game.hard_mode {
        hard_val
    } else {
        normal_val
    }
}

// ── Hand patterns ───────────────────────────────────────────────────────

/// Hand: pound the mirror.
/// Matches PICO-8 `hand:pound()`.
fn build_hand_pound(game: &mut JustOneBossGame, hand: u8) -> i32 {
    // Get mirror ref and hand dir
    let (mirror_idx, dir) = match game.entities.get(hand) {
        Some(e) => match &e.kind {
            EntityKind::MagicMirrorHand { mirror, dir, .. } => (*mirror, *dir),
            _ => return 0,
        },
        None => return 0,
    };

    let (mx, my) = match mirror_idx {
        Some(mi) => match game.entities.get(mi) {
            Some(me) => (me.x, me.y),
            None => return 0,
        },
        None => return 0,
    };

    let d = 20.0 * dir as f32;

    // promise_sequence: set_pose(2), move(mx+4*dir, my+20, 15, ease_out, {d,0,d,0}),
    //                   sfx + freeze_shake, 1
    let actions = [
        Action::SetPose { entity: hand, pose: 2 },
        Action::MoveTo {
            entity: hand,
            x: mx + 4.0 * dir as f32,
            y: my + 20.0,
            dur: 15,
            easing: Easing::EaseOut,
            anchors: Some([d, 0.0, d, 0.0]),
            relative: false,
        },
        Action::FreezeShake { freeze: 0, shake: 2 },
        Action::Wait(1),
    ];
    game.entity_promise_sequence(hand, &actions);
    // set_pose + 15 frames move + freeze/shake + 1 frame = ~17
    17
}

/// Hand: throw cards across rows.
/// Matches PICO-8 `hand:throw_cards()`.
fn build_hand_throw_cards(game: &mut JustOneBossGame, hand: u8) -> i32 {
    let (is_right_hand, is_reflection, dir) = match game.entities.get(hand) {
        Some(e) => match &e.kind {
            EntityKind::MagicMirrorHand {
                is_right_hand,
                is_reflection,
                dir,
                ..
            } => (*is_right_hand, *is_reflection, *dir),
            _ => return 0,
        },
        None => return 0,
    };

    let is_first = is_right_hand != is_reflection;
    let initial_wait = if is_first {
        0
    } else {
        ternary_hard_mode(game, 13, 19)
    };

    // Build: promise_sequence(initial_wait, set_idle(false))
    let mut actions_buf = [Action::Noop; 64];
    let mut action_count = 0;

    actions_buf[action_count] = Action::Wait(initial_wait);
    action_count += 1;
    actions_buf[action_count] = Action::SetIdle { entity: hand, idle: false };
    action_count += 1;

    // For each row
    let start_r: i32 = if is_first { 0 } else { 1 };
    let mut r = start_r;
    while r <= 4 {
        let row_y = 8.0 * (r % 5) as f32 + 4.0;
        let df = dir as f32;

        // set_pose(3)
        actions_buf[action_count] = Action::SetPose { entity: hand, pose: 3 };
        action_count += 1;
        // move to row
        actions_buf[action_count] = Action::MoveTo {
            entity: hand,
            x: 40.0 + 52.0 * df,
            y: row_y,
            dur: 18,
            easing: Easing::EaseOutIn,
            anchors: Some([10.0 * df, -10.0, 10.0 * df, 10.0]),
            relative: false,
        };
        action_count += 1;
        // set_pose(2)
        actions_buf[action_count] = Action::SetPose { entity: hand, pose: 2 };
        action_count += 1;
        // wait
        actions_buf[action_count] = Action::Wait(ternary_hard_mode(game, 0, 12));
        action_count += 1;
        // set_pose(1) — throw pose
        actions_buf[action_count] = Action::SetPose { entity: hand, pose: 1 };
        action_count += 1;
        // spawn card
        actions_buf[action_count] = Action::SpawnPlayingCard { hand };
        action_count += 1;
        // wait 10
        actions_buf[action_count] = Action::Wait(10);
        action_count += 1;

        r += 2;
    }

    game.entity_promise_sequence(hand, &actions_buf[..action_count]);

    // Approximate total duration
    let num_rows = ((4 - start_r) / 2 + 1) as i32;
    initial_wait + num_rows * (18 + ternary_hard_mode(game, 0, 12) + 10)
}

/// Hand: flourish wand — move to position and cast spell effect.
/// Matches PICO-8 `hand:flourish_wand()`.
fn build_hand_flourish_wand(game: &mut JustOneBossGame, hand: u8) -> i32 {
    let dir = match game.entities.get(hand) {
        Some(e) => match &e.kind {
            EntityKind::MagicMirrorHand { dir, .. } => *dir,
            _ => return 0,
        },
        None => return 0,
    };

    let df = dir as f32;
    let actions = [
        Action::MoveTo {
            entity: hand,
            x: 40.0 + 20.0 * df,
            y: -30.0,
            dur: 12,
            easing: Easing::EaseOut,
            anchors: Some([-20.0, 20.0, 0.0, 20.0]),
            relative: false,
        },
        Action::SetPose { entity: hand, pose: 6 },
        Action::FlourishEffect { entity: hand },
    ];
    game.entity_promise_sequence(hand, &actions);
    12 // move duration
}

/// Hand: move to temple position (beside mirror).
/// Matches PICO-8 `hand:move_to_temple()`.
fn build_hand_move_to_temple(game: &mut JustOneBossGame, hand: u8) -> i32 {
    let (mirror_idx, dir) = match game.entities.get(hand) {
        Some(e) => match &e.kind {
            EntityKind::MagicMirrorHand { mirror, dir, .. } => (*mirror, *dir),
            _ => return 0,
        },
        None => return 0,
    };

    let (mx, my) = match mirror_idx {
        Some(mi) => match game.entities.get(mi) {
            Some(me) => (me.x, me.y),
            None => return 0,
        },
        None => return 0,
    };

    let actions = [
        Action::SetPose { entity: hand, pose: 1 },
        Action::MoveTo {
            entity: hand,
            x: mx + 13.0 * dir as f32,
            y: my,
            dur: 20,
            easing: Easing::Linear,
            anchors: None,
            relative: false,
        },
    ];
    game.entity_promise_sequence(hand, &actions);
    20
}

// ── Boss patterns ───────────────────────────────────────────────────────

/// Boss: throw hat.
/// Matches PICO-8 `boss:throw_hat()`.
fn build_boss_throw_hat(game: &mut JustOneBossGame, boss: u8) {
    let (lh, rh) = boss_hand_indices(game, boss);
    let bx = game.entities.get(boss).map_or(40.0, |e| e.x);
    let by = game.entities.get(boss).map_or(-28.0, |e| e.y);

    let mut actions_buf = [Action::Noop; 16];
    let mut n = 0;

    // set_all_idle
    actions_buf[n] = Action::SetAllIdle { boss };
    n += 1;

    // left_hand disappear
    if let Some(lhi) = lh {
        actions_buf[n] = Action::EntityMethod {
            entity: lhi,
            method: EntityMethod::Disappear,
        };
        n += 1;
    }

    // right_hand appear
    if let Some(rhi) = rh {
        actions_buf[n] = Action::EntityMethod {
            entity: rhi,
            method: EntityMethod::Appear,
        };
        n += 1;
    }

    // move right hand above mirror
    if let Some(rhi) = rh {
        actions_buf[n] = Action::MoveTo {
            entity: rhi,
            x: bx + 5.0,
            y: by - 6.0,
            dur: 15,
            easing: Easing::Linear,
            anchors: None,
            relative: false,
        };
        n += 1;
        // set_pose 1
        actions_buf[n] = Action::SetPose { entity: rhi, pose: 1 };
        n += 1;
    }

    // wait 30
    actions_buf[n] = Action::Wait(30);
    n += 1;

    // set_pose default
    if let Some(rhi) = rh {
        actions_buf[n] = Action::SetPose { entity: rhi, pose: 3 };
        n += 1;
    }

    // remove hat, spawn spinning hat
    actions_buf[n] = Action::SetTopHat { boss, wearing: false };
    n += 1;
    actions_buf[n] = Action::SpawnSpinningTopHat { boss };
    n += 1;

    // move hand away
    if let Some(rhi) = rh {
        actions_buf[n] = Action::MoveTo {
            entity: rhi,
            x: 14.0,
            y: 5.0,
            dur: 3,
            easing: Easing::EaseIn,
            anchors: None,
            relative: true,
        };
        n += 1;
    }

    // wait 30
    actions_buf[n] = Action::Wait(30);
    n += 1;

    game.entity_promise_sequence(boss, &actions_buf[..n]);
}

/// Boss: throw coins at a target.
/// Matches PICO-8 `boss:throw_coins(target, num_coins)`.
fn build_boss_throw_coins(
    game: &mut JustOneBossGame,
    boss: u8,
    target_entity: EntityIdx,
    num_coins: i32,
) {
    let (_, rh) = boss_hand_indices(game, boss);
    let coins = num_coins.max(1).min(4) as usize;

    // set_all_idle, right_hand move_to_temple
    let mut actions_buf = [Action::Noop; 64];
    let mut n = 0;

    actions_buf[n] = Action::SetAllIdle { boss };
    n += 1;

    if let Some(rhi) = rh {
        actions_buf[n] = Action::EntityMethod {
            entity: rhi,
            method: EntityMethod::MoveToTemple,
        };
        n += 1;
    }

    // Repeat for each coin
    for _ in 0..coins {
        // set_expression(7) — concentrating
        actions_buf[n] = Action::SetExpression { entity: boss, expr: 7 };
        n += 1;

        // right hand set_pose(1)
        if let Some(rhi) = rh {
            actions_buf[n] = Action::SetPose { entity: rhi, pose: 1 };
            n += 1;
        }

        // wait before coin flip
        actions_buf[n] = Action::Wait(ternary_hard_mode(game, 7, 15));
        n += 1;

        // Spawn coin towards target
        actions_buf[n] = Action::SpawnCoin { boss, target: target_entity };
        n += 1;

        // set_pose(4) — release
        if let Some(rhi) = rh {
            actions_buf[n] = Action::SetPose { entity: rhi, pose: 4 };
            n += 1;
        }

        // set_expression(3) — satisfied
        actions_buf[n] = Action::SetExpression { entity: boss, expr: 3 };
        n += 1;

        // wait
        actions_buf[n] = Action::Wait(20);
        n += 1;
    }

    game.entity_promise_sequence(boss, &actions_buf[..n]);
}

/// Boss: shoot lasers.
/// Matches PICO-8 `boss:shoot_lasers(sweep)`.
fn build_boss_shoot_lasers(game: &mut JustOneBossGame, boss: u8, sweep: bool) {
    let (lh, rh) = boss_hand_indices(game, boss);

    // Hide both hands
    let mut actions_buf = [Action::Noop; 48];
    let mut n = 0;

    if let Some(lhi) = lh {
        actions_buf[n] = Action::EntityMethod {
            entity: lhi,
            method: EntityMethod::Disappear,
        };
        n += 1;
    }
    if let Some(rhi) = rh {
        actions_buf[n] = Action::EntityMethod {
            entity: rhi,
            method: EntityMethod::Disappear,
        };
        n += 1;
    }

    // set_expression default
    actions_buf[n] = Action::SetExpression { entity: boss, expr: 5 };
    n += 1;
    // set_all_idle
    actions_buf[n] = Action::SetAllIdle { boss };
    n += 1;

    // 3 laser shots
    let mut col = game.rnd_int(0, 7);
    for _ in 0..3 {
        let col_offset = game.rnd_int(2, ternary_hard_mode(game, 3, 6));
        col = (col + col_offset) % 8;

        let move_dur = ternary_hard_mode(game, 10, 15);
        // Move to column
        actions_buf[n] = Action::MoveTo {
            entity: boss,
            x: 10.0 * col as f32 + 5.0,
            y: -20.0,
            dur: move_dur,
            easing: Easing::EaseIn,
            anchors: Some([0.0, -10.0, 0.0, -10.0]),
            relative: false,
        };
        n += 1;

        // Wait 1 frame
        actions_buf[n] = Action::Wait(1);
        n += 1;

        // Sweep movement if applicable
        if sweep {
            let sweep_dir = if col > 5 || (game.rnd(1.0) < 0.5 && col > 1) {
                -2
            } else {
                2
            };
            col = ((col as i32 + sweep_dir) as i32).max(0).min(7) as i32;
            actions_buf[n] = Action::MoveTo {
                entity: boss,
                x: 10.0 * sweep_dir as f32,
                y: 0.0,
                dur: 40,
                easing: Easing::Linear,
                anchors: None,
                relative: true,
            };
            n += 1;
        }

        // Shoot laser
        let charge_wait = ternary_hard_mode(game, 2, 12);
        actions_buf[n] = Action::Wait(charge_wait);
        n += 1;
        actions_buf[n] = Action::SetLaserCharge { boss, frames: 31 };
        n += 1;
        actions_buf[n] = Action::Wait(12);
        n += 1;
        // Fire
        actions_buf[n] = Action::SetExpression { entity: boss, expr: 0 };
        n += 1;
        actions_buf[n] = Action::FreezeShake { freeze: 0, shake: 4 };
        n += 1;
        actions_buf[n] = Action::SpawnMirrorLaser { boss, long_duration: false };
        n += 1;
        actions_buf[n] = Action::Wait(16);
        n += 1;
        // cooldown
        actions_buf[n] = Action::SetExpression { entity: boss, expr: 5 };
        n += 1;
        actions_buf[n] = Action::Wait(5);
        n += 1;

        if n >= 46 {
            break;
        }
    }

    game.entity_promise_sequence(boss, &actions_buf[..n]);
}

/// Boss or reflection: shoot a single laser.
/// Matches PICO-8 `self:shoot_laser(long_duration)`.
fn build_shoot_laser(game: &mut JustOneBossGame, entity: u8, long_duration: bool) -> i32 {
    let charge_wait = ternary_hard_mode(game, 2, 12);
    let laser_dur = if long_duration { 173 } else { 31 };
    let after_dur = if long_duration { 166 } else { 16 };

    let actions = [
        Action::Wait(charge_wait),
        Action::SetLaserCharge { boss: entity, frames: laser_dur },
        Action::Wait(12),
        Action::SetExpression { entity, expr: 0 },
        Action::FreezeShake { freeze: 0, shake: 4 },
        Action::SpawnMirrorLaser { boss: entity, long_duration },
        Action::Wait(after_dur),
        Action::SetExpression { entity, expr: 5 },
        Action::Wait(5),
    ];
    game.entity_promise_sequence(entity, &actions);
    charge_wait + 12 + after_dur + 5
}

/// Boss: conjure flowers.
/// Matches PICO-8 `boss:conjure_flowers(extra_delay)`.
fn build_boss_conjure_flowers(game: &mut JustOneBossGame, boss: u8, extra_delay: i32) {
    let (lh, rh) = boss_hand_indices(game, boss);

    let mut actions_buf = [Action::Noop; 16];
    let mut n = 0;

    // set_all_idle
    actions_buf[n] = Action::SetAllIdle { boss };
    n += 1;

    // left hand move_to_temple
    if let Some(lhi) = lh {
        actions_buf[n] = Action::EntityMethod {
            entity: lhi,
            method: EntityMethod::MoveToTemple,
        };
        n += 1;
    }

    // right hand move_to_temple
    if let Some(rhi) = rh {
        actions_buf[n] = Action::EntityMethod {
            entity: rhi,
            method: EntityMethod::MoveToTemple,
        };
        n += 1;
    }

    // set_expression(2) — concentrating
    actions_buf[n] = Action::SetExpression { entity: boss, expr: 2 };
    n += 1;

    // Spawn flowers
    actions_buf[n] = Action::SpawnFlowerPatches { boss };
    n += 1;
    // Wait for flower spawn + extra_delay + bloom time
    let bloom_wait = extra_delay + ternary_hard_mode(game, 50, 65);
    actions_buf[n] = Action::Wait(bloom_wait);
    n += 1;
    // Bloom all flower patches
    actions_buf[n] = Action::BloomFlowers { boss };
    n += 1;

    // After bloom
    if let Some(lhi) = lh {
        actions_buf[n] = Action::SetPose { entity: lhi, pose: 5 };
        n += 1;
    }
    if let Some(rhi) = rh {
        actions_buf[n] = Action::SetPose { entity: rhi, pose: 5 };
        n += 1;
    }
    actions_buf[n] = Action::SetExpression { entity: boss, expr: 3 };
    n += 1;
    actions_buf[n] = Action::Wait(31);
    n += 1;

    game.entity_promise_sequence(boss, &actions_buf[..n]);
}

/// Boss: cast reflection (spawn player or boss reflection).
/// Matches PICO-8 `boss:cast_reflection(upgraded_version)`.
fn build_boss_cast_reflection(game: &mut JustOneBossGame, boss: u8, upgraded: bool) {
    let (lh, rh) = boss_hand_indices(game, boss);

    let mut actions_buf = [Action::Noop; 32];
    let mut n = 0;

    // set_all_idle
    actions_buf[n] = Action::SetAllIdle { boss };
    n += 1;

    // Left hand move to position
    if let Some(lhi) = lh {
        actions_buf[n] = Action::MoveTo {
            entity: lhi,
            x: 23.0,
            y: 14.0,
            dur: 20,
            easing: Easing::EaseIn,
            anchors: None,
            relative: true,
        };
        n += 1;
        actions_buf[n] = Action::SetPose { entity: lhi, pose: 1 };
        n += 1;
    }

    // Right hand wave (2x)
    if let Some(rhi) = rh {
        for _ in 0..2 {
            actions_buf[n] = Action::MoveTo {
                entity: rhi,
                x: 0.0,
                y: 0.0,
                dur: 40,
                easing: Easing::Linear,
                anchors: Some([18.0, 6.0, -18.0, 6.0]),
                relative: true,
            };
            n += 1;
        }
    }

    // Upgraded version: right hand gets wand too
    if upgraded {
        if let Some(rhi) = rh {
            actions_buf[n] = Action::SetPose { entity: rhi, pose: 1 };
            n += 1;
            actions_buf[n] = Action::SetWand { hand: rhi, holding: true };
            n += 1;
            actions_buf[n] = Action::Poof { entity: rhi, dx: -10.0, dy: 0.0 };
            n += 1;
            actions_buf[n] = Action::Wait(30);
            n += 1;
            actions_buf[n] = Action::EntityMethod {
                entity: rhi,
                method: EntityMethod::FlourishWand,
            };
            n += 1;
        }
    }

    // set_expression(1) — smile
    actions_buf[n] = Action::SetExpression { entity: boss, expr: 1 };
    n += 1;

    // Left hand gets wand
    if let Some(lhi) = lh {
        actions_buf[n] = Action::SetWand { hand: lhi, holding: true };
        n += 1;
        actions_buf[n] = Action::Poof { entity: lhi, dx: 10.0, dy: 0.0 };
        n += 1;
    }

    actions_buf[n] = Action::Wait(30);
    n += 1;

    // Left hand flourish
    if let Some(lhi) = lh {
        actions_buf[n] = Action::EntityMethod {
            entity: lhi,
            method: EntityMethod::FlourishWand,
        };
        n += 1;
    }

    // set_expression(3) — proud
    actions_buf[n] = Action::SetExpression { entity: boss, expr: 3 };
    n += 1;
    actions_buf[n] = Action::Wait(5);
    n += 1;

    // Spawn the reflection
    if upgraded {
        actions_buf[n] = Action::SpawnBossReflection;
    } else {
        actions_buf[n] = Action::SpawnPlayerReflection;
    }
    n += 1;

    // Cooldown
    actions_buf[n] = Action::Wait(55);
    n += 1;

    game.entity_promise_sequence(boss, &actions_buf[..n]);
}

/// Boss: reel (hurt reaction).
/// Matches PICO-8 `boss:reel(times)`.
fn build_boss_reel(game: &mut JustOneBossGame, boss: u8, times: i32) {
    // Spawn a heart
    // appear + set_pose on all, set is_cracked
    let (lh, rh) = boss_hand_indices(game, boss);

    let mut actions_buf = [Action::Noop; 32];
    let mut n = 0;

    // Spawn heart
    actions_buf[n] = Action::SpawnHeart;
    n += 1;

    // Appear all
    if let Some(lhi) = lh {
        actions_buf[n] = Action::EntityMethod {
            entity: lhi,
            method: EntityMethod::Appear,
        };
        n += 1;
        actions_buf[n] = Action::SetPose { entity: lhi, pose: 3 };
        n += 1;
    }
    if let Some(rhi) = rh {
        actions_buf[n] = Action::EntityMethod {
            entity: rhi,
            method: EntityMethod::Appear,
        };
        n += 1;
        actions_buf[n] = Action::SetPose { entity: rhi, pose: 3 };
        n += 1;
    }

    // Set cracked if phase >= 3
    if game.boss_phase >= 3 {
        actions_buf[n] = Action::SetCracked { boss, cracked: true };
        n += 1;
    }

    // Rainbow expression
    actions_buf[n] = Action::SetExpression { entity: boss, expr: 8 };
    n += 1;

    // Set all idle
    actions_buf[n] = Action::SetAllIdle { boss };
    n += 1;

    // Shake repetitions
    let reps = times.min(10);
    for _ in 0..reps {
        actions_buf[n] = Action::FreezeShake { freeze: 0, shake: 2 };
        n += 1;
        actions_buf[n] = Action::Wait(5);
        n += 1;
        if n >= 30 {
            break;
        }
    }

    game.entity_promise_sequence(boss, &actions_buf[..n.min(32)]);
}

/// Boss: phase change animation.
/// Matches PICO-8 `boss:phase_change()`.
fn build_boss_phase_change(game: &mut JustOneBossGame, boss: u8) {
    game.next_reflection_color = 1;

    // For now, simplified phase change — just return to ready position
    // Full animations (hat appear, bouquet, etc.) are complex multi-step sequences
    // that will be refined during integration

    match game.boss_phase {
        0 => {
            // Phase 0→1: top hat appears
            let mut actions = [Action::Noop; 4];
            let mut n = 0;
            actions[n] = Action::SetTopHat { boss, wearing: true };
            n += 1;
            actions[n] = Action::Poof { entity: boss, dx: 0.0, dy: -10.0 };
            n += 1;
            actions[n] = Action::Wait(35);
            n += 1;
            game.entity_promise_sequence(boss, &actions[..n]);
        }
        1 => {
            // Phase 1→2: player reflection appears (or hard mode variants)
            // return_to_ready_position first
            let actions = [
                Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::ReturnToReadyPosition { expression: 2 },
                },
            ];
            game.entity_promise_sequence(boss, &actions);
        }
        2 => {
            // Phase 2→3: cast player reflection
            let actions = [
                Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::ReturnToReadyPosition { expression: 2 },
                },
                Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::CastReflection { upgraded: false },
                },
                Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::ReturnToReadyPosition { expression: 1 },
                },
                Action::Wait(60),
            ];
            game.entity_promise_sequence(boss, &actions);
        }
        3 => {
            if !game.hard_mode {
                // Phase 3→4: cast boss reflection
                let actions = [
                    Action::EntityMethod {
                        entity: boss,
                        method: EntityMethod::ReturnToReadyPosition { expression: 2 },
                    },
                    Action::EntityMethod {
                        entity: boss,
                        method: EntityMethod::CastReflection { upgraded: true },
                    },
                    Action::EntityMethod {
                        entity: boss,
                        method: EntityMethod::ReturnToReadyPosition { expression: 1 },
                    },
                    Action::Wait(60),
                ];
                game.entity_promise_sequence(boss, &actions);
            }
        }
        _ => {}
    }
}

/// Boss: decide next action (attack selection loop).
/// Matches PICO-8 `boss:decide_next_action()`.
fn build_boss_decide_next_action(game: &mut JustOneBossGame, boss: u8) {
    // Attack selection based on boss_phase
    // This builds a promise sequence for one attack, then chains back to decide_next_action

    let phase = game.boss_phase;

    // Select attack based on phase
    match phase {
        1 => {
            // Phase 1: flowers → cards → coins
            let m = game.rnd_int(0, 2);
            match m {
                0 => {
                    let actions = [
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::ConjureFlowers { extra_delay: 0 },
                        },
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::ReturnToReadyPosition { expression: 1 },
                        },
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::DecideNextAction,
                        },
                    ];
                    game.entity_promise_sequence(boss, &actions);
                }
                1 => {
                    let actions = [
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::ThrowCards,
                        },
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::ReturnToReadyPosition { expression: 1 },
                        },
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::DecideNextAction,
                        },
                    ];
                    game.entity_promise_sequence(boss, &actions);
                }
                _ => {
                    let actions = [
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::ThrowCoins {
                                target_entity: game.player,
                                num_coins: 4,
                            },
                        },
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::ReturnToReadyPosition { expression: 1 },
                        },
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::DecideNextAction,
                        },
                    ];
                    game.entity_promise_sequence(boss, &actions);
                }
            }
        }
        2 => {
            // Phase 2: add shoot_lasers
            let m = game.rnd_int(0, 3);
            match m {
                0 => {
                    let actions = [
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::ConjureFlowers { extra_delay: 0 },
                        },
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::ReturnToReadyPosition { expression: 1 },
                        },
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::DecideNextAction,
                        },
                    ];
                    game.entity_promise_sequence(boss, &actions);
                }
                1 => {
                    let actions = [
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::ThrowCards,
                        },
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::ReturnToReadyPosition { expression: 1 },
                        },
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::DecideNextAction,
                        },
                    ];
                    game.entity_promise_sequence(boss, &actions);
                }
                2 => {
                    let actions = [
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::ShootLasers { sweep: false },
                        },
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::ReturnToReadyPosition { expression: 1 },
                        },
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::DecideNextAction,
                        },
                    ];
                    game.entity_promise_sequence(boss, &actions);
                }
                _ => {
                    let actions = [
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::ThrowCoins {
                                target_entity: game.player,
                                num_coins: 4,
                            },
                        },
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::ReturnToReadyPosition { expression: 1 },
                        },
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::DecideNextAction,
                        },
                    ];
                    game.entity_promise_sequence(boss, &actions);
                }
            }
        }
        _ => {
            // Phase 3+: full attack rotation
            let m = game.rnd_int(0, 4);
            match m {
                0 => {
                    let actions = [
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::ConjureFlowers { extra_delay: 0 },
                        },
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::ReturnToReadyPosition { expression: 1 },
                        },
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::DecideNextAction,
                        },
                    ];
                    game.entity_promise_sequence(boss, &actions);
                }
                1 => {
                    let actions = [
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::ThrowCards,
                        },
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::ReturnToReadyPosition { expression: 1 },
                        },
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::DecideNextAction,
                        },
                    ];
                    game.entity_promise_sequence(boss, &actions);
                }
                2 => {
                    let actions = [
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::ShootLasers { sweep: false },
                        },
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::ReturnToReadyPosition { expression: 1 },
                        },
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::DecideNextAction,
                        },
                    ];
                    game.entity_promise_sequence(boss, &actions);
                }
                3 => {
                    let actions = [
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::DespawnCoins,
                        },
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::ThrowCoins {
                                target_entity: game.player,
                                num_coins: 4,
                            },
                        },
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::ReturnToReadyPosition { expression: 1 },
                        },
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::DecideNextAction,
                        },
                    ];
                    game.entity_promise_sequence(boss, &actions);
                }
                _ => {
                    let actions = [
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::ThrowHat,
                        },
                        Action::Wait(60),
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::ReturnToReadyPosition { expression: 1 },
                        },
                        Action::EntityMethod {
                            entity: boss,
                            method: EntityMethod::DecideNextAction,
                        },
                    ];
                    game.entity_promise_sequence(boss, &actions);
                }
            }
        }
    }
}

/// Boss: intro sequence.
/// Matches PICO-8 `boss:intro()`.
fn build_boss_intro(game: &mut JustOneBossGame, boss: u8) {
    // Simplified intro: appear, set expression, ready position, decide next action
    let actions = [
        Action::EntityMethod {
            entity: boss,
            method: EntityMethod::Appear,
        },
        Action::SetExpression { entity: boss, expr: 1 },
        Action::Wait(30),
        Action::EntityMethod {
            entity: boss,
            method: EntityMethod::ReturnToReadyPosition { expression: 1 },
        },
        Action::EntityMethod {
            entity: boss,
            method: EntityMethod::PhaseChange,
        },
        Action::EntityMethod {
            entity: boss,
            method: EntityMethod::DecideNextAction,
        },
    ];
    game.entity_promise_sequence(boss, &actions);
}

/// Boss reflection: reform (merge back into main boss then die).
/// Matches PICO-8 `reflection:reform()`.
fn build_boss_reflection_reform(game: &mut JustOneBossGame, entity: u8) {
    // Move towards main boss position then die
    let (bx, by) = if let Some(bi) = game.boss {
        game.entities
            .get(bi)
            .map_or((40.0, -28.0), |e| (e.x, e.y))
    } else {
        (40.0, -28.0)
    };

    // Move self + hands towards boss
    let (lh, rh) = boss_hand_indices(game, entity);
    let (boss_lh, boss_rh) = if let Some(bi) = game.boss {
        boss_hand_indices(game, bi)
    } else {
        (None, None)
    };

    let mut actions_buf = [Action::Noop; 8];
    let mut n = 0;

    // Move self
    actions_buf[n] = Action::MoveTo {
        entity,
        x: bx,
        y: by,
        dur: 10,
        easing: Easing::EaseOut,
        anchors: None,
        relative: false,
    };
    n += 1;

    // Move hands
    for (src, dst) in [(lh, boss_lh), (rh, boss_rh)] {
        if let (Some(si), Some(di)) = (src, dst) {
            let (dx, dy) = game
                .entities
                .get(di)
                .map_or((0.0, 0.0), |e| (e.x, e.y));
            actions_buf[n] = Action::MoveTo {
                entity: si,
                x: dx,
                y: dy,
                dur: 10,
                easing: Easing::EaseOut,
                anchors: None,
                relative: false,
            };
            n += 1;
        }
    }

    // Wait then die
    actions_buf[n] = Action::Wait(10);
    n += 1;
    actions_buf[n] = Action::Die { entity };
    n += 1;

    game.entity_promise_sequence(entity, &actions_buf[..n]);
}

// ── Flower & Coin spawn helpers ─────────────────────────────────────────

/// Spawn flower patches at positions determined by `conjure_flowers_counter`.
/// Matches PICO-8 `conjure_flowers` inline function spawn logic.
fn spawn_flower_patches(game: &mut JustOneBossGame, boss: u8) {
    let is_reflection = game
        .entities
        .get(boss)
        .map(|e| matches!(e.kind, EntityKind::MagicMirrorReflection(_)))
        .unwrap_or(false);

    // Advance counter (only if boss or hard mode)
    if game.hard_mode || !is_reflection {
        let offset = game.rnd_int(0, 2);
        game.conjure_flowers_counter = 1 + (game.conjure_flowers_counter + offset) % 8;
    }

    // Pattern table from PICO-8: {1,2,3,5,7,9,10,11}
    const PATTERN: [i32; 8] = [1, 2, 3, 5, 7, 9, 10, 11];
    let counter_val = PATTERN[(game.conjure_flowers_counter - 1).clamp(0, 7) as usize];

    // Generate flower locations
    let mut locations = [(0i32, 0i32); 40];
    let mut loc_count = 0;
    let mut n: i32 = 0;

    for i in 0..40i32 {
        if i == n {
            // do_a_math: step = mid(1, do_a_math(2)+do_a_math(3)+do_a_math(5), 3)
            let da2 = if (n + counter_val) % 2 > 0 { 1 } else { 0 };
            let da3 = if (n + counter_val) % 3 > 0 { 1 } else { 0 };
            let da5 = if (n + counter_val) % 5 > 0 { 1 } else { 0 };
            let step = (da2 + da3 + da5).clamp(1, 3);
            n += step;
            if !is_reflection {
                let x = (i % 8) * 10 + 5;
                let y = 8 * (i / 8) + 4;
                if loc_count < 40 {
                    locations[loc_count] = (x, y);
                    loc_count += 1;
                }
            }
        } else if is_reflection {
            let x = (i % 8) * 10 + 5;
            let y = 8 * (i / 8) + 4;
            if loc_count < 40 {
                locations[loc_count] = (x, y);
                loc_count += 1;
            }
        }
    }

    // Shuffle locations (Fisher-Yates)
    for i in 0..loc_count {
        let j = game.rnd_int(i as i32, (loc_count - 1) as i32) as usize;
        locations.swap(i, j);
    }

    // Spawn flower patches
    for &(x, y) in &locations[..loc_count] {
        let flower = Entity::new(
            18,
            x as f32,
            y as f32,
            EntityKind::FlowerPatch {
                parent: Some(boss),
            },
        );
        game.entities.spawn(flower);
    }
}

/// Spawn a coin from the boss towards the target entity's current grid position.
/// Matches PICO-8 `throw_coins` inline coin spawn.
fn spawn_coin_towards(game: &mut JustOneBossGame, boss: u8, target: EntityIdx) {
    // Get target position (fall back to player)
    let target_idx = target.or(game.player);
    let (target_x, target_y) = if let Some(ti) = target_idx {
        if let Some(te) = game.entities.get(ti) {
            (10.0 * te.col() as f32 - 5.0, 8.0 * te.row() as f32 - 4.0)
        } else {
            (45.0, 20.0)
        }
    } else {
        (45.0, 20.0)
    };

    // Get boss position
    let (bx, by) = game
        .entities
        .get(boss)
        .map_or((40.0, -28.0), |e| (e.x, e.y));

    // sfx(21,1) — coin flip

    // Spawn coin entity at boss position
    let mut coin = Entity::new(
        19,
        bx + 13.0,
        by - 6.0,
        EntityKind::Coin {
            health: 3,
            occupies_tile: false,
            target_x,
            target_y,
        },
    );
    coin.hitbox_channel = 5; // coin hitbox (not active yet until CoinLand)

    if let Some(coin_idx) = game.entities.spawn(coin) {
        // Store coin in boss's coins list
        if let Some(be) = game.entities.get_mut(boss)
            && let EntityKind::MagicMirror(ref mut bd)
            | EntityKind::MagicMirrorReflection(ref mut bd) = be.kind
        {
            for slot in bd.coins.iter_mut() {
                if slot.is_none() {
                    *slot = Some(coin_idx);
                    break;
                }
            }
        }

        // Build coin promise: move to target, land, settle
        let actions = [
            Action::MoveTo {
                entity: coin_idx,
                x: target_x + 2.0,
                y: target_y,
                dur: 25,
                easing: Easing::EaseOut,
                anchors: Some([20.0, -30.0, 10.0, -60.0]),
                relative: false,
            },
            Action::Wait(2),
            Action::CoinLand { coin: coin_idx },
            Action::FreezeShake { freeze: 2, shake: 2 },
            Action::MoveTo {
                entity: coin_idx,
                x: -2.0,
                y: 0.0,
                dur: 8,
                easing: Easing::Linear,
                anchors: Some([0.0, -4.0, 0.0, -4.0]),
                relative: true,
            },
            Action::CoinActivate { coin: coin_idx },
        ];
        game.entity_promise_sequence(coin_idx, &actions);
    }
}

// ── Tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatch_noop() {
        let mut g = JustOneBossGame::new(1);
        let result = dispatch_action(&mut g, Action::Noop);
        assert!(matches!(result, ActionResult::Done));
    }

    #[test]
    fn dispatch_wait() {
        let mut g = JustOneBossGame::new(1);
        let result = dispatch_action(&mut g, Action::Wait(5));
        assert!(matches!(result, ActionResult::Wait(5)));
    }

    #[test]
    fn dispatch_set_expression() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        let result = dispatch_action(
            &mut g,
            Action::SetExpression {
                entity: boss_idx,
                expr: 8,
            },
        );
        assert!(matches!(result, ActionResult::Done));
        let bd = bd_ref(g.entities.get(boss_idx).unwrap()).unwrap();
        assert_eq!(bd.expression, 8);
    }

    #[test]
    fn dispatch_set_pose() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        let (lh, _) = boss_hand_indices(&g, boss_idx);
        let lhi = lh.unwrap();
        dispatch_action(
            &mut g,
            Action::SetPose {
                entity: lhi,
                pose: 6,
            },
        );
        if let EntityKind::MagicMirrorHand { pose, .. } =
            &g.entities.get(lhi).unwrap().kind
        {
            assert_eq!(*pose, 6);
        } else {
            panic!("wrong kind");
        }
    }

    #[test]
    fn dispatch_move_to() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        let result = dispatch_action(
            &mut g,
            Action::MoveTo {
                entity: boss_idx,
                x: 50.0,
                y: -10.0,
                dur: 15,
                easing: Easing::EaseIn,
                anchors: None,
                relative: false,
            },
        );
        assert!(matches!(result, ActionResult::Wait(14)));
        assert!(g.entities.get(boss_idx).unwrap().movement.is_some());
    }

    #[test]
    fn dispatch_poof() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        let count_before = g.entities.count();
        let result = dispatch_action(
            &mut g,
            Action::Poof {
                entity: boss_idx,
                dx: 0.0,
                dy: 0.0,
            },
        );
        assert!(matches!(result, ActionResult::Wait(12)));
        assert_eq!(g.entities.count(), count_before + 1); // poof spawned
    }

    #[test]
    fn dispatch_set_top_hat() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        dispatch_action(
            &mut g,
            Action::SetTopHat {
                boss: boss_idx,
                wearing: true,
            },
        );
        let bd = bd_ref(g.entities.get(boss_idx).unwrap()).unwrap();
        assert!(bd.is_wearing_top_hat);
    }

    #[test]
    fn dispatch_set_wand() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        let (lh, _) = boss_hand_indices(&g, boss_idx);
        let lhi = lh.unwrap();
        dispatch_action(
            &mut g,
            Action::SetWand {
                hand: lhi,
                holding: true,
            },
        );
        if let EntityKind::MagicMirrorHand {
            is_holding_wand, ..
        } = &g.entities.get(lhi).unwrap().kind
        {
            assert!(*is_holding_wand);
        }
    }

    #[test]
    fn dispatch_die() {
        let mut g = JustOneBossGame::new(1);
        let e = Entity::new(17, 10.0, 10.0, EntityKind::PlayingCard { sprite: 0 });
        let idx = g.entities.spawn(e).unwrap();
        dispatch_action(&mut g, Action::Die { entity: idx });
        assert!(g.entities.get(idx).unwrap().finished);
    }

    #[test]
    fn dispatch_freeze_shake() {
        let mut g = JustOneBossGame::new(1);
        dispatch_action(&mut g, Action::FreezeShake { freeze: 3, shake: 5 });
        assert_eq!(g.freeze_frames, 3);
        assert_eq!(g.screen_shake_frames, 5);
    }

    #[test]
    fn dispatch_spawn_playing_card() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        let (_, rh) = boss_hand_indices(&g, boss_idx);
        let rhi = rh.unwrap();
        // Make hand visible first
        if let Some(he) = g.entities.get_mut(rhi) {
            if let EntityKind::MagicMirrorHand { visible, .. } = &mut he.kind {
                *visible = true;
            }
        }
        let count_before = g.entities.count();
        dispatch_action(&mut g, Action::SpawnPlayingCard { hand: rhi });
        assert_eq!(g.entities.count(), count_before + 1);
    }

    #[test]
    fn dispatch_appear_hand() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        let (lh, _) = boss_hand_indices(&g, boss_idx);
        let lhi = lh.unwrap();
        dispatch_action(
            &mut g,
            Action::EntityMethod {
                entity: lhi,
                method: EntityMethod::Appear,
            },
        );
        if let EntityKind::MagicMirrorHand { visible, .. } =
            &g.entities.get(lhi).unwrap().kind
        {
            assert!(*visible);
        }
    }

    #[test]
    fn dispatch_appear_boss() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        // Disappear first
        if let Some(bd) = bd_mut(g.entities.get_mut(boss_idx).unwrap()) {
            bd.really_visible = false;
        }
        dispatch_action(
            &mut g,
            Action::EntityMethod {
                entity: boss_idx,
                method: EntityMethod::Appear,
            },
        );
        let bd = bd_ref(g.entities.get(boss_idx).unwrap()).unwrap();
        assert!(bd.really_visible);
    }

    #[test]
    fn build_hand_pound_creates_sequence() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        let (lh, _) = boss_hand_indices(&g, boss_idx);
        let lhi = lh.unwrap();
        let dur = build_hand_pound(&mut g, lhi);
        assert!(dur > 0);
        assert!(g.promises.count() > 0);
    }

    #[test]
    fn build_hand_throw_cards_creates_sequence() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        let (_, rh) = boss_hand_indices(&g, boss_idx);
        let rhi = rh.unwrap();
        let dur = build_hand_throw_cards(&mut g, rhi);
        assert!(dur > 0);
        assert!(g.promises.count() > 0);
    }

    #[test]
    fn build_hand_flourish_creates_sequence() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        let (lh, _) = boss_hand_indices(&g, boss_idx);
        let lhi = lh.unwrap();
        let dur = build_hand_flourish_wand(&mut g, lhi);
        assert_eq!(dur, 12);
        assert!(g.promises.count() > 0);
    }

    #[test]
    fn build_hand_move_to_temple_creates_sequence() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        let (lh, _) = boss_hand_indices(&g, boss_idx);
        let lhi = lh.unwrap();
        let dur = build_hand_move_to_temple(&mut g, lhi);
        assert_eq!(dur, 20);
    }

    #[test]
    fn build_boss_reel_creates_sequence() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        build_boss_reel(&mut g, boss_idx, 3);
        assert!(g.promises.count() > 0);
    }

    #[test]
    fn decide_next_action_builds_sequence() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        g.boss_phase = 1;
        build_boss_decide_next_action(&mut g, boss_idx);
        assert!(g.promises.count() > 0);
    }

    #[test]
    fn boss_intro_builds_sequence() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        build_boss_intro(&mut g, boss_idx);
        assert!(g.promises.count() > 0);
    }

    #[test]
    fn boss_throw_hat_builds_sequence() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        build_boss_throw_hat(&mut g, boss_idx);
        assert!(g.promises.count() > 0);
    }

    #[test]
    fn boss_shoot_lasers_builds_sequence() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        build_boss_shoot_lasers(&mut g, boss_idx, false);
        assert!(g.promises.count() > 0);
    }

    #[test]
    fn boss_conjure_flowers_builds_sequence() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        build_boss_conjure_flowers(&mut g, boss_idx, 0);
        assert!(g.promises.count() > 0);
    }

    #[test]
    fn boss_cast_reflection_builds_sequence() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        build_boss_cast_reflection(&mut g, boss_idx, false);
        assert!(g.promises.count() > 0);
    }

    #[test]
    fn boss_reflection_reform_builds_sequence() {
        let mut g = JustOneBossGame::new(1);
        g.spawn_boss();
        let refl_idx = g.spawn_boss_reflection().unwrap();
        build_boss_reflection_reform(&mut g, refl_idx);
        assert!(g.promises.count() > 0);
    }

    #[test]
    fn dispatch_start_battle() {
        let mut g = JustOneBossGame::new(1);
        g.scene_frame = 100;
        g.spawn_player();
        g.spawn_player_health();
        dispatch_action(&mut g, Action::StartBattle);
        assert_eq!(g.scene_frame, 0);
        if let Some(phi) = g.player_health {
            if let EntityKind::PlayerHealth { visible, .. } =
                &g.entities.get(phi).unwrap().kind
            {
                assert!(*visible);
            }
        }
    }

    #[test]
    fn dispatch_set_cracked() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        dispatch_action(
            &mut g,
            Action::SetCracked {
                boss: boss_idx,
                cracked: true,
            },
        );
        let bd = bd_ref(g.entities.get(boss_idx).unwrap()).unwrap();
        assert!(bd.is_cracked);
    }
}
