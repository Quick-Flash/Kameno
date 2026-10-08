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

use super::JustOneBossGame;
use super::boss::{bd_mut, bd_ref, boss_hand_indices};
use super::entity::{Easing, Entity, EntityIdx, EntityKind, ScreenData};
use super::promise::{Action, ActionResult, EntityMethod, PromiseIdx, ReflectionAttack};
use supren_no_panic::no_panic;

// ── Action Dispatch ─────────────────────────────────────────────────────

/// Execute a pending promise action. Called from the update loop for each
/// promise that has started but not yet been given a result.
///
/// Returns the ActionResult to feed back into the promise pool.
#[no_panic]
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

        Action::AddBossHealth => {
            // Source gates the whole gain step on `boss_health.health<60` —
            // once at 60, landing tile particles are a complete no-op.
            let mut old_health = 60;
            let mut new_health = 60;
            if let Some(idx) = game.boss_health
                && let Some(e) = game.entities.get_mut(idx)
                && let EntityKind::BossHealth {
                    health,
                    visible,
                    rainbow_frames,
                    ..
                } = &mut e.kind
                && *health < 60
            {
                old_health = *health;
                *health = (*health + 1).min(60);
                new_health = *health;
                *visible = true;
                *rainbow_frames = 15;
            }
            if old_health < new_health {
                game.pending_sfx = Some(10);
                handle_boss_health_milestone(game, new_health);
            }
            ActionResult::Done
        }

        Action::AdvanceBossPhase => {
            game.scene_frame = 0;
            game.boss_phase += 1;
            if let Some(idx) = game.player_health
                && let Some(e) = game.entities.get_mut(idx)
                && let EntityKind::PlayerHealth { visible, .. } = &mut e.kind
            {
                *visible = true;
            }
            ActionResult::Done
        }

        Action::SpawnGameEntities { phase } => {
            game.spawn_game_entities(phase);
            ActionResult::Done
        }

        Action::SetCurtainAnim { entity, anim } => {
            if let Some(e) = game.entities.get_mut(entity)
                && let EntityKind::Curtains {
                    anim: ref mut a, ..
                } = e.kind
            {
                use super::entity::CurtainAnim;
                *a = match anim {
                    1 => CurtainAnim::Open,
                    2 => CurtainAnim::Close,
                    _ => CurtainAnim::None,
                };
            }
            ActionResult::Done
        }

        Action::Poof { entity, dx, dy } => {
            if let Some(e) = game.entities.get(entity) {
                let x = e.x;
                let y = e.y;
                game.spawn_poof(x + dx, y + dy, 0.0, 0.0);
                game.pending_sfx = Some(11);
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
            if let Some(he) = game.entities.get(hand)
                && let EntityKind::MagicMirrorHand { dir, .. } = &he.kind
            {
                let d = *dir;
                let hx = he.x;
                let hy = he.y;
                let card_x = hx - 7.0 * d as f32;
                let vx = -1.5 * d as f32;
                let is_red = game.rnd(1.0) < 0.5;
                let sprite = if is_red { 1 } else { 0 };
                let mut card = Entity::new(17, card_x, hy, EntityKind::PlayingCard { sprite });
                card.vx = vx;
                card.is_boss_generated = true;
                card.hitbox_channel = 1; // hits player
                game.entities.spawn(card);
                game.pending_sfx = Some(13);
            }
            ActionResult::Done
        }

        Action::SetBouquet { hand, holding } => {
            if let Some(e) = game.entities.get_mut(hand)
                && let EntityKind::MagicMirrorHand {
                    is_holding_bouquet, ..
                } = &mut e.kind
            {
                *is_holding_bouquet = holding;
            }
            if holding {
                game.pending_sfx = Some(16);
            }
            ActionResult::Done
        }

        Action::SetWand { hand, holding } => {
            if let Some(e) = game.entities.get_mut(hand)
                && let EntityKind::MagicMirrorHand {
                    is_holding_wand, ..
                } = &mut e.kind
            {
                *is_holding_wand = holding;
            }
            ActionResult::Done
        }

        Action::SetTopHat { boss, wearing } => {
            if let Some(e) = game.entities.get_mut(boss)
                && let Some(bd) = bd_mut(e)
            {
                bd.is_wearing_top_hat = wearing;
            }
            ActionResult::Done
        }

        Action::SetCracked { boss, cracked } => {
            if let Some(e) = game.entities.get_mut(boss)
                && let Some(bd) = bd_mut(e)
            {
                bd.is_cracked = cracked;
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
                    EntityKind::SpinningTopHat { parent: Some(boss) },
                );
                hat.is_boss_generated = true;
                game.entities.spawn(hat);
                game.pending_sfx = Some(26);
            }
            ActionResult::Done
        }

        Action::SpawnMagicTile { frames } => {
            game.spawn_magic_tile(frames);
            ActionResult::Done
        }

        Action::StartBattle => {
            game.scene_frame = 0;
            if let Some(phi) = game.player_health
                && let Some(e) = game.entities.get_mut(phi)
                && let EntityKind::PlayerHealth { visible, .. } = &mut e.kind
            {
                *visible = true;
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
                e.occupies_tile = true;
                e.hitbox_channel = 5; // player + coin channels
            }
            game.freeze_and_shake_screen(2, 2);
            game.pending_sfx = Some(22);

            // Hard mode: spawn coin_slam in 4 cardinal directions
            if game.hard_mode {
                // dir, dx, dy: left(-1,0), right(1,0), up(0,-1), down(0,1)
                const DIRS: [(i32, f32, f32); 4] =
                    [(0, -1.0, 0.0), (1, 1.0, 0.0), (2, 0.0, -1.0), (3, 0.0, 1.0)];
                for &(dir, dx, dy) in &DIRS {
                    let sx = (tx + 10.0 * dx).clamp(5.0, 75.0);
                    let sy = (ty + 8.0 * dy).clamp(4.0, 36.0);
                    game.entities
                        .spawn(Entity::new(20, sx, sy, EntityKind::CoinSlam { dir }));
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

        Action::Music { track } => {
            game.pending_music = Some(track as i16);
            ActionResult::Done
        }

        Action::SpawnPlayerReflection => {
            game.spawn_player_reflection();
            game.pending_sfx = Some(30);
            ActionResult::Done
        }

        Action::SpawnBossReflection => {
            game.spawn_boss_reflection();
            game.pending_sfx = Some(30);
            // Move main boss home_x += 20 for phase 3
            if let Some(bi) = game.boss
                && let Some(e) = game.entities.get_mut(bi)
                && let Some(bd) = bd_mut(e)
            {
                bd.home_x += 20.0;
            }
            ActionResult::Done
        }

        Action::FreezeShake { freeze, shake } => {
            game.freeze_and_shake_screen(freeze, shake);
            ActionResult::Done
        }

        Action::SpawnMirrorLaser {
            boss,
            long_duration,
        } => {
            game.pending_sfx = Some(if long_duration { 7 } else { 14 });
            let (bx, by) = game.entities.get(boss).map_or((40.0, 0.0), |e| (e.x, e.y));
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
            }
            // Non-long lasers keep Entity::new's flag-derived default (16 frames),
            // matching source: only the long-duration case overrides frames_to_death.
            game.entities.spawn(laser);
            ActionResult::Done
        }

        Action::BeginLaserPass {
            boss,
            sweep,
            reflection_count,
        } => {
            let max_offset = ternary_hard_mode(game, 3, 6);
            let offset = game.rnd_int(2, max_offset);
            let column = if let Some(entity) = game.entities.get_mut(boss) {
                if let Some(data) = bd_mut(entity) {
                    data.laser_column = (data.laser_column + offset) % 8;
                    data.laser_column
                } else {
                    return ActionResult::Done;
                }
            } else {
                return ActionResult::Done;
            };
            let child = game.entity_promise_sequence(
                boss,
                &[
                    Action::MoveTo {
                        entity: boss,
                        x: 10.0 * column as f32 + 5.0,
                        y: -20.0,
                        dur: ternary_hard_mode(game, 10, 15),
                        easing: Easing::EaseIn,
                        anchors: Some([0.0, -10.0, 0.0, -10.0]),
                        relative: false,
                    },
                    Action::Wait(1),
                    Action::ApplyLaserSweep { boss, sweep },
                    Action::EntityMethod {
                        entity: boss,
                        method: EntityMethod::ShootLaser {
                            long_duration: false,
                        },
                    },
                    Action::SpawnLaserReflectionVolley {
                        shots: reflection_count,
                    },
                ],
            );
            child.map_or(ActionResult::Done, ActionResult::Chain)
        }

        Action::ApplyLaserSweep { boss, sweep } => {
            if !sweep {
                return ActionResult::Done;
            }
            let current_column = game
                .entities
                .get(boss)
                .and_then(bd_ref)
                .map_or(0, |data| data.laser_column);
            let direction = if current_column > 5 || (current_column > 1 && game.rnd(1.0) < 0.5) {
                -2
            } else {
                2
            };
            if let Some(entity) = game.entities.get_mut(boss) {
                if let Some(data) = bd_mut(entity) {
                    data.laser_column += direction;
                }
                entity.start_move_relative(10.0 * direction as f32, 0.0, 40, Easing::Linear, None);
            }
            ActionResult::Done
        }

        Action::SpawnLaserReflectionVolley { shots } => {
            if !game.hard_mode || game.boss_phase <= 1 || shots <= 0 {
                return ActionResult::Done;
            }
            let persistent_reflection = game.boss_reflection;
            if let Some(reflection) = game.spawn_boss_reflection() {
                let mut actions = [Action::Noop; 7];
                let mut count = 0;
                // 2 slots per shot plus 1 trailing Die — cap at the
                // buffer's real capacity. Every caller today passes at
                // most 2, but an unclamped `shots` here would write past
                // `actions` (index-out-of-bounds panic, crashing the whole
                // device under panic = "immediate-abort") the moment a
                // future pattern tweak raised it to 4+.
                let shots = shots.min((actions.len() as i32 - 1) / 2);
                for _ in 0..shots {
                    actions[count] = Action::Wait(10);
                    count += 1;
                    actions[count] = Action::EntityMethod {
                        entity: reflection,
                        method: EntityMethod::ShootLaser {
                            long_duration: false,
                        },
                    };
                    count += 1;
                }
                actions[count] = Action::Die { entity: reflection };
                count += 1;
                game.entity_promise_sequence(reflection, &actions[..count]);
            }
            game.boss_reflection = persistent_reflection;
            ActionResult::Done
        }

        Action::SpawnFlowerPatches { boss, post_wait } => {
            // Source stages one flower spawn per frame before the post-wait
            // begins; matched here as an equivalent total delay rather than
            // literally spawning one per frame (would cost 2 promise slots
            // per flower — up to ~80 for a single cast — out of a 128-slot
            // pool shared with every other in-flight attack).
            let loc_count = spawn_flower_patches(game, boss);
            if loc_count > 0 {
                game.pending_sfx = Some(15);
            }
            ActionResult::Wait(loc_count + post_wait)
        }

        Action::SpawnCoin { boss, target } => {
            spawn_coin_towards(game, boss, target);
            ActionResult::Done
        }

        Action::BloomFlowers { boss } => {
            game.pending_sfx = Some(16);
            // Collect indices of all flower patches owned by this boss
            let mut flower_indices = [0u8; 40];
            let mut count = 0;
            for (i, e) in game.entities.iter_render_order() {
                if let EntityKind::FlowerPatch { parent: Some(p) } = e.kind
                    && p == boss
                    && let Some(slot) = flower_indices.get_mut(count)
                {
                    *slot = i;
                    count += 1;
                }
            }
            for &idx in flower_indices.iter().take(count) {
                super::supporting_entities::flower_bloom(game, idx);
            }
            ActionResult::Done
        }

        Action::RestartBossDecision { boss } => {
            build_boss_decide_next_action(game, boss);
            ActionResult::Done
        }

        Action::SpawnFlowerAttackReflection => {
            game.spawn_reflection_sequence(
                None,
                &[
                    Action::EntityMethod {
                        entity: 0,
                        method: EntityMethod::ConjureFlowers { extra_delay: 40 },
                    },
                    Action::Die { entity: 0 },
                ],
            );
            ActionResult::Done
        }

        Action::SpawnCardAttackReflection => {
            game.spawn_reflection_sequence(
                Some(20.0),
                &[
                    Action::EntityMethod {
                        entity: 0,
                        method: EntityMethod::ThrowCards,
                    },
                    Action::Wait(13),
                    Action::Die { entity: 0 },
                ],
            );
            ActionResult::Done
        }

        Action::SpawnHatAttackReflection { dx } => {
            game.spawn_reflection_sequence(
                Some(dx),
                &[
                    Action::Wait(10),
                    Action::EntityMethod {
                        entity: 0,
                        method: EntityMethod::ThrowHat,
                    },
                    Action::Wait(30),
                    Action::Die { entity: 0 },
                ],
            );
            ActionResult::Done
        }

        Action::SpawnHardHatReflection {
            dx,
            initial_wait,
            post_wait,
        } => {
            game.spawn_reflection_sequence(
                Some(dx),
                &[
                    Action::Wait(initial_wait),
                    Action::EntityMethod {
                        entity: 0,
                        method: EntityMethod::ThrowHat,
                    },
                    Action::Wait(post_wait),
                    Action::EntityMethod {
                        entity: 0,
                        method: EntityMethod::Reform,
                    },
                ],
            );
            ActionResult::Done
        }

        Action::SpawnHardLaserWave {
            boss,
            long_duration,
        } => {
            let mut column = game.rnd_int(0, 7);
            for _ in 0..3 {
                column = (column + 2) % 8;
                game.spawn_reflection_sequence(
                    Some((10 * column - 35) as f32),
                    &[
                        Action::Wait(7),
                        Action::EntityMethod {
                            entity: 0,
                            method: EntityMethod::ShootLaser { long_duration },
                        },
                        Action::EntityMethod {
                            entity: 0,
                            method: EntityMethod::Reform,
                        },
                    ],
                );
            }
            if long_duration {
                let child = game.entity_promise_sequence(
                    boss,
                    &[
                        Action::Wait(40),
                        Action::SpawnHardCardReflection,
                        Action::Wait(177),
                    ],
                );
                match child {
                    Some(child) => ActionResult::Chain(child),
                    None => ActionResult::Done,
                }
            } else {
                ActionResult::Wait(66)
            }
        }

        Action::SpawnHardCardReflection => {
            game.spawn_reflection_sequence(
                Some(-50.0),
                &[
                    Action::SetExpression { entity: 0, expr: 1 },
                    Action::EntityMethod {
                        entity: 0,
                        method: EntityMethod::Appear,
                    },
                    Action::Wait(25),
                    Action::EntityMethod {
                        entity: 0,
                        method: EntityMethod::ThrowCards,
                    },
                    Action::Wait(60),
                    Action::EntityMethod {
                        entity: 0,
                        method: EntityMethod::Reform,
                    },
                ],
            );
            ActionResult::Done
        }

        Action::QueuePhaseZeroTap { boss } => {
            if let (Some(boss_entity), (Some(left), _)) =
                (game.entities.get(boss), boss_hand_indices(game, boss))
            {
                let (boss_x, boss_y) = (boss_entity.x, boss_entity.y);
                let (left_x, left_y, dir) =
                    game.entities.get(left).map_or((0.0, 0.0, -1.0), |hand| {
                        let dir = match hand.kind {
                            EntityKind::MagicMirrorHand { dir, .. } => dir as f32,
                            _ => -1.0,
                        };
                        (hand.x, hand.y, dir)
                    });
                game.entity_promise_sequence(
                    left,
                    &[
                        Action::Wait(9),
                        Action::SetPose {
                            entity: left,
                            pose: 5,
                        },
                        Action::Wait(4),
                        Action::SetPose {
                            entity: left,
                            pose: 4,
                        },
                    ],
                );
                game.entity_promise_sequence(
                    left,
                    &[
                        Action::MoveTo {
                            entity: left,
                            x: boss_x + 5.0 * dir,
                            y: boss_y - 3.0,
                            dur: 10,
                            easing: Easing::EaseOut,
                            anchors: Some([0.0, -10.0, 10.0 * dir, -2.0]),
                            relative: false,
                        },
                        Action::Wait(2),
                        Action::MoveTo {
                            entity: left,
                            x: left_x,
                            y: left_y,
                            dur: 10,
                            easing: Easing::EaseIn,
                            anchors: Some([10.0 * dir, -2.0, 0.0, -10.0]),
                            relative: false,
                        },
                    ],
                );
            }
            ActionResult::Done
        }

        Action::QueueBouquetHide { boss } => {
            game.pending_sfx = Some(28);
            if let (Some(left), _) = boss_hand_indices(game, boss) {
                game.entity_promise_sequence(
                    left,
                    &[
                        Action::Wait(10),
                        Action::SetPose {
                            entity: left,
                            pose: 3,
                        },
                        Action::SetBouquet {
                            hand: left,
                            holding: false,
                        },
                        Action::MoveTo {
                            entity: left,
                            x: -22.0,
                            y: 6.0,
                            dur: 20,
                            easing: Easing::EaseIn,
                            anchors: None,
                            relative: true,
                        },
                    ],
                );
            }
            ActionResult::Done
        }

        Action::SpawnPhaseOneReflections => {
            game.pending_sfx = Some(31);
            use crate::pico8::math::{p8_cos, p8_sin};

            let persistent_reflection = game.boss_reflection;
            for i in 1..=5 {
                if let Some(reflection) = game.spawn_boss_reflection() {
                    let start = i as f32 / 5.0;
                    let end = (i + 1) as f32 / 5.0;
                    game.entity_promise_sequence(
                        reflection,
                        &[
                            Action::MoveTo {
                                entity: reflection,
                                x: 0.0,
                                y: 0.0,
                                dur: 40,
                                easing: Easing::Linear,
                                anchors: Some([
                                    40.0 * p8_cos(start),
                                    40.0 * p8_sin(start),
                                    40.0 * p8_cos(end),
                                    40.0 * p8_sin(end),
                                ]),
                                relative: true,
                            },
                            Action::Wait(2),
                            Action::Die { entity: reflection },
                        ],
                    );
                }
            }
            game.boss_reflection = persistent_reflection;
            ActionResult::Done
        }

        Action::ReadyBossReflection => {
            if let Some(reflection) = game.boss_reflection {
                let wait = super::boss::boss_return_to_ready_position(game, reflection, None);
                ActionResult::Wait(wait)
            } else {
                ActionResult::Done
            }
        }

        Action::QueueRightWandFlourish { boss } => {
            if let (_, Some(right)) = boss_hand_indices(game, boss) {
                game.entity_promise_sequence(
                    right,
                    &[
                        Action::SetPose {
                            entity: right,
                            pose: 1,
                        },
                        Action::SetWand {
                            hand: right,
                            holding: true,
                        },
                        Action::Poof {
                            entity: right,
                            dx: -10.0,
                            dy: 0.0,
                        },
                        Action::Wait(30),
                        Action::EntityMethod {
                            entity: right,
                            method: EntityMethod::FlourishWand,
                        },
                    ],
                );
            }
            ActionResult::Done
        }

        Action::QueueBossReflectionAttack { attack } => {
            queue_boss_reflection_attack(game, attack);
            ActionResult::Done
        }

        Action::EntityMethod { entity, method } => dispatch_entity_method(game, entity, method),
    }
}

#[no_panic]
fn queue_boss_reflection_attack(game: &mut JustOneBossGame, attack: ReflectionAttack) {
    let reflection = match game.boss_reflection {
        Some(reflection) => reflection,
        None => return,
    };
    let ready = Action::EntityMethod {
        entity: reflection,
        method: EntityMethod::ReturnToReadyPosition { expression: 1 },
    };
    match attack {
        ReflectionAttack::Flowers => {
            game.entity_promise_sequence(
                reflection,
                &[
                    Action::Wait(75),
                    Action::EntityMethod {
                        entity: reflection,
                        method: EntityMethod::ConjureFlowers { extra_delay: 0 },
                    },
                    ready,
                ],
            );
        }
        ReflectionAttack::Cards => {
            game.entity_promise_sequence(
                reflection,
                &[
                    Action::Wait(84),
                    Action::EntityMethod {
                        entity: reflection,
                        method: EntityMethod::ThrowCards,
                    },
                    Action::Wait(20),
                    ready,
                ],
            );
        }
        ReflectionAttack::Lasers => {
            game.entity_promise_sequence(
                reflection,
                &[
                    Action::Wait(30),
                    Action::EntityMethod {
                        entity: reflection,
                        method: EntityMethod::ShootLasers { sweep: false },
                    },
                    ready,
                ],
            );
        }
        ReflectionAttack::Coins => {
            game.entity_promise_sequence(
                reflection,
                &[
                    Action::EntityMethod {
                        entity: reflection,
                        method: EntityMethod::DespawnCoins,
                    },
                    Action::Wait(17),
                    Action::EntityMethod {
                        entity: reflection,
                        method: EntityMethod::ThrowCoins {
                            target_entity: game.player_reflection,
                            num_coins: 3,
                        },
                    },
                    ready,
                ],
            );
        }
    }
}

#[no_panic]
fn handle_boss_health_milestone(game: &mut JustOneBossGame, health: i32) {
    if game.boss_phase == 0 {
        match health {
            25 => {
                game.spawn_boss();
            }
            37 => {
                if let Some(idx) = game.boss
                    && let Some(e) = game.entities.get_mut(idx)
                    && let EntityKind::MagicMirror(data) = &mut e.kind
                {
                    data.visible = true;
                }
            }
            60 => {
                if let Some(boss) = game.boss {
                    build_boss_intro(game, boss);
                }
            }
            _ => {}
        }
        return;
    }

    if health < 60 {
        return;
    }

    if game.boss_phase >= 5 {
        if let Some(idx) = game.boss_health
            && let Some(e) = game.entities.get_mut(idx)
            && let EntityKind::BossHealth { health, .. } = &mut e.kind
        {
            *health = 0;
        }
    } else if game.boss_phase == 4 {
        finish_boss_fight(game);
    } else if let Some(boss) = game.boss {
        super::boss::boss_cancel_everything(game, boss);
        game.promises.cleanup();
        let actions = [
            Action::EntityMethod {
                entity: boss,
                method: EntityMethod::Appear,
            },
            Action::EntityMethod {
                entity: boss,
                method: EntityMethod::Reel { times: 10 },
            },
            Action::Wait(30),
            Action::SetExpression {
                entity: boss,
                expr: 1,
            },
            Action::Wait(20),
            Action::EntityMethod {
                entity: boss,
                method: EntityMethod::PhaseChange,
            },
            Action::SpawnMagicTile { frames: 100 },
            Action::AdvanceBossPhase,
            Action::EntityMethod {
                entity: boss,
                method: EntityMethod::DecideNextAction,
            },
        ];
        game.entity_promise_sequence(boss, &actions);
    }
}

#[no_panic]
fn finish_boss_fight(game: &mut JustOneBossGame) {
    if let Some(boss) = game.boss {
        super::boss::boss_cancel_everything(game, boss);
        game.promises.cleanup();
    }
    game.boss_phase = 5;
    game.score += (380 - game.timer_seconds).max(0);
    game.is_paused = true;
    game.freeze_frames = 0;
    game.screen_shake_frames = 0;
    super::game_flow::curtain_set_anim(game, super::entity::CurtainAnim::Close);

    for i in 1..=10 {
        game.spawn_magic_tile(20 + 13 * i);
    }

    let victory = Entity::new(
        8,
        63.0,
        0.0,
        EntityKind::VictoryScreen(ScreenData {
            is_active: false,
            frames_until_active: 215,
        }),
    );
    game.entities.spawn(victory);
}

/// Dispatch an EntityMethod. Most of these build promise sequences.
#[no_panic]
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
                .map(|e| {
                    matches!(
                        e.kind,
                        EntityKind::MagicMirror(_) | EntityKind::MagicMirrorReflection(_)
                    )
                })
                .unwrap_or(false);
            if is_boss {
                super::boss::boss_appear(game, entity);
                ActionResult::Done
            } else {
                let wait = super::boss::hand_appear(game, entity);
                if wait > 0 {
                    ActionResult::Wait(wait)
                } else {
                    ActionResult::Done
                }
            }
        }

        EntityMethod::Disappear => {
            let is_boss = game
                .entities
                .get(entity)
                .map(|e| {
                    matches!(
                        e.kind,
                        EntityKind::MagicMirror(_) | EntityKind::MagicMirrorReflection(_)
                    )
                })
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
            let dur = super::boss::boss_return_to_ready_position(game, entity, Some(expression));
            ActionResult::Wait(dur)
        }

        EntityMethod::DespawnCoins => {
            let wait = super::boss::boss_despawn_coins(game, entity);
            ActionResult::Wait(wait)
        }

        EntityMethod::Pound => {
            game.pending_sfx = Some(12);
            let child = if matches!(
                game.entities.get(entity).map(|e| e.kind),
                Some(EntityKind::MagicMirror(_) | EntityKind::MagicMirrorReflection(_))
            ) {
                let (left, right) = boss_hand_indices(game, entity);
                if let Some(hand) = left {
                    build_hand_pound(game, hand);
                }
                right.and_then(|hand| build_hand_pound(game, hand))
            } else {
                build_hand_pound(game, entity)
            };
            child.map_or(ActionResult::Done, ActionResult::Chain)
        }

        EntityMethod::ThrowCards => {
            let child = if matches!(
                game.entities.get(entity).map(|e| e.kind),
                Some(EntityKind::MagicMirror(_) | EntityKind::MagicMirrorReflection(_))
            ) {
                let (left, right) = boss_hand_indices(game, entity);
                if let Some(hand) = left {
                    build_hand_throw_cards(game, hand);
                }
                right.and_then(|hand| build_hand_throw_cards(game, hand))
            } else {
                build_hand_throw_cards(game, entity)
            };
            child.map_or(ActionResult::Done, ActionResult::Chain)
        }

        EntityMethod::FlourishWand => {
            game.pending_sfx = Some(23);
            build_hand_flourish_wand(game, entity).map_or(ActionResult::Done, ActionResult::Chain)
        }

        EntityMethod::MoveToTemple => {
            build_hand_move_to_temple(game, entity).map_or(ActionResult::Done, ActionResult::Chain)
        }

        EntityMethod::ThrowHat => {
            build_boss_throw_hat(game, entity).map_or(ActionResult::Done, ActionResult::Chain)
        }

        EntityMethod::ThrowCoins {
            target_entity,
            num_coins,
        } => build_boss_throw_coins(game, entity, target_entity, num_coins)
            .map_or(ActionResult::Done, ActionResult::Chain),

        EntityMethod::ShootLasers { sweep } => build_boss_shoot_lasers(game, entity, sweep)
            .map_or(ActionResult::Done, ActionResult::Chain),

        EntityMethod::ShootLaser { long_duration } => {
            build_shoot_laser(game, entity, long_duration)
                .map_or(ActionResult::Done, ActionResult::Chain)
        }

        EntityMethod::ConjureFlowers { extra_delay } => {
            build_boss_conjure_flowers(game, entity, extra_delay)
                .map_or(ActionResult::Done, ActionResult::Chain)
        }

        EntityMethod::CastReflection { upgraded } => {
            build_boss_cast_reflection(game, entity, upgraded)
                .map_or(ActionResult::Done, ActionResult::Chain)
        }

        EntityMethod::Reel { times } => {
            build_boss_reel(game, entity, times).map_or(ActionResult::Done, ActionResult::Chain)
        }

        EntityMethod::PhaseChange => {
            build_boss_phase_change(game, entity).map_or(ActionResult::Done, ActionResult::Chain)
        }

        EntityMethod::DecideNextAction => {
            build_boss_decide_next_action(game, entity);
            ActionResult::Done
        }

        EntityMethod::Intro => {
            build_boss_intro(game, entity).map_or(ActionResult::Done, ActionResult::Chain)
        }

        EntityMethod::CheckForActivation => {
            // Screen activation is handled in update_screen() during the entity update loop.
            ActionResult::Done
        }

        EntityMethod::Reform => build_boss_reflection_reform(game, entity)
            .map_or(ActionResult::Done, ActionResult::Chain),
    }
}

// ── Helper: ternary for hard mode ───────────────────────────────────────

#[no_panic]
fn ternary_hard_mode<T>(game: &JustOneBossGame, hard_val: T, normal_val: T) -> T {
    if game.hard_mode { hard_val } else { normal_val }
}

// ── Hand patterns ───────────────────────────────────────────────────────

/// Hand: pound the mirror.
/// Matches PICO-8 `hand:pound()`.
#[no_panic]
fn build_hand_pound(game: &mut JustOneBossGame, hand: u8) -> PromiseIdx {
    // Get mirror ref and hand dir
    let e = game.entities.get(hand)?;
    let (mirror_idx, dir) = match &e.kind {
        EntityKind::MagicMirrorHand { mirror, dir, .. } => (*mirror, *dir),
        _ => return None,
    };

    let me = game.entities.get(mirror_idx?)?;
    let (mx, my) = (me.x, me.y);

    let d = 20.0 * dir as f32;

    // promise_sequence: set_pose(2), move(mx+4*dir, my+20, 15, ease_out, {d,0,d,0}),
    //                   sfx + freeze_shake, 1
    let actions = [
        Action::SetPose {
            entity: hand,
            pose: 2,
        },
        Action::MoveTo {
            entity: hand,
            x: mx + 4.0 * dir as f32,
            y: my + 20.0,
            dur: 15,
            easing: Easing::EaseOut,
            anchors: Some([d, 0.0, d, 0.0]),
            relative: false,
        },
        Action::FreezeShake {
            freeze: 0,
            shake: 2,
        },
        Action::Wait(1),
    ];
    game.entity_promise_sequence(hand, &actions)
}

/// Hand: throw cards across rows.
/// Matches PICO-8 `hand:throw_cards()`.
#[no_panic]
fn build_hand_throw_cards(game: &mut JustOneBossGame, hand: u8) -> PromiseIdx {
    let e = game.entities.get(hand)?;
    let (is_right_hand, is_reflection, dir) = match &e.kind {
        EntityKind::MagicMirrorHand {
            is_right_hand,
            is_reflection,
            dir,
            ..
        } => (*is_right_hand, *is_reflection, *dir),
        _ => return None,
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
    actions_buf[action_count] = Action::SetIdle {
        entity: hand,
        idle: false,
    };
    action_count += 1;

    // For each row
    let start_r: i32 = if is_first { 0 } else { 1 };
    let mut r = start_r;
    while r <= 4 {
        let row_y = 8.0 * (r % 5) as f32 + 4.0;
        let df = dir as f32;

        // set_pose(3)
        actions_buf[action_count] = Action::SetPose {
            entity: hand,
            pose: 3,
        };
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
        actions_buf[action_count] = Action::SetPose {
            entity: hand,
            pose: 2,
        };
        action_count += 1;
        // wait
        actions_buf[action_count] = Action::Wait(ternary_hard_mode(game, 0, 12));
        action_count += 1;
        // set_pose(1) — throw pose
        actions_buf[action_count] = Action::SetPose {
            entity: hand,
            pose: 1,
        };
        action_count += 1;
        // spawn card
        actions_buf[action_count] = Action::SpawnPlayingCard { hand };
        action_count += 1;
        // wait 10
        actions_buf[action_count] = Action::Wait(10);
        action_count += 1;

        r += 2;
    }

    game.entity_promise_sequence(hand, &actions_buf[..action_count])
}

/// Hand: flourish wand — move to position and cast spell effect.
/// Matches PICO-8 `hand:flourish_wand()`.
#[no_panic]
fn build_hand_flourish_wand(game: &mut JustOneBossGame, hand: u8) -> PromiseIdx {
    let e = game.entities.get(hand)?;
    let dir = match &e.kind {
        EntityKind::MagicMirrorHand { dir, .. } => *dir,
        _ => return None,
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
        Action::SetPose {
            entity: hand,
            pose: 6,
        },
        Action::FlourishEffect { entity: hand },
    ];
    game.entity_promise_sequence(hand, &actions)
}

/// Hand: move to temple position (beside mirror).
/// Matches PICO-8 `hand:move_to_temple()`.
#[no_panic]
fn build_hand_move_to_temple(game: &mut JustOneBossGame, hand: u8) -> PromiseIdx {
    let e = game.entities.get(hand)?;
    let (mirror_idx, dir) = match &e.kind {
        EntityKind::MagicMirrorHand { mirror, dir, .. } => (*mirror, *dir),
        _ => return None,
    };

    let me = game.entities.get(mirror_idx?)?;
    let (mx, my) = (me.x, me.y);

    let actions = [
        Action::SetPose {
            entity: hand,
            pose: 1,
        },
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
    game.entity_promise_sequence(hand, &actions)
}

// ── Boss patterns ───────────────────────────────────────────────────────

/// Boss: throw hat.
/// Matches PICO-8 `boss:throw_hat()`.
#[no_panic]
fn build_boss_throw_hat(game: &mut JustOneBossGame, boss: u8) -> PromiseIdx {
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
        actions_buf[n] = Action::SetPose {
            entity: rhi,
            pose: 1,
        };
        n += 1;
    }

    // wait 30
    actions_buf[n] = Action::Wait(30);
    n += 1;

    // set_pose default
    if let Some(rhi) = rh {
        actions_buf[n] = Action::SetPose {
            entity: rhi,
            pose: 3,
        };
        n += 1;
    }

    // remove hat, spawn spinning hat
    actions_buf[n] = Action::SetTopHat {
        boss,
        wearing: false,
    };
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

    game.entity_promise_sequence(boss, &actions_buf[..n])
}

/// Boss: throw coins at a target.
/// Matches PICO-8 `boss:throw_coins(target, num_coins)`.
#[no_panic]
fn build_boss_throw_coins(
    game: &mut JustOneBossGame,
    boss: u8,
    target_entity: EntityIdx,
    num_coins: i32,
) -> PromiseIdx {
    let (_, rh) = boss_hand_indices(game, boss);
    let coins = num_coins.clamp(1, 4) as usize;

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
        actions_buf[n] = Action::SetExpression {
            entity: boss,
            expr: 7,
        };
        n += 1;

        // right hand set_pose(1)
        if let Some(rhi) = rh {
            actions_buf[n] = Action::SetPose {
                entity: rhi,
                pose: 1,
            };
            n += 1;
        }

        // wait before coin flip
        actions_buf[n] = Action::Wait(ternary_hard_mode(game, 7, 15));
        n += 1;

        // Spawn coin towards target
        actions_buf[n] = Action::SpawnCoin {
            boss,
            target: target_entity,
        };
        n += 1;

        // set_pose(4) — release
        if let Some(rhi) = rh {
            actions_buf[n] = Action::SetPose {
                entity: rhi,
                pose: 4,
            };
            n += 1;
        }

        // set_expression(3) — satisfied
        actions_buf[n] = Action::SetExpression {
            entity: boss,
            expr: 3,
        };
        n += 1;

        // wait
        actions_buf[n] = Action::Wait(20);
        n += 1;
    }

    game.entity_promise_sequence(boss, &actions_buf[..n])
}

/// Boss: shoot lasers.
/// Matches PICO-8 `boss:shoot_lasers(sweep)`.
#[no_panic]
fn build_boss_shoot_lasers(game: &mut JustOneBossGame, boss: u8, sweep: bool) -> PromiseIdx {
    let (lh, rh) = boss_hand_indices(game, boss);

    // Source hides hands before creating returned promise.
    if let Some(left) = lh {
        super::boss::hand_disappear(game, left);
    }
    if let Some(right) = rh {
        super::boss::hand_disappear(game, right);
    }

    let initial_column = game.rnd_int(0, 7);
    if let Some(entity) = game.entities.get_mut(boss)
        && let Some(data) = bd_mut(entity)
    {
        data.laser_column = initial_column;
    }

    let mut actions_buf = [Action::Noop; 5];
    let mut n = 0;
    actions_buf[n] = Action::SetExpression {
        entity: boss,
        expr: 5,
    };
    n += 1;
    // set_all_idle
    actions_buf[n] = Action::SetAllIdle { boss };
    n += 1;

    for reflection_count in [2, 1, 0] {
        actions_buf[n] = Action::BeginLaserPass {
            boss,
            sweep,
            reflection_count,
        };
        n += 1;
    }

    game.entity_promise_sequence(boss, &actions_buf[..n])
}

/// Boss or reflection: shoot a single laser.
/// Matches PICO-8 `self:shoot_laser(long_duration)`.
#[no_panic]
fn build_shoot_laser(game: &mut JustOneBossGame, entity: u8, long_duration: bool) -> PromiseIdx {
    let charge_wait = ternary_hard_mode(game, 2, 12);
    let laser_dur = if long_duration { 173 } else { 31 };
    let after_dur = if long_duration { 166 } else { 16 };

    let actions = [
        Action::Wait(charge_wait),
        Action::SetLaserCharge {
            boss: entity,
            frames: laser_dur,
        },
        Action::Wait(12),
        Action::SetExpression { entity, expr: 0 },
        Action::FreezeShake {
            freeze: 0,
            shake: 4,
        },
        Action::SpawnMirrorLaser {
            boss: entity,
            long_duration,
        },
        Action::Wait(after_dur),
        Action::SetExpression { entity, expr: 5 },
        Action::Wait(5),
    ];
    game.entity_promise_sequence(entity, &actions)
}

/// Boss: conjure flowers.
/// Matches PICO-8 `boss:conjure_flowers(extra_delay)`.
#[no_panic]
fn build_boss_conjure_flowers(
    game: &mut JustOneBossGame,
    boss: u8,
    extra_delay: i32,
) -> PromiseIdx {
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
    actions_buf[n] = Action::SetExpression {
        entity: boss,
        expr: 2,
    };
    n += 1;

    // Spawn flowers, then wait extra_delay + bloom time (the action itself
    // adds the per-flower spawn stagger on top of this).
    let post_wait = extra_delay + ternary_hard_mode(game, 50, 65);
    actions_buf[n] = Action::SpawnFlowerPatches { boss, post_wait };
    n += 1;
    // Bloom all flower patches
    actions_buf[n] = Action::BloomFlowers { boss };
    n += 1;

    // After bloom
    if let Some(lhi) = lh {
        actions_buf[n] = Action::SetPose {
            entity: lhi,
            pose: 5,
        };
        n += 1;
    }
    if let Some(rhi) = rh {
        actions_buf[n] = Action::SetPose {
            entity: rhi,
            pose: 5,
        };
        n += 1;
    }
    actions_buf[n] = Action::SetExpression {
        entity: boss,
        expr: 3,
    };
    n += 1;
    actions_buf[n] = Action::Wait(31);
    n += 1;

    game.entity_promise_sequence(boss, &actions_buf[..n])
}

/// Boss: cast reflection (spawn player or boss reflection).
/// Matches PICO-8 `boss:cast_reflection(upgraded_version)`.
#[no_panic]
fn build_boss_cast_reflection(game: &mut JustOneBossGame, boss: u8, upgraded: bool) -> PromiseIdx {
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
        actions_buf[n] = Action::SetPose {
            entity: lhi,
            pose: 1,
        };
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

    // Upgraded right-hand flourish runs as an independent promise while
    // main cast sequence continues.
    if upgraded {
        actions_buf[n] = Action::QueueRightWandFlourish { boss };
        n += 1;
    }

    // set_expression(1) — smile
    actions_buf[n] = Action::SetExpression {
        entity: boss,
        expr: 1,
    };
    n += 1;

    // Left hand gets wand
    if let Some(lhi) = lh {
        actions_buf[n] = Action::SetWand {
            hand: lhi,
            holding: true,
        };
        n += 1;
        actions_buf[n] = Action::Poof {
            entity: lhi,
            dx: 10.0,
            dy: 0.0,
        };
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
    actions_buf[n] = Action::SetExpression {
        entity: boss,
        expr: 3,
    };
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

    game.entity_promise_sequence(boss, &actions_buf[..n])
}

/// Boss: reel (hurt reaction).
/// Matches PICO-8 `boss:reel(times)`.
#[no_panic]
fn build_boss_reel(game: &mut JustOneBossGame, boss: u8, times: i32) -> PromiseIdx {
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
        actions_buf[n] = Action::SetPose {
            entity: lhi,
            pose: 3,
        };
        n += 1;
    }
    if let Some(rhi) = rh {
        actions_buf[n] = Action::EntityMethod {
            entity: rhi,
            method: EntityMethod::Appear,
        };
        n += 1;
        actions_buf[n] = Action::SetPose {
            entity: rhi,
            pose: 3,
        };
        n += 1;
    }

    // Set cracked if phase >= 3
    if game.boss_phase >= 3 {
        actions_buf[n] = Action::SetCracked {
            boss,
            cracked: true,
        };
        n += 1;
    }

    // Rainbow expression
    actions_buf[n] = Action::SetExpression {
        entity: boss,
        expr: 8,
    };
    n += 1;

    // Set all idle
    actions_buf[n] = Action::SetAllIdle { boss };
    n += 1;

    // Shake repetitions
    let reps = times.min(10);
    for _ in 0..reps {
        actions_buf[n] = Action::FreezeShake {
            freeze: 0,
            shake: 2,
        };
        n += 1;
        actions_buf[n] = Action::Wait(5);
        n += 1;
        if n >= 30 {
            break;
        }
    }

    game.entity_promise_sequence(boss, &actions_buf[..n.min(32)])
}

/// Boss: phase change animation.
/// Matches PICO-8 `boss:phase_change()`.
#[no_panic]
fn build_boss_phase_change(game: &mut JustOneBossGame, boss: u8) -> PromiseIdx {
    game.next_reflection_color = 1;
    let (left, right) = boss_hand_indices(game, boss);

    match game.boss_phase {
        0 => {
            // PICO-8 lines 1199-1247: reveal hands and face, tap mirror,
            // then poof top hat into place.
            let (left, right) = match (left, right) {
                (Some(left), Some(right)) => (left, right),
                _ => return None,
            };
            let actions = [
                Action::Wait(66),
                Action::EntityMethod {
                    entity: left,
                    method: EntityMethod::Appear,
                },
                Action::Wait(20),
                Action::SetPose {
                    entity: left,
                    pose: 5,
                },
                Action::Wait(3),
                Action::SetPose {
                    entity: left,
                    pose: 4,
                },
                Action::Wait(3),
                Action::SetPose {
                    entity: left,
                    pose: 5,
                },
                Action::Wait(3),
                Action::SetPose {
                    entity: left,
                    pose: 4,
                },
                Action::Wait(3),
                Action::Wait(20),
                Action::EntityMethod {
                    entity: right,
                    method: EntityMethod::Appear,
                },
                Action::Wait(10),
                Action::MoveTo {
                    entity: right,
                    x: -16.0,
                    y: 8.0,
                    dur: 10,
                    easing: Easing::EaseOut,
                    anchors: Some([10.0, 0.0, 10.0, 5.0]),
                    relative: true,
                },
                Action::SetPose {
                    entity: right,
                    pose: 2,
                },
                Action::SetExpression {
                    entity: boss,
                    expr: 5,
                },
                Action::Wait(33),
                Action::SetExpression {
                    entity: boss,
                    expr: 6,
                },
                Action::Wait(28),
                Action::SetExpression {
                    entity: boss,
                    expr: 5,
                },
                Action::Wait(34),
                Action::SetExpression {
                    entity: boss,
                    expr: 1,
                },
                Action::Wait(5),
                Action::QueuePhaseZeroTap { boss },
                Action::Wait(10),
                Action::SetTopHat {
                    boss,
                    wearing: true,
                },
                Action::Poof {
                    entity: boss,
                    dx: 0.0,
                    dy: -10.0,
                },
                Action::Wait(35),
            ];
            game.entity_promise_sequence(boss, &actions)
        }
        1 => {
            // PICO-8 lines 1248-1308: three fist pounds, then normal
            // bouquet reveal or hard-mode reflection ring.
            let mut actions = [Action::Noop; 28];
            let mut count = 0;
            let mut push = |action| {
                actions[count] = action;
                count += 1;
            };
            push(Action::EntityMethod {
                entity: boss,
                method: EntityMethod::ReturnToReadyPosition { expression: 2 },
            });
            push(Action::Wait(30));
            push(Action::SetAllIdle { boss });
            push(Action::Wait(10));
            for _ in 0..3 {
                push(Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::Pound,
                });
            }
            if game.hard_mode {
                push(Action::SpawnPhaseOneReflections);
                push(Action::Wait(75));
            } else {
                let (left, right) = match (left, right) {
                    (Some(left), Some(right)) => (left, right),
                    _ => return None,
                };
                push(Action::SetExpression {
                    entity: boss,
                    expr: 1,
                });
                push(Action::SetBouquet {
                    hand: left,
                    holding: true,
                });
                push(Action::SetPose {
                    entity: right,
                    pose: 3,
                });
                push(Action::MoveTo {
                    entity: right,
                    x: 20.0,
                    y: -10.0,
                    dur: 15,
                    easing: Easing::EaseIn,
                    anchors: Some([-20.0, -10.0, -5.0, 0.0]),
                    relative: true,
                });
                push(Action::Wait(35));
                push(Action::MoveTo {
                    entity: left,
                    x: 2.0,
                    y: -9.0,
                    dur: 20,
                    easing: Easing::EaseIn,
                    anchors: None,
                    relative: true,
                });
                push(Action::SetExpression {
                    entity: boss,
                    expr: 3,
                });
                push(Action::Wait(30));
                push(Action::SetExpression {
                    entity: boss,
                    expr: 1,
                });
                push(Action::Wait(15));
                push(Action::QueueBouquetHide { boss });
                push(Action::MoveTo {
                    entity: right,
                    x: 0.0,
                    y: 7.0,
                    dur: 20,
                    easing: Easing::EaseOutIn,
                    anchors: Some([-35.0, -20.0, -25.0, 0.0]),
                    relative: true,
                });
                push(Action::Wait(15));
            }
            game.entity_promise_sequence(boss, &actions[..count])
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
            game.entity_promise_sequence(boss, &actions)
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
                    Action::ReadyBossReflection,
                    Action::EntityMethod {
                        entity: boss,
                        method: EntityMethod::ReturnToReadyPosition { expression: 1 },
                    },
                    Action::Wait(60),
                ];
                game.entity_promise_sequence(boss, &actions)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Boss: decide next action (attack selection loop).
/// Matches PICO-8 `boss:decide_next_action()`.
#[no_panic]
fn build_boss_decide_next_action(game: &mut JustOneBossGame, boss: u8) {
    // Attack selection based on boss_phase
    // This builds a promise sequence for one attack, then chains back to decide_next_action

    let phase = game.boss_phase;

    // Select attack based on phase
    match phase {
        1 => {
            let (left, right) = boss_hand_indices(game, boss);
            let mut actions = [Action::Noop; 12];
            let mut count = 0;
            let mut push = |action| {
                actions[count] = action;
                count += 1;
            };
            push(Action::EntityMethod {
                entity: boss,
                method: EntityMethod::ReturnToReadyPosition { expression: 1 },
            });
            if game.hard_mode {
                push(Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::ThrowCards,
                });
                push(Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::ReturnToReadyPosition { expression: 1 },
                });
                push(Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::ShootLasers { sweep: false },
                });
                push(Action::Wait(10));
                push(Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::ReturnToReadyPosition { expression: 1 },
                });
                push(Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::DespawnCoins,
                });
                push(Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::ThrowCoins {
                        target_entity: game.player,
                        num_coins: 4,
                    },
                });
            } else {
                push(Action::Wait(15));
                if let Some(hand) = left {
                    push(Action::EntityMethod {
                        entity: hand,
                        method: EntityMethod::ThrowCards,
                    });
                }
                push(Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::ReturnToReadyPosition { expression: 1 },
                });
                push(Action::Wait(10));
                if let Some(hand) = right {
                    push(Action::EntityMethod {
                        entity: hand,
                        method: EntityMethod::ThrowCards,
                    });
                }
                push(Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::ReturnToReadyPosition { expression: 1 },
                });
                push(Action::Wait(25));
                push(Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::ShootLasers { sweep: false },
                });
            }
            push(Action::RestartBossDecision { boss });
            game.entity_promise_sequence(boss, &actions[..count]);
        }
        2 | 3 => {
            // PICO-8 lines 1012-1067: phases 2 and 3 share one fixed
            // combined sequence. Hard mode adds three reflection attacks.
            let mut actions = [Action::Noop; 24];
            let mut count = 0;
            let mut push = |action| {
                actions[count] = action;
                count += 1;
            };
            if game.hard_mode {
                push(Action::SpawnFlowerAttackReflection);
            }
            push(Action::Wait(15));
            push(Action::EntityMethod {
                entity: boss,
                method: EntityMethod::ConjureFlowers { extra_delay: 10 },
            });
            push(Action::Wait(30));
            push(Action::EntityMethod {
                entity: boss,
                method: EntityMethod::ReturnToReadyPosition { expression: 1 },
            });
            push(Action::EntityMethod {
                entity: boss,
                method: EntityMethod::ThrowCards,
            });
            if game.hard_mode {
                push(Action::SpawnCardAttackReflection);
            }
            push(Action::EntityMethod {
                entity: boss,
                method: EntityMethod::ReturnToReadyPosition { expression: 1 },
            });
            if game.hard_mode {
                push(Action::Wait(70));
            }
            push(Action::EntityMethod {
                entity: boss,
                method: EntityMethod::ShootLasers {
                    sweep: !game.hard_mode,
                },
            });
            push(Action::EntityMethod {
                entity: boss,
                method: EntityMethod::ReturnToReadyPosition { expression: 1 },
            });
            push(Action::EntityMethod {
                entity: boss,
                method: EntityMethod::DespawnCoins,
            });
            if game.hard_mode {
                let dx = if game
                    .player
                    .and_then(|player| game.entities.get(player))
                    .is_some_and(|player| player.x < 40.0)
                {
                    20.0
                } else {
                    -20.0
                };
                push(Action::SpawnHatAttackReflection { dx });
            }
            push(Action::EntityMethod {
                entity: boss,
                method: EntityMethod::ThrowCoins {
                    target_entity: game.player,
                    num_coins: 4,
                },
            });
            push(Action::EntityMethod {
                entity: boss,
                method: EntityMethod::ReturnToReadyPosition { expression: 1 },
            });
            push(Action::RestartBossDecision { boss });
            game.entity_promise_sequence(boss, &actions[..count]);
        }
        4 if !game.hard_mode => {
            // PICO-8 lines 1117-1168: main boss and persistent reflection
            // run one coordinated flowers/cards/lasers/coins cycle.
            let actions = [
                Action::QueueBossReflectionAttack {
                    attack: ReflectionAttack::Flowers,
                },
                Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::ConjureFlowers { extra_delay: 0 },
                },
                Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::ReturnToReadyPosition { expression: 1 },
                },
                Action::Wait(20),
                Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::ConjureFlowers { extra_delay: 0 },
                },
                Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::ReturnToReadyPosition { expression: 1 },
                },
                Action::QueueBossReflectionAttack {
                    attack: ReflectionAttack::Cards,
                },
                Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::ThrowCards,
                },
                Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::ReturnToReadyPosition { expression: 1 },
                },
                Action::Wait(100),
                Action::QueueBossReflectionAttack {
                    attack: ReflectionAttack::Lasers,
                },
                Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::ShootLasers { sweep: false },
                },
                Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::ReturnToReadyPosition { expression: 1 },
                },
                Action::Wait(50),
                Action::QueueBossReflectionAttack {
                    attack: ReflectionAttack::Coins,
                },
                Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::DespawnCoins,
                },
                Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::ThrowCoins {
                        target_entity: game.player,
                        num_coins: 3,
                    },
                },
                Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::ReturnToReadyPosition { expression: 1 },
                },
                Action::Wait(100),
                Action::RestartBossDecision { boss },
            ];
            game.entity_promise_sequence(boss, &actions);
        }
        4 => {
            // PICO-8 lines 1060-1117: five staggered hats, then four
            // three-reflection laser waves. Fourth wave uses long lasers
            // and adds one delayed card reflection.
            let (left, right) = boss_hand_indices(game, boss);
            let mut actions = [Action::Noop; 40];
            let mut count = 0;
            let mut push = |action| {
                actions[count] = action;
                count += 1;
            };
            push(Action::EntityMethod {
                entity: boss,
                method: EntityMethod::ReturnToReadyPosition { expression: 1 },
            });
            push(Action::Wait(10));
            if let Some(hand) = left {
                push(Action::EntityMethod {
                    entity: hand,
                    method: EntityMethod::Disappear,
                });
            }
            if let Some(hand) = right {
                push(Action::EntityMethod {
                    entity: hand,
                    method: EntityMethod::Disappear,
                });
            }
            for n in 0..5 {
                push(Action::SpawnHardHatReflection {
                    dx: (40 - 20 * n) as f32,
                    initial_wait: 8 * n,
                    post_wait: 32 - 8 * n,
                });
            }
            push(Action::EntityMethod {
                entity: boss,
                method: EntityMethod::Disappear,
            });
            push(Action::Wait(145));
            push(Action::EntityMethod {
                entity: boss,
                method: EntityMethod::Appear,
            });
            push(Action::Wait(30));
            for wave in 0..4 {
                push(Action::Wait(10));
                push(Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::Disappear,
                });
                push(Action::SetExpression {
                    entity: boss,
                    expr: 5,
                });
                push(Action::SpawnHardLaserWave {
                    boss,
                    long_duration: wave == 3,
                });
                push(Action::SetExpression {
                    entity: boss,
                    expr: 1,
                });
                push(Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::Appear,
                });
            }
            push(Action::RestartBossDecision { boss });
            game.entity_promise_sequence(boss, &actions[..count]);
        }
        _ => {}
    }
}

/// Boss: intro sequence.
/// Matches PICO-8 `boss:intro()`.
#[no_panic]
fn build_boss_intro(game: &mut JustOneBossGame, boss: u8) -> PromiseIdx {
    // PICO-8 lines 982-991: phase animation owns whole intro. Battle
    // state and first magic tile start only after returned phase promise.
    let track = if game.boss_phase >= 1 { 25 } else { 8 };
    let actions = [
        Action::Music { track },
        Action::EntityMethod {
            entity: boss,
            method: EntityMethod::PhaseChange,
        },
        Action::SpawnMagicTile { frames: 130 },
        Action::AdvanceBossPhase,
        Action::EntityMethod {
            entity: boss,
            method: EntityMethod::DecideNextAction,
        },
    ];
    game.entity_promise_sequence(boss, &actions)
}

/// Boss reflection: reform (merge back into main boss then die).
/// Matches PICO-8 `reflection:reform()`.
#[no_panic]
fn build_boss_reflection_reform(game: &mut JustOneBossGame, entity: u8) -> PromiseIdx {
    // Move towards main boss position then die
    let (bx, by) = if let Some(bi) = game.boss {
        game.entities.get(bi).map_or((40.0, -28.0), |e| (e.x, e.y))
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
            let (dx, dy) = game.entities.get(di).map_or((0.0, 0.0), |e| (e.x, e.y));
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

    game.entity_promise_sequence(entity, &actions_buf[..n])
}

// ── Flower & Coin spawn helpers ─────────────────────────────────────────

/// Spawn flower patches at positions determined by `conjure_flowers_counter`.
/// Matches PICO-8 `conjure_flowers` inline function spawn logic.
#[no_panic]
fn spawn_flower_patches(game: &mut JustOneBossGame, boss: u8) -> i32 {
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
        if i < locations.len() && j < locations.len() {
            locations.swap(i, j);
        }
    }

    // Spawn flower patches
    for &(x, y) in locations.iter().take(loc_count) {
        let flower = Entity::new(
            18,
            x as f32,
            y as f32,
            EntityKind::FlowerPatch { parent: Some(boss) },
        );
        game.entities.spawn(flower);
    }

    loc_count as i32
}

/// Spawn a coin from the boss towards the target entity's current grid position.
/// Matches PICO-8 `throw_coins` inline coin spawn.
#[no_panic]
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

    game.pending_sfx = Some(21);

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
    // Class 19 starts with no hitbox. Landing callback activates channel 5.
    coin.hitbox_channel = 0;

    if let Some(coin_idx) = game.entities.spawn(coin) {
        // Store coin in boss's coins list
        if let Some(be) = game.entities.get_mut(boss)
            && let EntityKind::MagicMirror(ref mut bd)
            | EntityKind::MagicMirrorReflection(ref mut bd) = be.kind
        {
            for slot in bd.coins.iter_mut() {
                if slot.is_none() {
                    *slot = Some(coin_idx);
                    bd.coin_count = bd.coin_count.saturating_add(1);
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
        if let EntityKind::MagicMirrorHand { pose, .. } = &g.entities.get(lhi).unwrap().kind {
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
    fn dispatch_add_boss_health_clamps_and_starts_rainbow() {
        let mut g = JustOneBossGame::new(1);
        let idx = g.spawn_boss_health().unwrap();
        if let EntityKind::BossHealth { health, .. } = &mut g.entities.get_mut(idx).unwrap().kind {
            *health = 59;
        }

        dispatch_action(&mut g, Action::AddBossHealth);

        if let EntityKind::BossHealth { rainbow_frames, .. } =
            &mut g.entities.get_mut(idx).unwrap().kind
        {
            *rainbow_frames = 3; // simulate a few frames of countdown
        }

        // Source: `if boss_health.health<60 then ... end` — already at 60,
        // this must be a complete no-op, not just a clamped health value.
        dispatch_action(&mut g, Action::AddBossHealth);

        if let EntityKind::BossHealth {
            health,
            rainbow_frames,
            ..
        } = &g.entities.get(idx).unwrap().kind
        {
            assert_eq!(*health, 60);
            assert_eq!(
                *rainbow_frames, 3,
                "no-op at health==60 must not reset rainbow_frames"
            );
        }
    }

    #[test]
    fn spawn_flower_patches_delays_bloom_by_spawn_count() {
        // Source stages one flower spawn per frame (`and_then_sequence(1,
        // spawn)` per location) before its `post_wait` even starts, so the
        // returned wait must be `loc_count + post_wait`, not just
        // `post_wait` — otherwise flowers go live noticeably earlier than
        // source and the player gets less warning before they bloom.
        let mut g = JustOneBossGame::new(1);
        let boss = g.spawn_boss().unwrap();

        let result = dispatch_action(
            &mut g,
            Action::SpawnFlowerPatches {
                boss,
                post_wait: 65,
            },
        );

        let loc_count = g
            .entities
            .iter_render_order()
            .filter(|(_, e)| matches!(e.kind, EntityKind::FlowerPatch { .. }))
            .count() as i32;
        assert!(loc_count > 0, "expected at least one flower patch spawned");
        assert!(matches!(result, ActionResult::Wait(w) if w == loc_count + 65));
    }

    #[test]
    fn tutorial_health_milestones_spawn_reveal_and_start_boss() {
        let mut g = JustOneBossGame::new(1);
        g.game_init();
        g.spawn_game_entities(0);
        let health_idx = g.boss_health.unwrap();

        if let EntityKind::BossHealth { health, .. } =
            &mut g.entities.get_mut(health_idx).unwrap().kind
        {
            *health = 24;
        }
        dispatch_action(&mut g, Action::AddBossHealth);
        let boss = g.boss.unwrap();
        assert!(!bd_ref(g.entities.get(boss).unwrap()).unwrap().visible);

        if let EntityKind::BossHealth { health, .. } =
            &mut g.entities.get_mut(health_idx).unwrap().kind
        {
            *health = 36;
        }
        dispatch_action(&mut g, Action::AddBossHealth);
        assert!(bd_ref(g.entities.get(boss).unwrap()).unwrap().visible);

        if let EntityKind::BossHealth { health, .. } =
            &mut g.entities.get_mut(health_idx).unwrap().kind
        {
            *health = 59;
        }
        dispatch_action(&mut g, Action::AddBossHealth);
        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);
        for _ in 0..500 {
            g.update(&mut screen);
        }
        assert_eq!(g.boss_phase, 1);
    }

    #[test]
    fn full_health_advances_combat_phase() {
        let mut g = JustOneBossGame::new(1);
        g.game_init();
        g.spawn_game_entities(1);
        g.boss_phase = 1;
        let health_idx = g.boss_health.unwrap();
        if let EntityKind::BossHealth { health, .. } =
            &mut g.entities.get_mut(health_idx).unwrap().kind
        {
            *health = 59;
        }

        dispatch_action(&mut g, Action::AddBossHealth);
        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);
        for _ in 0..500 {
            g.update(&mut screen);
        }

        assert_eq!(g.boss_phase, 2);
    }

    #[test]
    fn final_health_spawns_victory_screen() {
        let mut g = JustOneBossGame::new(1);
        g.game_init();
        g.spawn_game_entities(4);
        g.boss_phase = 4;
        if let Some(title) = g.title_screen {
            if let EntityKind::TitleScreen(data) = &mut g.entities.get_mut(title).unwrap().kind {
                data.frames_until_active = 10_000;
            }
        }
        let health_idx = g.boss_health.unwrap();
        if let EntityKind::BossHealth { health, .. } =
            &mut g.entities.get_mut(health_idx).unwrap().kind
        {
            *health = 59;
        }

        dispatch_action(&mut g, Action::AddBossHealth);

        assert_eq!(g.boss_phase, 5);
        assert!(g.is_paused);
        assert!(
            g.entities
                .iter_render_order()
                .any(|(_, e)| matches!(e.kind, EntityKind::VictoryScreen(_)))
        );
        assert!(
            g.entities
                .iter_render_order()
                .find(|(_, e)| matches!(e.kind, EntityKind::VictoryScreen(_)))
                .unwrap()
                .1
                .is_pause_immune
        );

        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);
        for _ in 0..215 {
            g.update(&mut screen);
        }
        assert!(
            g.entities
                .iter_render_order()
                .find_map(|(_, e)| match e.kind {
                    EntityKind::VictoryScreen(data) => Some(data.is_active),
                    _ => None,
                })
                .unwrap()
        );
        assert!(g.entities.count() < super::super::MAX_ENTITIES);
        g.buttons = 1 << 1;
        assert!(g.btnp(1));
        g.update(&mut screen);
        assert!(
            g.entities
                .iter_render_order()
                .any(|(_, e)| matches!(e.kind, EntityKind::CreditScreen(_)))
        );

        g.buttons = 0;
        g.update(&mut screen);
        for _ in 0..130 {
            g.update(&mut screen);
        }
        g.buttons = 1 << 1;
        g.update(&mut screen);
        assert!(g.title_screen.is_some());

        g.buttons = 0;
        g.update(&mut screen);
        for _ in 0..115 {
            g.update(&mut screen);
        }
        g.buttons = 1 << 1;
        g.update(&mut screen);
        g.buttons = 0;
        for _ in 0..36 {
            g.update(&mut screen);
        }
        assert!(!g.is_paused);
        assert!(g.player.is_some());
    }

    #[test]
    fn dispatch_freeze_shake() {
        let mut g = JustOneBossGame::new(1);
        dispatch_action(
            &mut g,
            Action::FreezeShake {
                freeze: 3,
                shake: 5,
            },
        );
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
        if let EntityKind::MagicMirrorHand { visible, .. } = &g.entities.get(lhi).unwrap().kind {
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
    fn source_throw_hat_blocks_following_action_until_sequence_finishes() {
        // PICO-8 lines 1364-1393: throw_hat returns its promise sequence.
        let mut g = JustOneBossGame::new(1);
        let boss = g.spawn_boss().unwrap();
        let outer = g
            .entity_promise(
                boss,
                Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::ThrowHat,
                },
            )
            .unwrap();
        g.promises.and_then(
            outer,
            Some(boss),
            Action::SetExpression {
                entity: boss,
                expr: 8,
            },
        );
        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);

        for _ in 0..20 {
            g.update(&mut screen);
        }
        assert_ne!(bd_ref(g.entities.get(boss).unwrap()).unwrap().expression, 8);

        for _ in 0..100 {
            g.update(&mut screen);
        }
        assert_eq!(bd_ref(g.entities.get(boss).unwrap()).unwrap().expression, 8);
    }

    #[test]
    fn source_throw_coins_blocks_following_action_until_throw_finishes() {
        // PICO-8 lines 1490-1532: throw_coins returns full boss sequence.
        let mut g = JustOneBossGame::new(1);
        let boss = g.spawn_boss().unwrap();
        let outer = g
            .entity_promise(
                boss,
                Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::ThrowCoins {
                        target_entity: None,
                        num_coins: 1,
                    },
                },
            )
            .unwrap();
        g.promises.and_then(
            outer,
            Some(boss),
            Action::SetExpression {
                entity: boss,
                expr: 8,
            },
        );
        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);

        for _ in 0..30 {
            g.update(&mut screen);
        }
        assert_ne!(bd_ref(g.entities.get(boss).unwrap()).unwrap().expression, 8);

        for _ in 0..60 {
            g.update(&mut screen);
        }
        assert_eq!(bd_ref(g.entities.get(boss).unwrap()).unwrap().expression, 8);
    }

    #[test]
    fn source_shoot_lasers_blocks_following_action_during_barrage() {
        // PICO-8 lines 1533-1598: shoot_lasers returns repeated shot chain.
        let mut g = JustOneBossGame::new(1);
        let boss = g.spawn_boss().unwrap();
        let outer = g
            .entity_promise(
                boss,
                Action::EntityMethod {
                    entity: boss,
                    method: EntityMethod::ShootLasers { sweep: false },
                },
            )
            .unwrap();
        g.promises.and_then(
            outer,
            Some(boss),
            Action::SetExpression {
                entity: boss,
                expr: 8,
            },
        );
        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);

        for _ in 0..45 {
            g.update(&mut screen);
        }
        assert_ne!(bd_ref(g.entities.get(boss).unwrap()).unwrap().expression, 8);

        for _ in 0..180 {
            g.update(&mut screen);
        }
        assert_eq!(bd_ref(g.entities.get(boss).unwrap()).unwrap().expression, 8);
    }

    #[test]
    fn source_laser_sweep_moves_while_shot_sequence_continues() {
        // PICO-8 lines 1547-1556: sweep starts a 40-frame move but callback
        // returns immediately, allowing shoot_laser to begin during movement.
        let mut g = JustOneBossGame::new(1);
        let boss = g.spawn_boss().unwrap();
        if let Some(data) = g.entities.get_mut(boss).and_then(bd_mut) {
            data.laser_column = 3;
        }

        assert!(matches!(
            dispatch_action(&mut g, Action::ApplyLaserSweep { boss, sweep: true }),
            ActionResult::Done
        ));
        dispatch_action(
            &mut g,
            Action::SetExpression {
                entity: boss,
                expr: 0,
            },
        );

        let entity = g.entities.get(boss).unwrap();
        assert_eq!(bd_ref(entity).unwrap().expression, 0);
        assert_eq!(entity.movement.unwrap().duration, 40);
        assert!(matches!(bd_ref(entity).unwrap().laser_column, 1 | 5));
    }

    #[test]
    fn source_hard_laser_reflection_fires_requested_volley_then_dies() {
        // PICO-8 lines 1560-1572: one temporary reflection waits ten
        // frames before each shot, fires requested count, then dies.
        let mut g = JustOneBossGame::new(1);
        g.spawn_boss();
        g.hard_mode = true;
        g.boss_phase = 2;
        dispatch_action(&mut g, Action::SpawnLaserReflectionVolley { shots: 2 });
        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);
        let mut volleys = 0;
        let mut laser_visible_last_frame = false;

        for _ in 0..180 {
            g.update(&mut screen);
            let laser_visible = g.entities.iter_render_order().any(|(_, entity)| {
                let parent = match entity.kind {
                    EntityKind::MirrorLaser {
                        parent: Some(parent),
                        ..
                    } => parent,
                    _ => return false,
                };
                matches!(
                    g.entities.get(parent).map(|parent| parent.kind),
                    Some(EntityKind::MagicMirrorReflection(_))
                )
            });
            if laser_visible && !laser_visible_last_frame {
                volleys += 1;
            }
            laser_visible_last_frame = laser_visible;
        }

        assert_eq!(volleys, 2);
        assert!(
            !g.entities
                .iter_render_order()
                .any(|(_, entity)| matches!(entity.kind, EntityKind::MagicMirrorReflection(_)))
        );
        assert_eq!(g.boss_reflection, None);
    }

    #[test]
    fn source_coin_is_harmless_in_flight_then_lands_bounces_and_activates() {
        // PICO-8 lines 1506-1529: coin starts with no hitbox, lands on
        // channel 5, bounces eight frames, then becomes 1/4 hazard.
        let mut g = JustOneBossGame::new(1);
        let boss = g.spawn_boss().unwrap();
        let target = g
            .entities
            .spawn(Entity::new(3, 45.0, 20.0, EntityKind::Bunny))
            .unwrap();
        spawn_coin_towards(&mut g, boss, Some(target));
        let coin = g
            .entities
            .iter_render_order()
            .find_map(|(idx, entity)| matches!(entity.kind, EntityKind::Coin { .. }).then_some(idx))
            .unwrap();
        let flying = g.entities.get(coin).unwrap();
        assert_eq!(flying.hitbox_channel, 0);
        assert_eq!(flying.hurtbox_channel, 0);
        assert!(!flying.occupies_tile);

        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);
        let mut landed_frame = None;
        let mut active_frame = None;
        for frame in 0..60 {
            g.update(&mut screen);
            let entity = g.entities.get(coin).unwrap();
            if landed_frame.is_none() && entity.occupies_tile && entity.hitbox_channel == 5 {
                landed_frame = Some(frame);
            }
            if active_frame.is_none() && entity.hitbox_channel == 1 && entity.hurtbox_channel == 4 {
                active_frame = Some(frame);
            }
        }

        // First bounce update occurs on landing frame; two frozen frames plus
        // seven remaining bounce updates place activation nine frames later.
        assert_eq!(active_frame.unwrap() - landed_frame.unwrap(), 9);
    }

    #[test]
    fn source_hard_coin_land_spawns_four_seven_frame_slams() {
        // PICO-8 lines 1515-1523 and class-20 sprite flags: four cardinal
        // slams spawn with hitbox 1 and seven-frame lifetime.
        let mut g = JustOneBossGame::new(1);
        g.hard_mode = true;
        let coin = g
            .entities
            .spawn(Entity::new(
                19,
                45.0,
                20.0,
                EntityKind::Coin {
                    health: 3,
                    occupies_tile: false,
                    target_x: 45.0,
                    target_y: 20.0,
                },
            ))
            .unwrap();

        dispatch_action(&mut g, Action::CoinLand { coin });

        let mut slam_count = 0;
        for (_, entity) in g
            .entities
            .iter_render_order()
            .filter(|(_, entity)| matches!(entity.kind, EntityKind::CoinSlam { .. }))
        {
            slam_count += 1;
            assert_eq!(entity.hitbox_channel, 1);
            assert_eq!(entity.frames_to_death, 7);
        }
        assert_eq!(slam_count, 4);
        assert!(g.entities.get(coin).unwrap().occupies_tile);
    }

    #[test]
    fn source_phases_two_and_three_begin_with_main_flower_cast() {
        // PICO-8 lines 1012-1067: phases 2 and 3 share same sequence.
        for phase in [2, 3] {
            let mut g = JustOneBossGame::new(1);
            let boss = g.spawn_boss().unwrap();
            g.boss_phase = phase;
            build_boss_decide_next_action(&mut g, boss);
            let mut state = crate::pico8::renderer::Pico8State::new();
            let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);

            for _ in 0..60 {
                g.update(&mut screen);
            }

            assert!(g.entities.iter_render_order().any(|(_, entity)| matches!(
                entity.kind,
                EntityKind::FlowerPatch { parent: Some(parent) } if parent == boss
            )));
        }
    }

    #[test]
    fn source_hard_phase_two_starts_flower_reflection_first() {
        // PICO-8 lines 1014-1021: hard mode starts reflection flower cast
        // before 15-frame wait and main flower cast.
        let mut g = JustOneBossGame::new(1);
        let boss = g.spawn_boss().unwrap();
        g.boss_phase = 2;
        g.hard_mode = true;
        build_boss_decide_next_action(&mut g, boss);
        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);

        g.update(&mut screen);
        g.update(&mut screen);

        assert!(
            g.entities
                .iter_render_order()
                .any(|(_, entity)| matches!(entity.kind, EntityKind::MagicMirrorReflection(_)))
        );
    }

    #[test]
    fn source_normal_phase_four_staggers_reflection_flower_cast() {
        // PICO-8 lines 1119-1130: reflection waits 75 frames while main
        // boss starts flower cast immediately.
        let mut g = JustOneBossGame::new(1);
        let boss = g.spawn_boss().unwrap();
        let reflection = g.spawn_boss_reflection().unwrap();
        g.boss_phase = 4;
        build_boss_decide_next_action(&mut g, boss);
        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);

        for _ in 0..70 {
            g.update(&mut screen);
        }
        assert!(g.entities.iter_render_order().any(|(_, entity)| matches!(
            entity.kind,
            EntityKind::FlowerPatch { parent: Some(parent) } if parent == boss
        )));
        assert!(!g.entities.iter_render_order().any(|(_, entity)| matches!(
            entity.kind,
            EntityKind::FlowerPatch { parent: Some(parent) } if parent == reflection
        )));

        for _ in 0..80 {
            g.update(&mut screen);
        }
        assert!(g.entities.iter_render_order().any(|(_, entity)| matches!(
            entity.kind,
            EntityKind::FlowerPatch { parent: Some(parent) } if parent == reflection
        )));
    }

    #[test]
    fn source_hard_phase_four_starts_five_hat_reflections() {
        // PICO-8 lines 1066-1078: all five reflection promises spawn
        // together after ready-position and hand-disappear setup.
        let mut g = JustOneBossGame::new(1);
        let boss = g.spawn_boss().unwrap();
        g.boss_phase = 4;
        g.hard_mode = true;
        build_boss_decide_next_action(&mut g, boss);
        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);

        let mut max_reflections = 0;
        for _ in 0..120 {
            g.update(&mut screen);
            max_reflections = max_reflections.max(
                g.entities
                    .iter_render_order()
                    .filter(|(_, entity)| {
                        matches!(entity.kind, EntityKind::MagicMirrorReflection(_))
                    })
                    .count(),
            );
        }
        assert_eq!(max_reflections, 5);
    }

    #[test]
    fn source_hard_phase_four_laser_wave_spawns_three_and_blocks() {
        // PICO-8 lines 1085-1112: each wave spawns three reflections.
        // Normal waves block 66 frames; fourth wave returns child sequence.
        let mut g = JustOneBossGame::new(1);
        let boss = g.spawn_boss().unwrap();

        assert!(matches!(
            dispatch_action(
                &mut g,
                Action::SpawnHardLaserWave {
                    boss,
                    long_duration: false,
                },
            ),
            ActionResult::Wait(66)
        ));
        assert_eq!(
            g.entities
                .iter_render_order()
                .filter(|(_, entity)| matches!(entity.kind, EntityKind::MagicMirrorReflection(_)))
                .count(),
            3
        );

        let mut long_wave = JustOneBossGame::new(1);
        let long_boss = long_wave.spawn_boss().unwrap();
        assert!(matches!(
            dispatch_action(
                &mut long_wave,
                Action::SpawnHardLaserWave {
                    boss: long_boss,
                    long_duration: true,
                },
            ),
            ActionResult::Chain(_)
        ));
    }

    #[test]
    fn source_phase_zero_reveals_left_hand_before_right_and_ends_with_hat() {
        // PICO-8 lines 1199-1247: left appears after 66 frames; right
        // appears after left-hand pose sequence; hat appears at end.
        let mut g = JustOneBossGame::new(1);
        let boss = g.spawn_boss().unwrap();
        let (left, right) = boss_hand_indices(&g, boss);
        let (left, right) = (left.unwrap(), right.unwrap());
        super::super::boss::hand_disappear(&mut g, left);
        super::super::boss::hand_disappear(&mut g, right);
        g.boss_phase = 0;
        build_boss_phase_change(&mut g, boss);
        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);
        let mut left_frame = None;
        let mut right_frame = None;

        for frame in 0..450 {
            g.update(&mut screen);
            for (hand, first_frame) in [(left, &mut left_frame), (right, &mut right_frame)] {
                if first_frame.is_none()
                    && matches!(
                        g.entities.get(hand).map(|entity| entity.kind),
                        Some(EntityKind::MagicMirrorHand { visible: true, .. })
                    )
                {
                    *first_frame = Some(frame);
                }
            }
        }

        assert!(left_frame.unwrap() >= 65);
        assert!(right_frame.unwrap() > left_frame.unwrap());
        assert!(
            bd_ref(g.entities.get(boss).unwrap())
                .unwrap()
                .is_wearing_top_hat
        );
    }

    #[test]
    fn source_phase_one_normal_shows_then_hides_bouquet() {
        // PICO-8 lines 1270-1308: bouquet exists during sniff animation,
        // then left-hand side promise removes it.
        let mut g = JustOneBossGame::new(1);
        let boss = g.spawn_boss().unwrap();
        let left = boss_hand_indices(&g, boss).0.unwrap();
        g.boss_phase = 1;
        build_boss_phase_change(&mut g, boss);
        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);
        let mut bouquet_seen = false;

        for _ in 0..500 {
            g.update(&mut screen);
            bouquet_seen |= matches!(
                g.entities.get(left).map(|entity| entity.kind),
                Some(EntityKind::MagicMirrorHand {
                    is_holding_bouquet: true,
                    ..
                })
            );
        }

        assert!(bouquet_seen);
        assert!(matches!(
            g.entities.get(left).map(|entity| entity.kind),
            Some(EntityKind::MagicMirrorHand {
                is_holding_bouquet: false,
                ..
            })
        ));
    }

    #[test]
    fn source_phase_one_hard_spawns_five_reflection_ring() {
        // PICO-8 lines 1248-1268: hard branch spawns five temporary
        // reflections together after third fist pound.
        let mut g = JustOneBossGame::new(1);
        let boss = g.spawn_boss().unwrap();
        g.boss_phase = 1;
        g.hard_mode = true;
        build_boss_phase_change(&mut g, boss);
        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);
        let mut max_reflections = 0;

        for _ in 0..400 {
            g.update(&mut screen);
            max_reflections = max_reflections.max(
                g.entities
                    .iter_render_order()
                    .filter(|(_, entity)| {
                        matches!(entity.kind, EntityKind::MagicMirrorReflection(_))
                    })
                    .count(),
            );
        }

        assert_eq!(max_reflections, 5);
        assert_eq!(g.boss_reflection, None);
    }

    #[test]
    fn source_intro_starts_phase_animation_without_invented_preamble() {
        // PICO-8 lines 982-991: intro enters phase_change immediately.
        // Phase-0 left hand therefore appears within first 100 frames.
        let mut g = JustOneBossGame::new(1);
        let boss = g.spawn_boss().unwrap();
        let left = boss_hand_indices(&g, boss).0.unwrap();
        super::super::boss::hand_disappear(&mut g, left);
        g.boss_phase = 0;
        build_boss_intro(&mut g, boss);
        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);

        for _ in 0..100 {
            g.update(&mut screen);
        }

        assert!(matches!(
            g.entities.get(left).map(|entity| entity.kind),
            Some(EntityKind::MagicMirrorHand { visible: true, .. })
        ));
        assert_eq!(g.boss_phase, 0);
    }

    #[test]
    fn source_upgraded_cast_runs_right_wand_flourish_in_parallel() {
        // PICO-8 lines 1455-1485: upgraded right-hand flourish launches
        // separately; main left-hand cast does not wait for it.
        let mut g = JustOneBossGame::new(1);
        let boss = g.spawn_boss().unwrap();
        build_boss_cast_reflection(&mut g, boss, true);
        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);

        for _ in 0..190 {
            g.update(&mut screen);
        }

        assert!(g.boss_reflection.is_some());
        let home_x = bd_ref(g.entities.get(boss).unwrap()).unwrap().home_x;
        assert_eq!(home_x, 60.0);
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
            if let EntityKind::PlayerHealth { visible, .. } = &g.entities.get(phi).unwrap().kind {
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
