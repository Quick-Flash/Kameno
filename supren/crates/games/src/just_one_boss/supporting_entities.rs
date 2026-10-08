/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Per-entity-type update and on_hurt dispatch for all entity kinds.
//!
//! Each entity kind in PICO-8 has its own `update(self, counter_reached_zero)`
//! and optionally `on_hurt(self, attacker)` / `on_death(self)` / `get_bumped()`.
//! This module dispatches those per-kind behaviors during the update loop.

#[cfg(test)]
use super::MAX_ENTITIES;
use super::entity::{CurtainAnim, Easing, Entity, EntityKind, PlayerHealthAnim, ScreenData};
use super::movement::get_tile_occupant;
use super::{JustOneBossGame, decrement_counter_prop, ease_out_in};
use crate::pico8::math::{p8_cos, p8_sin};
use supren_no_panic::no_panic;

// ── Entity update dispatch ──────────────────────────────────────────────

/// Result of an entity's per-frame update.
#[derive(Default)]
pub struct UpdateResult {
    /// If true, skip `apply_velocity()` for this entity (PICO-8 `return true`).
    pub skip_velocity: bool,
}

/// Dispatch per-kind update logic for entity at index `idx`.
/// Returns whether to skip apply_velocity.
/// `counter_reached_zero` is true if `default_counter` just hit 0 this frame.
#[no_panic]
pub fn update_entity(
    game: &mut JustOneBossGame,
    idx: u8,
    counter_reached_zero: bool,
) -> UpdateResult {
    let mut result = UpdateResult::default();

    let kind = match game.entities.get(idx) {
        Some(e) => e.kind,
        None => return result,
    };

    match kind {
        // ── Entity 1: TopHat ──────────────────────────────────────────
        EntityKind::TopHat { .. } => {
            let Some(e) = game.entities.get(idx) else {
                return result;
            };
            let frames_alive = e.frames_alive;
            let x = e.x;
            let y = e.y;
            if frames_alive % 15 == 0 {
                // Spawn bunny
                let dir = game.rnd_dir() as f32;
                let vx = dir * (1.0 + game.rnd(2.0));
                let vy = -1.0 - game.rnd(2.0);
                let mut bunny = Entity::new(3, x, y, EntityKind::Bunny);
                bunny.vx = vx;
                bunny.vy = vy;
                if game.entities.spawn(bunny).is_some() {
                    game.spawn_poof(x, y, 0.0, 0.0);
                }
                game.pending_sfx = Some(25);
            }
        }

        // ── Entity 2: SpinningTopHat ──────────────────────────────────
        EntityKind::SpinningTopHat { .. } => {
            let Some(e) = game.entities.get_mut(idx) else {
                return result;
            };
            let frames_alive = e.frames_alive;
            e.x += 2.0 * p8_cos(frames_alive as f32 / 50.0);
        }

        // ── Entity 3: Bunny ───────────────────────────────────────────
        EntityKind::Bunny => {
            let Some(e) = game.entities.get_mut(idx) else {
                return result;
            };
            e.vy += 0.1;
        }

        // ── Entity 4: Curtains ────────────────────────────────────────
        EntityKind::Curtains { anim, .. } => {
            let Some(e) = game.entities.get_mut(idx) else {
                return result;
            };
            let dc = e.default_counter;
            let mut amt = 62.0 * ease_out_in(dc as f32 / 100.0);
            if anim != CurtainAnim::Open {
                amt = 62.0 - amt;
            }
            if let EntityKind::Curtains {
                ref mut amount_closed,
                ..
            } = e.kind
            {
                *amount_closed = amt;
            }
        }

        // ── Entity 5: Screen ──────────────────────────────────────────
        EntityKind::Screen(_) => {
            update_screen(game, idx);
        }

        // ── Entity 6: TitleScreen ─────────────────────────────────────
        EntityKind::TitleScreen(ref sd) => {
            if sd.is_active {
                game.hard_mode = false;
            }
            let was_active = sd.is_active;
            update_screen(game, idx);
            // Hard mode toggle: btnp(left) when active
            if was_active && game.btnp(0) {
                // Only allow hard mode if there's a high score (starting_phase > 0)
                if game.starting_phase > 0 {
                    game.hard_mode = true;
                    game.score_data_index = 2;
                    game.time_data_index = 3;
                    // Slide off and activate
                    slide(game, idx, -1);
                    if let Some(e) = game.entities.get_mut(idx)
                        && let EntityKind::TitleScreen(ref mut sd) = e.kind
                    {
                        sd.is_active = false;
                    }
                    on_activated(game, idx, EntityKind::TitleScreen(ScreenData::default()));
                }
            }
        }

        // ── Entity 7: CreditScreen ───────────────────────────────────
        EntityKind::CreditScreen(_) => {
            update_screen(game, idx);
        }

        // ── Entity 8: VictoryScreen ──────────────────────────────────
        EntityKind::VictoryScreen(_) => {
            update_screen(game, idx);
        }

        // ── Entity 9: GameOverScreen ─────────────────────────────────
        EntityKind::GameOverScreen(_) => {
            // Source: `self:check_for_activation()` runs first, so a
            // press on the exact activation frame is checked against the
            // freshly-updated `is_active`, not a pre-update snapshot.
            update_screen(game, idx);
            let is_active = game
                .entities
                .get(idx)
                .and_then(|e| match &e.kind {
                    EntityKind::GameOverScreen(sd) => Some(sd.is_active),
                    _ => None,
                })
                .unwrap_or(false);
            // Give up: btnp(left) to return to menu
            if is_active && game.btnp(0) {
                // Source: `self.is_active=music(37)` — music() returns
                // nothing, so this doubles as `is_active=false`. Without
                // it the "press / or" prompt keeps blinking forever since
                // it's drawn at fixed screen coordinates, not tied to the
                // entity's (sliding-off) position.
                if let Some(e) = game.entities.get_mut(idx)
                    && let EntityKind::GameOverScreen(ref mut sd) = e.kind
                {
                    sd.is_active = false;
                }
                slide(game, idx, -1);
                if let Some(ph_idx) = game.player_health {
                    slide(game, ph_idx, -1);
                }
                if let Some(pf_idx) = game.player_figment {
                    slide(game, pf_idx, -1);
                }
                game.game_over = false;
                game.game_over_score_taken = false;
                game.is_paused = true;
                game.show_title_screen(-1);
            }
        }

        // ── Entity 10: PlayerFigment ─────────────────────────────────
        EntityKind::PlayerFigment { .. } => {
            // No update logic (draw only)
        }

        // ── Entity 11: Player ─────────────────────────────────────────
        EntityKind::Player(_) => {
            // Player update is driven by player_update() with input;
            // dispatched separately from the game loop with PlayerInput.
            // Skip velocity since player handles its own movement.
            result.skip_velocity = true;
        }

        // ── Entity 12: PlayerHealth ──────────────────────────────────
        EntityKind::PlayerHealth { .. } => {
            if counter_reached_zero {
                let Some(e) = game.entities.get_mut(idx) else {
                    return result;
                };
                if let EntityKind::PlayerHealth { ref mut anim, .. } = e.kind {
                    *anim = PlayerHealthAnim::None;
                }
            }
        }

        // ── Entity 13: BossHealth ────────────────────────────────────
        EntityKind::BossHealth { .. } => {
            let Some(e) = game.entities.get_mut(idx) else {
                return result;
            };
            let dc = e.default_counter;
            if let EntityKind::BossHealth {
                ref mut health,
                ref mut rainbow_frames,
                ..
            } = e.kind
            {
                decrement_counter_prop(rainbow_frames);
                if dc > 0 {
                    *health -= 1;
                }
            }
        }

        // ── Entity 14: MagicTileSpawn ────────────────────────────────
        EntityKind::MagicTileSpawn => {
            if game
                .entities
                .get(idx)
                .is_some_and(|e| e.frames_to_death == 10)
            {
                game.pending_sfx = Some(8);
            }
        }

        // ── Entity 15: MagicTile ─────────────────────────────────────
        EntityKind::MagicTile { .. } => {
            // Check if player is on this tile
            let tile_col;
            let tile_row;
            {
                let Some(e) = game.entities.get(idx) else {
                    return result;
                };
                tile_col = e.col();
                tile_row = e.row();
            }
            let occupant = get_tile_occupant(&game.entities, tile_col, tile_row);
            if occupant.is_some() && occupant != Some(idx) {
                let Some(e) = game.entities.get_mut(idx) else {
                    return result;
                };
                e.die();
                game.spawn_magic_tile(10);
            }
        }

        // ── Entity 16: PlayerReflection ──────────────────────────────
        EntityKind::PlayerReflection(_) => {
            // Copy player position mirrored
            update_player_reflection(game, idx);
            result.skip_velocity = true;
        }

        // ── Entity 17: PlayingCard ───────────────────────────────────
        EntityKind::PlayingCard { .. } => {
            // No update logic (velocity and frames_to_death handle it)
        }

        // ── Entity 18: FlowerPatch ───────────────────────────────────
        EntityKind::FlowerPatch { .. } => {
            if counter_reached_zero {
                let Some(e) = game.entities.get_mut(idx) else {
                    return result;
                };
                if let EntityKind::FlowerPatch { .. } = e.kind {
                    e.hitbox_channel = 0;
                }
            }
        }

        // ── Entity 19: Coin ──────────────────────────────────────────
        EntityKind::Coin { .. } => {
            // No per-frame update (draw uses frames_alive for animation)
        }

        // ── Entity 20: CoinSlam ──────────────────────────────────────
        EntityKind::CoinSlam { .. } => {
            let Some(e) = game.entities.get(idx) else {
                return result;
            };
            if e.frames_alive > 1 {
                let Some(e) = game.entities.get_mut(idx) else {
                    return result;
                };
                e.hitbox_channel = 0;
            }
        }

        // ── Entity 21: Particle ──────────────────────────────────────
        EntityKind::Particle { .. } => {
            let Some(e) = game.entities.get_mut(idx) else {
                return result;
            };
            if let EntityKind::Particle {
                ref mut prev_x,
                ref mut prev_y,
                gravity,
                friction,
                ..
            } = e.kind
            {
                *prev_x = e.x;
                *prev_y = e.y;
                e.vy += gravity;
                e.vx *= friction;
                e.vy *= friction;
            }
        }

        // ── Entity 22: MagicMirror ───────────────────────────────────
        EntityKind::MagicMirror(_) => {
            update_boss(game, idx);
        }

        // ── Entity 23: MagicMirrorReflection ─────────────────────────
        EntityKind::MagicMirrorReflection(_) => {
            update_boss(game, idx);
        }

        // ── Entity 24: MagicMirrorHand ───────────────────────────────
        EntityKind::MagicMirrorHand { .. } => {
            update_hand(game, idx);
        }

        // ── Entity 25: MirrorLaser ───────────────────────────────────
        EntityKind::MirrorLaser { parent, .. } => {
            // Track parent x position (PICO-8: self.x = self.parent.x)
            if let Some(pi) = parent {
                let parent_x = game.entities.get(pi).map_or(40.0, |e| e.x);
                let Some(e) = game.entities.get_mut(idx) else {
                    return result;
                };
                e.x = parent_x;
            }
            // Laser hitbox comes from entity class flags at spawn. Source
            // does not delay activation.
        }

        // ── Entity 26: Heart ─────────────────────────────────────────
        EntityKind::Heart { .. } => {
            // No update logic (pickup handled via hurtbox)
        }

        // ── Entity 27: Poof ──────────────────────────────────────────
        EntityKind::Poof => {
            // No update (draw-only, dies via frames_to_death)
        }

        // ── Entity 28: Pain ──────────────────────────────────────────
        EntityKind::Pain { .. } => {
            // No update (draw-only, dies via frames_to_death)
        }

        // ── Entity 29: Points ────────────────────────────────────────
        EntityKind::Points { .. } => {
            // vy=-0.5 set at spawn, no update logic
        }
    }

    result
}

// ── Screen activation ───────────────────────────────────────────────────

/// Check and handle screen activation (shared by Screen, TitleScreen,
/// CreditScreen, VictoryScreen, GameOverScreen).
/// Matches PICO-8 `screen:check_for_activation()`.
#[no_panic]
fn update_screen(game: &mut JustOneBossGame, idx: u8) {
    let Some(e) = game.entities.get_mut(idx) else {
        return;
    };

    // Decrement frames_until_active
    let is_active = match &mut e.kind {
        EntityKind::Screen(sd)
        | EntityKind::TitleScreen(sd)
        | EntityKind::CreditScreen(sd)
        | EntityKind::VictoryScreen(sd)
        | EntityKind::GameOverScreen(sd) => {
            if sd.frames_until_active > 0 {
                sd.frames_until_active -= 1;
                if sd.frames_until_active <= 0 {
                    sd.is_active = true;
                }
            }
            sd.is_active
        }
        _ => false,
    };

    // Save entity kind for on_activated dispatch (before mutation)
    let saved_kind = e.kind;

    // If active and player presses right → activate
    if is_active && game.btnp(1) {
        game.pending_sfx = Some(24);
        // Slide off screen
        slide(game, idx, 1);
        // Mark no longer active
        if let Some(e) = game.entities.get_mut(idx) {
            match &mut e.kind {
                EntityKind::Screen(sd)
                | EntityKind::TitleScreen(sd)
                | EntityKind::CreditScreen(sd)
                | EntityKind::VictoryScreen(sd)
                | EntityKind::GameOverScreen(sd) => {
                    sd.is_active = false;
                }
                _ => {}
            }
        }
        // Dispatch on_activated
        on_activated(game, idx, saved_kind);
    }
}

/// Dispatch on_activated for a screen entity.
#[no_panic]
fn on_activated(game: &mut JustOneBossGame, _idx: u8, kind: EntityKind) {
    match kind {
        // TitleScreen: start the game
        EntityKind::TitleScreen(_) => {
            game.pending_music = Some(0);
            game.pending_sfx = Some(9);
            game.score = if game.starting_phase > 0 { 40 } else { 0 };
            game.timer_seconds = 0;
            // Clear entities except title_screen and curtains
            for (i, e) in game.entities.iter_render_order() {
                if Some(i) != game.title_screen && Some(i) != game.curtains {
                    // Defer cleanup; we'll just let start_game handle spawning
                    let _ = e;
                }
            }
            game.start_game(game.starting_phase);
        }
        // CreditScreen: show title screen
        EntityKind::CreditScreen(_) => {
            super::game_flow::on_activated_credit(game);
        }
        // VictoryScreen: spawn credit screen and slide in
        EntityKind::VictoryScreen(_) => {
            super::game_flow::on_activated_victory(game);
        }
        // GameOverScreen: retry — same as title screen on_activated
        EntityKind::GameOverScreen(_) => {
            // Slide health bar and figment off screen
            if let Some(ph_idx) = game.player_health {
                slide(game, ph_idx, 1);
            }
            if let Some(pf_idx) = game.player_figment {
                slide(game, pf_idx, 1);
            }
            // Reset state: keep entities minimal
            game.score = if game.boss_phase <= 1 { 40 } else { 0 };
            if game.boss_phase <= 1 {
                game.timer_seconds = 0;
            }
            game.pending_sfx = Some(9);
            game.start_game(game.boss_phase);
        }
        _ => {}
    }
}

// ── Player reflection ───────────────────────────────────────────────────

/// Update player reflection by copying player position mirrored.
/// Matches PICO-8 `player_reflection:copy_player()`.
#[no_panic]
fn update_player_reflection(game: &mut JustOneBossGame, idx: u8) {
    let player_idx = match game.player {
        Some(pi) => pi,
        None => return,
    };

    // Read player data
    let (
        px,
        py,
        facing,
        step_frames,
        stun_frames,
        teeter_frames,
        bump_frames,
        inv_frames,
        frames_alive,
    ) = match game.entities.get(player_idx) {
        Some(pe) => (
            pe.x,
            pe.y,
            match &pe.kind {
                EntityKind::Player(pd) => pd.facing,
                _ => 0,
            },
            match &pe.kind {
                EntityKind::Player(pd) => pd.step_frames,
                _ => 0,
            },
            match &pe.kind {
                EntityKind::Player(pd) => pd.stun_frames,
                _ => 0,
            },
            match &pe.kind {
                EntityKind::Player(pd) => pd.teeter_frames,
                _ => 0,
            },
            pe.default_counter,
            pe.invincibility_frames,
            pe.frames_alive,
        ),
        None => return,
    };

    // Mirror x: reflection.x = 80 - player.x
    // Mirror facing: left<->right, up/down stay same
    let mirrored_facing = match facing {
        0 => 1, // left → right
        1 => 0, // right → left
        f => f, // up/down unchanged
    };

    let prev_col;
    let prev_row;
    {
        let re = match game.entities.get(idx) {
            Some(e) => e,
            None => return,
        };
        prev_col = re.col();
        prev_row = re.row();
    }

    // Apply mirrored position
    {
        let re = match game.entities.get_mut(idx) {
            Some(e) => e,
            None => return,
        };
        re.x = 80.0 - px;
        re.y = py;
        re.default_counter = bump_frames;
        re.invincibility_frames = inv_frames;
        re.frames_alive = frames_alive;

        if let EntityKind::PlayerReflection(ref mut pd) = re.kind {
            pd.facing = mirrored_facing;
            pd.step_frames = step_frames;
            pd.stun_frames = stun_frames;
            pd.teeter_frames = teeter_frames;
        }
    }

    // Check if reflection moved to a new tile and bumped into something
    let new_col;
    let new_row;
    {
        let Some(re) = game.entities.get(idx) else {
            return;
        };
        new_col = re.col();
        new_row = re.row();
    }

    if prev_col != new_col || prev_row != new_row {
        let refl_col;
        let refl_row;
        {
            let Some(re) = game.entities.get(idx) else {
                return;
            };
            refl_col = re.col();
            refl_row = re.row();
        }
        let occupant = get_tile_occupant(&game.entities, refl_col, refl_row);
        if let Some(occ_idx) = occupant
            && occ_idx != idx
        {
            // Bump the occupant
            entity_get_bumped(game, occ_idx);
            // Also check player's occupant
            if let Some(pe) = game.entities.get(player_idx) {
                let pc = pe.col();
                let pr = pe.row();
                let player_occ = get_tile_occupant(&game.entities, pc, pr);
                if let Some(po_idx) = player_occ
                    && po_idx != player_idx
                {
                    entity_get_bumped(game, po_idx);
                }
            }
            // Bump the player
            if let Some(pe) = game.entities.get_mut(player_idx) {
                let (freeze, shake) = super::player::player_bump(pe);
                game.freeze_and_shake_screen(freeze, shake);
            }
            // Re-copy player
            if let Some(pe) = game.entities.get(player_idx) {
                let new_px = pe.x;
                let new_py = pe.y;
                if let Some(re) = game.entities.get_mut(idx) {
                    re.x = 80.0 - new_px;
                    re.y = new_py;
                }
            }
        }
    }
}

// ── Boss update ─────────────────────────────────────────────────────────

/// Per-frame update for boss entities (MagicMirror / MagicMirrorReflection).
/// Matches PICO-8 `magic_mirror:update()`.
#[no_panic]
fn update_boss(game: &mut JustOneBossGame, idx: u8) {
    let Some(e) = game.entities.get_mut(idx) else {
        return;
    };
    let frames_alive = e.frames_alive;

    // Idle bobbing multiplier
    calc_idle_mult(e, frames_alive, 2);

    // Rainbow shake effect
    if let Some(bh_idx) = game.boss_health
        && let Some(bh) = game.entities.get(bh_idx)
        && let EntityKind::BossHealth { rainbow_frames, .. } = &bh.kind
        && *rainbow_frames > 12
    {
        let sf = game.scene_frame;
        let Some(e) = game.entities.get_mut(idx) else {
            return;
        };
        e.draw_offset_x += (sf % 2 * 2 - 1) as f32;
    }
}

/// Per-frame update for hand entities.
/// Matches PICO-8 `magic_mirror_hand:update()`.
#[no_panic]
fn update_hand(game: &mut JustOneBossGame, idx: u8) {
    let Some(e) = game.entities.get_mut(idx) else {
        return;
    };
    let frames_alive = e.frames_alive;

    // Idle bobbing
    calc_idle_mult(e, frames_alive, 3);
}

/// Calculate idle bobbing multiplier.
/// Matches PICO-8 `calc_idle_mult(entity, f, n)`:
///   `idle_mult = mid(0, idle_mult + ternary(is_idle, 0.05, -0.05), 1)`
///   `draw_offset_x = idle_mult * 3 * sin(f/64)`
///   `draw_offset_y = idle_mult * n * sin(f/32)`
#[no_panic]
fn calc_idle_mult(e: &mut Entity, f: i32, n: i32) {
    let delta = if e.is_idle { 0.05 } else { -0.05 };
    e.idle_mult = (e.idle_mult + delta).clamp(0.0, 1.0);
    let ff = f as f32;
    e.draw_offset_x = e.idle_mult * 3.0 * p8_sin(ff / 64.0);
    e.draw_offset_y = e.idle_mult * n as f32 * p8_sin(ff / 32.0);
}

// ── On-hurt dispatch ────────────────────────────────────────────────────

/// Dispatch on_hurt for the victim entity.
/// `attacker` is the entity that hit the victim.
#[no_panic]
pub fn on_hurt(game: &mut JustOneBossGame, victim: u8, _attacker: u8) {
    let kind = match game.entities.get(victim) {
        Some(e) => e.kind,
        None => return,
    };

    match kind {
        // Player hurt by enemy
        EntityKind::Player(_) => {
            // Spawn pain effect
            if let Some(ve) = game.entities.get(victim) {
                let px = ve.x;
                let py = ve.y;
                let pain = Entity::new(28, px, py, EntityKind::Pain { dir: 1 });
                game.entities.spawn(pain);
            }
            super::player::player_get_hurt(game);
        }

        // Player reflection hurt — redirect to player
        EntityKind::PlayerReflection(_) => {
            if let Some(ve) = game.entities.get(victim) {
                let px = ve.x;
                let py = ve.y;
                let pain = Entity::new(28, px, py, EntityKind::Pain { dir: 1 });
                game.entities.spawn(pain);
            }
            // Hurt the actual player
            super::player::player_get_hurt(game);
            // Re-copy player to reflection
            update_player_reflection(game, victim);
        }

        // Magic tile collected
        EntityKind::MagicTile { .. } => {
            on_hurt_magic_tile(game, victim);
        }

        // Heart pickup
        EntityKind::Heart { .. } => {
            on_hurt_heart(game, victim);
        }

        // Default: just mark finished
        _ => {
            if let Some(e) = game.entities.get_mut(victim) {
                e.die();
            }
        }
    }
}

// ── Get-bumped dispatch ─────────────────────────────────────────────────

/// Dispatch get_bumped for the entity at `idx`.
/// Called when the player (or reflection) steps onto the entity's tile.
/// Only coins have a get_bumped handler — they lose 1 health and die at 0.
#[no_panic]
pub fn get_bumped(game: &mut JustOneBossGame, idx: u8) {
    let kind = match game.entities.get(idx) {
        Some(e) => e.kind,
        None => return,
    };

    if let EntityKind::Coin { health, .. } = kind {
        let new_health = health - 1;
        let mut died = false;
        if let Some(e) = game.entities.get_mut(idx) {
            if let EntityKind::Coin { ref mut health, .. } = e.kind {
                *health = new_health;
            }
            if new_health <= 0 {
                e.die();
                died = true;
            }
        }
        if died {
            game.cancel_entity_promises(idx);
        }
    }
}

// ── On-death dispatch ───────────────────────────────────────────────────

/// Dispatch on_death for entity at index `idx`.
/// Called when frames_to_death reaches 0 or entity.die() is called.
#[no_panic]
pub fn on_death(game: &mut JustOneBossGame, idx: u8) {
    let kind = match game.entities.get(idx) {
        Some(e) => e.kind,
        None => return,
    };

    match kind {
        // MagicTileSpawn → spawn actual MagicTile + particles
        EntityKind::MagicTileSpawn => {
            let Some(e) = game.entities.get(idx) else {
                return;
            };
            let x = e.x;
            let y = e.y;
            game.freeze_and_shake_screen(0, 1);
            let mut tile = Entity::new(
                15,
                x,
                y,
                EntityKind::MagicTile {
                    occupies_tile: false,
                },
            );
            tile.hurtbox_channel = 2;
            // See `pending_magic_tile`'s own doc comment: if the pool is
            // full right here, this windup entity is about to be removed
            // (its own death is already what triggered this dispatch) and
            // no real `MagicTile` ever appeared — queue a short retry
            // (restart the windup) rather than silently losing the whole
            // pickup chain for the rest of the fight.
            if game.entities.spawn(tile).is_none() {
                game.pending_magic_tile = Some(10);
            }
            game.spawn_particle_burst(x, y, 0.0, 4, 16, 4.0);
        }

        // MagicMirror → kill hands
        EntityKind::MagicMirror(bd) | EntityKind::MagicMirrorReflection(bd) => {
            if let Some(lh) = bd.left_hand
                && let Some(e) = game.entities.get_mut(lh)
            {
                e.die();
            }
            if let Some(rh) = bd.right_hand
                && let Some(e) = game.entities.get_mut(rh)
            {
                e.die();
            }
        }

        // Coin → particles + sfx
        EntityKind::Coin { .. } => {
            let Some(e) = game.entities.get(idx) else {
                return;
            };
            let x = e.x;
            let y = e.y;
            game.spawn_particle_burst(x, y, 0.0, 6, 6, 4.0);
            game.pending_sfx = Some(21);
        }

        _ => {}
    }
}

// ── Get bumped ──────────────────────────────────────────────────────────

/// Handle entity being bumped by player stepping onto its tile.
/// Matches PICO-8 `entity:get_bumped()`.
#[no_panic]
pub fn entity_get_bumped(game: &mut JustOneBossGame, idx: u8) {
    let kind = match game.entities.get(idx) {
        Some(e) => e.kind,
        None => return,
    };

    // Coin loses health when bumped
    if let EntityKind::Coin { .. } = kind {
        let mut died = false;
        let Some(e) = game.entities.get_mut(idx) else {
            return;
        };
        if let EntityKind::Coin { ref mut health, .. } = e.kind {
            *health -= 1;
            if *health <= 0 {
                e.die();
                died = true;
            }
        }
        if died {
            game.cancel_entity_promises(idx);
        }
    }
}

// ── Magic tile on_hurt ──────────────────────────────────────────────────

/// Handle magic tile collection.
/// Matches PICO-8 magic_tile `on_hurt`.
#[no_panic]
fn on_hurt_magic_tile(game: &mut JustOneBossGame, idx: u8) {
    game.freeze_and_shake_screen(2, 2);

    let (x, y, frames_alive) = {
        let Some(e) = game.entities.get_mut(idx) else {
            return;
        };
        e.hurtbox_channel = 0;
        e.frames_to_death = 6;
        let x = e.x;
        let y = e.y;
        let fa = e.frames_alive;
        (x, y, fa)
    };

    game.score_mult = (game.score_mult + 1).min(8);
    game.pending_sfx = Some(9);
    game.score += game.score_mult;

    // Spawn points
    let mut points = Entity::new(
        29,
        x,
        y - 7.0,
        EntityKind::Points {
            value: game.score_mult,
        },
    );
    points.vy = -0.5;
    game.entities.spawn(points);

    // Spawn particles that fly to boss health bar
    let health_change = if game.boss_phase == 0 { 12 } else { 6 };
    let color = if game.boss_phase >= 5 { 15 } else { 25 };
    let burst = game.spawn_particle_burst(x, y, 0.0, color, 16, 10.0);

    // Create promise sequences for particles flying to health bar
    let current_health = game.get_boss_health();
    for pi in 0..burst.len.min(health_change as usize) {
        let particle_idx = match burst.get(pi) {
            Some(idx) => idx,
            None => continue,
        };
        if let Some(pe) = game.entities.get_mut(particle_idx) {
            pe.frames_to_death = 300;
        }

        let target_x = 8.0 + ((current_health + pi as i32 + 1).min(60)) as f32;
        let actions = [
            super::promise::Action::Wait(7 + 2 * pi as i32),
            super::promise::Action::MoveTo {
                entity: particle_idx,
                x: target_x,
                y: -58.0,
                dur: 8,
                easing: Easing::EaseOut,
                anchors: None,
                relative: false,
            },
            super::promise::Action::Wait(1),
            super::promise::Action::AddBossHealth,
            super::promise::Action::Die {
                entity: particle_idx,
            },
        ];
        game.entity_promise_sequence(particle_idx, &actions);
    }

    // Spawn next magic tile if needed
    if health_change + current_health < 60 && game.boss_phase < 5 {
        let delay = if game.boss_phase < 1 { 100 } else { 120 };
        let grace = frames_alive.min(20);
        game.spawn_magic_tile(delay - grace);
    }
}

/// Handle heart pickup.
/// Matches PICO-8 heart `on_hurt` (player heals).
#[no_panic]
fn on_hurt_heart(game: &mut JustOneBossGame, idx: u8) {
    game.pending_sfx = Some(18);
    // PICO-8: spawn_particle_burst(self, 0, 6, 8, 4), then self:die().
    let (x, y) = game.entities.get(idx).map_or((0.0, 0.0), |e| (e.x, e.y));
    game.spawn_particle_burst(x, y, 0.0, 6, 8, 4.0);
    if let Some(e) = game.entities.get_mut(idx) {
        e.die();
    }

    // Heal player
    if let Some(phi) = game.player_health
        && let Some(e) = game.entities.get_mut(phi)
        && let EntityKind::PlayerHealth {
            ref mut hearts,
            ref mut anim,
            ..
        } = e.kind
    {
        *hearts = (*hearts + 1).min(4);
        *anim = PlayerHealthAnim::Gain;
        e.default_counter = 10;
    }
}

// ── Flower bloom ────────────────────────────────────────────────────────

/// Bloom a flower patch entity.
/// Matches PICO-8 `flower_patch:bloom()`.
#[no_panic]
pub fn flower_bloom(game: &mut JustOneBossGame, idx: u8) {
    let (x, y, parent_is_reflection, _dark_color, light_color) = match game.entities.get_mut(idx) {
        Some(e) => {
            e.frames_to_death = 15;
            e.default_counter = 4;
            e.hitbox_channel = 1;
            let x = e.x;
            let y = e.y;
            let parent = match e.kind {
                EntityKind::FlowerPatch { parent } => parent,
                _ => None,
            };
            if let Some(pe) = parent.and_then(|pi| game.entities.get(pi)) {
                match &pe.kind {
                    EntityKind::MagicMirror(bd) | EntityKind::MagicMirrorReflection(bd) => {
                        (x, y, bd.is_reflection, bd.dark_color, bd.light_color)
                    }
                    _ => (x, y, false, 14, 15),
                }
            } else {
                (x, y, false, 14, 15)
            }
        }
        None => return,
    };

    // Spawn 2 particles
    let color = if parent_is_reflection && game.hard_mode {
        light_color
    } else {
        8
    };
    for i in 0..2 {
        let vx = i as f32 - 0.5; // -0.5, 0.5 → i-1.5 for i in 1..=2 → -0.5, 0.5
        let vy = -1.0 - game.rnd(1.0);
        let ftd = 10 + game.rnd_int(0, 6);
        let mut particle = Entity::new(
            21,
            x,
            y - 2.0,
            EntityKind::Particle {
                color,
                gravity: 0.06,
                friction: 0.9,
                prev_x: x,
                prev_y: y - 2.0,
            },
        );
        particle.vx = vx;
        particle.vy = vy;
        particle.frames_to_death = ftd;
        game.entities.spawn(particle);
    }
}

// ── Slide (screen transition helper) ────────────────────────────────────

/// Slide an entity offscreen (used for screen transitions).
/// Matches PICO-8 `slide(entity, dir)`:
///   `entity:move(-dir*129, 0, 100, linear, {dir*70, 0, 0, 0}, true)`
/// `dir` defaults to 1 if not specified.
#[no_panic]
pub fn slide(game: &mut JustOneBossGame, idx: u8, dir: i32) {
    let d = if dir == 0 { 1 } else { dir };
    let e = match game.entities.get_mut(idx) {
        Some(e) => e,
        None => return,
    };
    let dx = -d as f32 * 129.0;
    let anchors = [d as f32 * 70.0, 0.0, 0.0, 0.0];
    e.start_move_relative(dx, 0.0, 100, Easing::Linear, Some(anchors));
}

// ── Helpers ─────────────────────────────────────────────────────────────

/// Get boss health value.
impl JustOneBossGame {
    #[no_panic]
    pub fn get_boss_health(&self) -> i32 {
        if let Some(bh_idx) = self.boss_health
            && let Some(bh) = self.entities.get(bh_idx)
            && let EntityKind::BossHealth { health, .. } = &bh.kind
        {
            return *health;
        }
        0
    }
}

// ── Tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::just_one_boss::entity::*;

    fn make_game() -> JustOneBossGame {
        JustOneBossGame::new(42)
    }

    #[test]
    fn bunny_gravity() {
        let mut g = make_game();
        let e = Entity::new(3, 10.0, 10.0, EntityKind::Bunny);
        let idx = g.entities.spawn(e).unwrap();
        g.entities.get_mut(idx).unwrap().frames_to_death = 0;
        assert_eq!(g.entities.get(idx).unwrap().vy, 0.0);

        update_entity(&mut g, idx, false);
        assert!((g.entities.get(idx).unwrap().vy - 0.1).abs() < 1e-6);
    }

    #[test]
    fn spinning_top_hat_oscillates() {
        let mut g = make_game();
        let e = Entity::new(2, 50.0, 10.0, EntityKind::SpinningTopHat { parent: None });
        let idx = g.entities.spawn(e).unwrap();
        let x0 = g.entities.get(idx).unwrap().x;
        update_entity(&mut g, idx, false);
        // x should change due to cos oscillation
        let x1 = g.entities.get(idx).unwrap().x;
        assert!((x1 - x0).abs() > 0.0);
    }

    #[test]
    fn particle_updates_prev_and_physics() {
        let mut g = make_game();
        let e = Entity::new(
            21,
            30.0,
            40.0,
            EntityKind::Particle {
                color: 7,
                gravity: 0.1,
                friction: 0.75,
                prev_x: 30.0,
                prev_y: 40.0,
            },
        );
        let idx = g.entities.spawn(e).unwrap();
        g.entities.get_mut(idx).unwrap().vx = 2.0;
        g.entities.get_mut(idx).unwrap().vy = 1.0;
        g.entities.get_mut(idx).unwrap().frames_to_death = 0;

        update_entity(&mut g, idx, false);

        let e = g.entities.get(idx).unwrap();
        if let EntityKind::Particle { prev_x, prev_y, .. } = &e.kind {
            assert_eq!(*prev_x, 30.0); // previous position saved
            assert_eq!(*prev_y, 40.0);
        }
        // vx *= friction: 2.0 * 0.75 = 1.5
        assert!((e.vx - 1.5).abs() < 1e-6);
        // vy = (1.0 + gravity) * friction = 1.1 * 0.75 = 0.825
        assert!((e.vy - 0.825).abs() < 1e-6);
    }

    #[test]
    fn coin_slam_disables_hitbox_after_frame_1() {
        let mut g = make_game();
        let mut e = Entity::new(20, 30.0, 20.0, EntityKind::CoinSlam { dir: 1 });
        e.hitbox_channel = 1;
        let idx = g.entities.spawn(e).unwrap();
        g.entities.get_mut(idx).unwrap().frames_to_death = 0;

        // Frame 0: hitbox stays
        g.entities.get_mut(idx).unwrap().frames_alive = 0;
        update_entity(&mut g, idx, false);
        assert_eq!(g.entities.get(idx).unwrap().hitbox_channel, 1);

        // Frame 2: hitbox disabled
        g.entities.get_mut(idx).unwrap().frames_alive = 2;
        update_entity(&mut g, idx, false);
        assert_eq!(g.entities.get(idx).unwrap().hitbox_channel, 0);
    }

    #[test]
    fn flower_counter_zero_disables_hitbox() {
        let mut g = make_game();
        let mut e = Entity::new(18, 30.0, 20.0, EntityKind::FlowerPatch { parent: None });
        e.hitbox_channel = 1;
        let idx = g.entities.spawn(e).unwrap();
        g.entities.get_mut(idx).unwrap().frames_to_death = 0;

        update_entity(&mut g, idx, true);
        assert_eq!(g.entities.get(idx).unwrap().hitbox_channel, 0);
    }

    #[test]
    fn coin_get_bumped_decrements_health() {
        let mut g = make_game();
        let e = Entity::new(
            19,
            30.0,
            20.0,
            EntityKind::Coin {
                health: 3,
                occupies_tile: true,
                target_x: 30.0,
                target_y: 20.0,
            },
        );
        let idx = g.entities.spawn(e).unwrap();

        entity_get_bumped(&mut g, idx);
        if let EntityKind::Coin { health, .. } = &g.entities.get(idx).unwrap().kind {
            assert_eq!(*health, 2);
        }

        entity_get_bumped(&mut g, idx);
        entity_get_bumped(&mut g, idx);
        // Should be dead now
        assert!(g.entities.get(idx).unwrap().finished);
    }

    #[test]
    fn magic_tile_spawn_on_death_creates_tile() {
        let mut g = make_game();
        let e = Entity::new(14, 25.0, 12.0, EntityKind::MagicTileSpawn);
        let idx = g.entities.spawn(e).unwrap();

        on_death(&mut g, idx);

        // Should have spawned a MagicTile + particles
        let mut found_tile = false;
        for i in 0..MAX_ENTITIES as u8 {
            if let Some(e) = g.entities.get(i) {
                if let EntityKind::MagicTile { .. } = e.kind {
                    assert!(!e.occupies_tile);
                    assert_eq!(e.hurtbox_channel, 2);
                    found_tile = true;
                }
            }
        }
        assert!(found_tile);
    }

    #[test]
    fn on_hurt_magic_tile_scores_and_spawns_points() {
        let mut g = make_game();
        g.spawn_boss_health();

        let e = Entity::new(
            15,
            25.0,
            12.0,
            EntityKind::MagicTile {
                occupies_tile: false,
            },
        );
        let idx = g.entities.spawn(e).unwrap();
        g.entities.get_mut(idx).unwrap().hurtbox_channel = 2;

        on_hurt_magic_tile(&mut g, idx);

        assert_eq!(g.score_mult, 1);
        assert_eq!(g.score, 1);

        // Should have spawned Points entity
        let mut found_points = false;
        for i in 0..MAX_ENTITIES as u8 {
            if let Some(e) = g.entities.get(i) {
                if let EntityKind::Points { value } = &e.kind {
                    assert_eq!(*value, 1);
                    found_points = true;
                }
            }
        }
        assert!(found_points);
    }

    #[test]
    fn on_hurt_heart_heals_player() {
        let mut g = make_game();
        g.spawn_player_health();
        // Reduce hearts to 2
        if let Some(phi) = g.player_health {
            if let Some(e) = g.entities.get_mut(phi) {
                if let EntityKind::PlayerHealth { ref mut hearts, .. } = e.kind {
                    *hearts = 2;
                }
            }
        }

        let heart = Entity::new(
            26,
            30.0,
            20.0,
            EntityKind::Heart {
                occupies_tile: true,
            },
        );
        let idx = g.entities.spawn(heart).unwrap();
        g.entities.get_mut(idx).unwrap().hurtbox_channel = 2;

        on_hurt_heart(&mut g, idx);

        assert!(g.entities.get(idx).unwrap().finished);
        let particle_count = (0..MAX_ENTITIES as u8)
            .filter(|&i| {
                g.entities
                    .get(i)
                    .is_some_and(|e| matches!(e.kind, EntityKind::Particle { color: 8, .. }))
            })
            .count();
        assert_eq!(particle_count, 6);

        if let Some(phi) = g.player_health {
            if let Some(e) = g.entities.get(phi) {
                if let EntityKind::PlayerHealth { hearts, anim, .. } = &e.kind {
                    assert_eq!(*hearts, 3);
                    assert_eq!(*anim, PlayerHealthAnim::Gain);
                }
            }
        }
    }

    #[test]
    fn boss_health_drains_on_counter() {
        let mut g = make_game();
        g.spawn_boss_health();
        let bhi = g.boss_health.unwrap();
        // Set health and counter
        if let Some(e) = g.entities.get_mut(bhi) {
            if let EntityKind::BossHealth { ref mut health, .. } = e.kind {
                *health = 30;
            }
            e.default_counter = 5;
        }

        update_entity(&mut g, bhi, false);

        if let EntityKind::BossHealth { health, .. } = &g.entities.get(bhi).unwrap().kind {
            assert_eq!(*health, 29);
        }
    }

    #[test]
    fn player_health_anim_clears_on_counter_zero() {
        let mut g = make_game();
        g.spawn_player_health();
        let phi = g.player_health.unwrap();
        if let Some(e) = g.entities.get_mut(phi) {
            if let EntityKind::PlayerHealth { ref mut anim, .. } = e.kind {
                *anim = PlayerHealthAnim::Lose;
            }
        }

        update_entity(&mut g, phi, true);

        if let EntityKind::PlayerHealth { anim, .. } = &g.entities.get(phi).unwrap().kind {
            assert_eq!(*anim, PlayerHealthAnim::None);
        }
    }

    #[test]
    fn idle_bobbing_calculates() {
        let mut e = Entity::new(27, 10.0, 20.0, EntityKind::Poof);
        e.is_idle = true;
        calc_idle_mult(&mut e, 30, 2);
        // Should have non-zero idle_mult after calculation
        // (sin(30/60) ≈ sin(0.5 turns) ≈ 0)
        // The exact value depends on sin, but draw_offset_y should be set
        assert!(e.idle_mult.abs() < 1.0); // bounded

        e.is_idle = false;
        calc_idle_mult(&mut e, 30, 2);
        assert_eq!(e.idle_mult, 0.0);
        assert_eq!(e.draw_offset_y, 0.0);
    }

    #[test]
    fn slide_moves_entity() {
        let mut g = make_game();
        let e = Entity::new(27, 50.0, 20.0, EntityKind::Poof);
        let idx = g.entities.spawn(e).unwrap();
        g.entities.get_mut(idx).unwrap().frames_to_death = 0;

        slide(&mut g, idx, 1);

        // Entity should have movement set
        assert!(g.entities.get(idx).unwrap().movement.is_some());
    }

    #[test]
    fn flower_bloom_spawns_particles() {
        let mut g = make_game();
        let e = Entity::new(18, 30.0, 20.0, EntityKind::FlowerPatch { parent: None });
        let idx = g.entities.spawn(e).unwrap();

        flower_bloom(&mut g, idx);

        let e = g.entities.get(idx).unwrap();
        assert_eq!(e.frames_to_death, 15);
        assert_eq!(e.default_counter, 4);
        assert_eq!(e.hitbox_channel, 1);

        // Should have spawned 2 particles
        let mut particle_count = 0;
        for i in 0..MAX_ENTITIES as u8 {
            if let Some(e) = g.entities.get(i) {
                if let EntityKind::Particle { .. } = e.kind {
                    particle_count += 1;
                }
            }
        }
        assert_eq!(particle_count, 2);
    }
}
