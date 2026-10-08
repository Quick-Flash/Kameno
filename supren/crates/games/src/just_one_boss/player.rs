/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Player entity logic — movement, collision, hurt/stun.
//!
//! The player moves on an 8×5 grid in 4-frame steps. Movement is
//! queued via `queue_step`, applied via `apply_step` (velocity per
//! frame), and validated after `apply_velocity` for boundary teeter
//! and obstacle bump.

use super::entity::{
    Easing, Entity, EntityIdx, EntityKind, PlayerData, PlayerHealthAnim, ScreenData,
};
use super::movement::get_tile_occupant;
use super::promise::Action;
use super::{JustOneBossGame, decrement_counter, decrement_counter_prop};
use supren_no_panic::no_panic;

// ── Direction constants ─────────────────────────────────────────────────

/// Direction indices matching PICO-8 btn() layout.
pub const DIR_LEFT: u8 = 0;
pub const DIR_RIGHT: u8 = 1;
pub const DIR_UP: u8 = 2;
pub const DIR_DOWN: u8 = 3;

/// Direction deltas: (dx, dy) for each direction.
pub const DIR_DELTAS: [(i32, i32); 4] = [
    (-1, 0), // left
    (1, 0),  // right
    (0, -1), // up
    (0, 1),  // down
];

// ── Player step/movement ────────────────────────────────────────────────

/// Helper: mutable PlayerData of a Player/PlayerReflection entity.
#[no_panic]
fn pd_mut(entity: &mut Entity) -> Option<&mut PlayerData> {
    match &mut entity.kind {
        EntityKind::Player(pd) | EntityKind::PlayerReflection(pd) => Some(pd),
        _ => None,
    }
}

/// Helper: PlayerData of a Player/PlayerReflection entity.
#[no_panic]
fn pd_ref(entity: &Entity) -> Option<&PlayerData> {
    match &entity.kind {
        EntityKind::Player(pd) | EntityKind::PlayerReflection(pd) => Some(pd),
        _ => None,
    }
}

/// Try to start a step in the given direction.
/// Returns `true` if the step was accepted.
/// Matches PICO-8 `player:step(dir)`.
#[no_panic]
pub fn player_step(entity: &mut Entity, dir: u8) -> bool {
    let dc = entity.default_counter;
    let Some(pd) = pd_mut(entity) else {
        return false;
    };
    if pd.step_dir.is_none() && pd.teeter_frames <= 0 && dc <= 0 && pd.stun_frames <= 0 {
        pd.facing = dir;
        pd.step_dir = Some(dir);
        pd.step_frames = 4;
        pd.next_step_dir = None;
        // TODO: sfx(29,1) when boss_health.health<=0 && boss_phase<=0 && !boss
        true
    } else {
        false
    }
}

/// Queue a step: if the step can't start immediately, save it as next_step_dir.
/// Matches PICO-8 `player:queue_step(dir)`.
#[no_panic]
pub fn player_queue_step(entity: &mut Entity, dir: u8) {
    if !player_step(entity, dir)
        && let Some(pd) = pd_mut(entity)
    {
        pd.next_step_dir = Some(dir);
    }
}

/// Apply current step velocity for one frame.
/// Handles step_frames countdown and chaining to next_step_dir.
/// Matches PICO-8 `player:apply_step()`.
#[no_panic]
pub fn player_apply_step(entity: &mut Entity) {
    let Some(&PlayerData {
        step_dir: Some(dir),
        step_frames: dist,
        ..
    }) = pd_ref(entity)
    else {
        return;
    };
    if dir > 1 {
        // up or down
        let sign = 2 * dir as i32 - 5; // up=-1, down=1
        let amount = if dist > 2 { dist - 1 } else { dist };
        entity.vy += (sign * amount) as f32;
    } else {
        // left or right
        entity.vx += (2 * dir as i32 * dist - dist) as f32;
    }

    let Some(pd) = pd_mut(entity) else {
        return;
    };
    pd.step_frames = decrement_counter(pd.step_frames);
    if pd.step_frames <= 0 {
        pd.step_dir = None;
        let next = pd.next_step_dir;
        // Chain to queued next step
        if let Some(next_dir) = next
            && player_step(entity, next_dir)
        {
            player_apply_step(entity);
        }
    }
}

/// Undo a step: snap back to previous grid position.
/// Matches PICO-8 `player:undo_step()`.
#[no_panic]
pub fn player_undo_step(entity: &mut Entity) {
    let Some(pd) = pd_mut(entity) else {
        return;
    };
    let prev_col = pd.prev_col;
    let prev_row = pd.prev_row;
    entity.x = 10.0 * prev_col as f32 - 5.0;
    entity.y = 8.0 * prev_row as f32 - 4.0;
    let Some(pd) = pd_mut(entity) else {
        return;
    };
    pd.step_frames = 0;
    pd.step_dir = None;
    pd.next_step_dir = None;
}

/// Bump reaction: undo step + set bump counter + screen shake.
/// Matches PICO-8 `player:bump()`.
/// Returns (freeze_frames, shake_frames) for freeze_and_shake_screen.
#[no_panic]
pub fn player_bump(entity: &mut Entity) -> (i32, i32) {
    // sfx(20,2) -- player bump (caller handles)
    player_undo_step(entity);
    entity.default_counter = 11;
    (0, 5) // (freeze, shake) for freeze_and_shake_screen
}

// ── Player update ───────────────────────────────────────────────────────

/// Input state for the current frame (which directions were just pressed).
#[derive(Clone, Copy, Debug, Default)]
pub struct PlayerInput {
    pub btnp: [bool; 4], // left, right, up, down
}

impl PlayerInput {
    #[no_panic]
    pub fn any_pressed(&self) -> bool {
        self.btnp.iter().any(|&b| b)
    }
}

/// Buffer player inputs during freeze frames.
/// Matches PICO-8 `player:check_inputs()` called during freeze.
#[no_panic]
pub fn player_check_inputs(game: &mut JustOneBossGame, input: &PlayerInput) {
    let player_idx = match game.player {
        Some(idx) => idx,
        None => return,
    };
    let e = match game.entities.get_mut(player_idx) {
        Some(e) => e,
        None => return,
    };
    for dir in 0..4u8 {
        if input.btnp[dir as usize] {
            player_queue_step(e, dir);
        }
    }
}

/// Full player update logic.
/// Returns `true` (skip apply_velocity, matching PICO-8).
///
/// This handles: counter decrements, input checking, step queuing,
/// movement application, boundary teeter, obstacle collision.
#[no_panic]
pub fn player_update(game: &mut JustOneBossGame, input: &PlayerInput) -> bool {
    let player_idx = match game.player {
        Some(idx) => idx,
        None => return true,
    };

    // Decrement stun/teeter counters
    {
        let e = match game.entities.get_mut(player_idx) {
            Some(e) => e,
            None => return true,
        };
        if let EntityKind::Player(ref mut pd) = e.kind {
            decrement_counter_prop(&mut pd.stun_frames);
            decrement_counter_prop(&mut pd.teeter_frames);
            if pd.stun_frames < 0 {
                e.render_layer = 5;
            }
        }
    }

    let had_step = game
        .entities
        .get(player_idx)
        .and_then(pd_ref)
        .is_some_and(|pd| pd.step_dir.is_some());

    // Check inputs
    {
        let Some(e) = game.entities.get_mut(player_idx) else {
            return true;
        };
        for dir in 0..4u8 {
            if input.btnp[dir as usize] {
                player_queue_step(e, dir);
            }
        }
    }

    // Apply delayed step from teetering or stun
    {
        let Some(e) = game.entities.get_mut(player_idx) else {
            return true;
        };
        let Some(pd) = pd_ref(e) else {
            return true;
        };
        let next = pd.next_step_dir;
        let has_step = pd.step_dir.is_some();
        if let Some(dir) = next
            && !has_step
        {
            player_step(e, dir);
        }
    }

    let started_tutorial_step = !had_step
        && game
            .entities
            .get(player_idx)
            .and_then(pd_ref)
            .is_some_and(|pd| pd.step_dir.is_some())
        && game.boss.is_none()
        && game.boss_phase <= 0
        && game.get_boss_health() <= 0;
    if started_tutorial_step {
        game.pending_sfx = Some(29);
    }

    // Save previous position, apply movement
    let (col, prev_col, prev_row) = {
        let Some(e) = game.entities.get_mut(player_idx) else {
            return true;
        };
        let pc = e.col();
        let pr = e.row();
        let Some(pd) = pd_mut(e) else {
            return true;
        };
        pd.prev_col = pc;
        pd.prev_row = pr;
        let stun = pd.stun_frames;
        if stun <= 0 {
            e.vx = 0.0;
            e.vy = 0.0;
            player_apply_step(e);
            e.apply_velocity();

            let col = e.col();
            let row = e.row();

            if pc != col || pr != row {
                // Teeter off edge
                if !(1..=8).contains(&col) || !(1..=5).contains(&row) {
                    player_undo_step(e);
                    if let Some(pd) = pd_mut(e) {
                        pd.teeter_frames = 11;
                    }
                    game.pending_sfx = Some(19);
                }
            }
            (e.col(), pc, pr)
        } else {
            (e.col(), pc, pr)
        }
    };

    // Check for obstacle collision (needs tile occupant query)
    let row = game.entities.get(player_idx).map_or(0, |e| e.row());
    if prev_col != col || prev_row != row {
        let occupant = get_tile_occupant(&game.entities, col, row);
        let has_reflection = game.player_reflection.is_some();
        let crossed_mirror = has_reflection && (prev_col < 5) != (col < 5);

        if occupant.is_some() || crossed_mirror {
            // Handle reflection copy + bump
            if let Some(refl_idx) = game.player_reflection {
                copy_player_to_reflection(game, player_idx, refl_idx);
                // Check if reflection's tile has an occupant to bump
                if let Some(re) = game.entities.get(refl_idx) {
                    let rc = re.col();
                    let rr = re.row();
                    if let Some(occ) = get_tile_occupant(&game.entities, rc, rr) {
                        super::supporting_entities::get_bumped(game, occ);
                    }
                }
            }

            // Bump the player
            let (freeze, shake) = match game.entities.get_mut(player_idx) {
                Some(e) => player_bump(e),
                None => (0, 0),
            };
            game.freeze_and_shake_screen(freeze, shake);
            game.pending_sfx = Some(20);

            // Bump the occupant
            if let Some(occ) = occupant {
                super::supporting_entities::get_bumped(game, occ);
            }

            // Post-bump reflection sync
            if let Some(refl_idx) = game.player_reflection {
                copy_player_to_reflection(game, player_idx, refl_idx);
            }
        }
    }

    true // skip apply_velocity in main loop (player handles it internally)
}

// ── Player reflection ───────────────────────────────────────────────────

/// Copy player state to the player reflection entity.
/// Matches PICO-8 `player_reflection:copy_player()`.
#[no_panic]
pub fn copy_player_to_reflection(game: &mut JustOneBossGame, player_idx: u8, refl_idx: u8) {
    // Read player state
    let (
        px,
        py,
        facing,
        step_frames,
        stun_frames,
        teeter_frames,
        default_counter,
        inv_frames,
        frames_alive,
    ) = {
        let pe = match game.entities.get(player_idx) {
            Some(e) => e,
            None => return,
        };
        let pd = match &pe.kind {
            EntityKind::Player(pd) => pd,
            _ => return,
        };
        (
            pe.x,
            pe.y,
            pd.facing,
            pd.step_frames,
            pd.stun_frames,
            pd.teeter_frames,
            pe.default_counter,
            pe.invincibility_frames,
            pe.frames_alive,
        )
    };

    // Mirror facing: left↔right, up/down stay same
    let mirrored_facing = match facing {
        0 => 1, // left → right
        1 => 0, // right → left
        f => f, // up/down unchanged
    };

    // Apply to reflection
    if let Some(re) = game.entities.get_mut(refl_idx) {
        re.x = 80.0 - px; // mirror x
        re.y = py;
        re.default_counter = default_counter;
        re.invincibility_frames = inv_frames;
        re.frames_alive = frames_alive;
        if let EntityKind::PlayerReflection(ref mut rpd) = re.kind {
            rpd.facing = mirrored_facing;
            rpd.step_frames = step_frames;
            rpd.stun_frames = stun_frames;
            rpd.teeter_frames = teeter_frames;
        }
    }
}

/// Player reflection update: copy player state and check for occupant collisions.
/// Matches PICO-8 `player_reflection:update()`.
#[no_panic]
pub fn player_reflection_update(game: &mut JustOneBossGame) -> bool {
    let refl_idx = match game.player_reflection {
        Some(idx) => idx,
        None => return true,
    };
    let player_idx = match game.player {
        Some(idx) => idx,
        None => return true,
    };

    // Save reflection's previous position
    let (prev_col, prev_row) = {
        let re = match game.entities.get(refl_idx) {
            Some(e) => e,
            None => return true,
        };
        (re.col(), re.row())
    };

    // Copy player to reflection
    copy_player_to_reflection(game, player_idx, refl_idx);

    // Check if reflection moved to an occupied tile
    let (new_col, new_row) = {
        let re = match game.entities.get(refl_idx) {
            Some(e) => e,
            None => return true,
        };
        (re.col(), re.row())
    };

    if prev_col != new_col || prev_row != new_row {
        let occupant = get_tile_occupant(&game.entities, new_col, new_row);
        if occupant.is_some() {
            // Bump reflection occupant
            if let Some(occ) = occupant {
                super::supporting_entities::get_bumped(game, occ);
            }
            // Bump player's occupant too
            if let Some(pe_occ) = get_tile_occupant(
                &game.entities,
                game.entities.get(player_idx).map_or(0, |e| e.col()),
                game.entities.get(player_idx).map_or(0, |e| e.row()),
            ) {
                super::supporting_entities::get_bumped(game, pe_occ);
            }
            let (freeze, shake) = {
                let pe = game.entities.get_mut(player_idx).unwrap();
                player_bump(pe)
            };
            game.freeze_and_shake_screen(freeze, shake);
            copy_player_to_reflection(game, player_idx, refl_idx);
        }
    }

    true // skip apply_velocity
}

// ── Player hurt ─────────────────────────────────────────────────────────

/// Player get_hurt logic.
/// Returns `true` if the player actually took damage (wasn't invincible).
/// Matches PICO-8 `player:get_hurt()`.
#[no_panic]
pub fn player_get_hurt(game: &mut JustOneBossGame) -> bool {
    let player_idx = match game.player {
        Some(idx) => idx,
        None => return false,
    };

    let already_invincible = game
        .entities
        .get(player_idx)
        .is_none_or(|e| e.invincibility_frames > 0);

    if already_invincible {
        return false;
    }

    game.pending_sfx = Some(17);
    game.freeze_and_shake_screen(6, 10);

    // Set player invincibility and stun
    if let Some(pe) = game.entities.get_mut(player_idx) {
        pe.render_layer = 11;
        pe.invincibility_frames = 60;
        if let EntityKind::Player(ref mut pd) = pe.kind {
            pd.stun_frames = 19;
        }
    }

    // Reset score multiplier
    game.score_mult = 0;

    // Decrement health
    let player_died = if let Some(bh_idx) = game.player_health {
        if let Some(bh) = game.entities.get_mut(bh_idx) {
            if let EntityKind::PlayerHealth {
                ref mut hearts,
                ref mut anim,
                ..
            } = bh.kind
            {
                *hearts -= 1;
                *anim = PlayerHealthAnim::Lose;
                bh.default_counter = 20;
                *hearts <= 0
            } else {
                false
            }
        } else {
            false
        }
    } else {
        false
    };

    if player_died {
        // Clear all promises
        game.promises.clear();
        game.is_paused = true;

        // Set player_health render_layer to 16 (above curtains)
        if let Some(ph_idx) = game.player_health
            && let Some(ph) = game.entities.get_mut(ph_idx)
        {
            ph.render_layer = 16;
        }

        // Spawn player_figment at player.x+23, player.y+65
        let (px, py) = game
            .entities
            .get(player_idx)
            .map_or((45.0, 20.0), |e| (e.x, e.y));
        let figment = Entity::new(
            10,
            px + 23.0,
            py + 65.0,
            EntityKind::PlayerFigment { dir: 1, color: 12 },
        );
        let figment_idx = game.entities.spawn(figment);
        game.player_figment = figment_idx;

        game.pending_music = Some(-1);

        // Spawn game_over_screen (entity 9)
        let gos = Entity::new(
            9,
            63.0,
            0.0,
            EntityKind::GameOverScreen(ScreenData {
                is_active: false,
                frames_until_active: 220,
            }),
        );
        game.entities.spawn(gos);

        // player_figment:promise_sequence(35, {"move",63,72,60})
        if let Some(fi) = figment_idx {
            let actions = [
                Action::Wait(35),
                Action::MoveTo {
                    entity: fi,
                    x: 63.0,
                    y: 72.0,
                    dur: 60,
                    easing: Easing::EaseOut,
                    anchors: None,
                    relative: false,
                },
            ];
            game.entity_promise_sequence(fi, &actions);
        }

        // curtains:set_anim() — close curtains
        super::game_flow::curtain_set_anim(game, super::entity::CurtainAnim::Close);

        // player_health:promise_sequence(35, music(35), 30, {"move",62.5,45,60,linear,{-60,10,-40,10}})
        if let Some(ph_idx) = game.player_health {
            let actions = [
                Action::Wait(35),
                Action::Music { track: 35 },
                Action::Wait(30),
                Action::MoveTo {
                    entity: ph_idx,
                    x: 62.5,
                    y: 45.0,
                    dur: 60,
                    easing: Easing::Linear,
                    anchors: Some([-60.0, 10.0, -40.0, 10.0]),
                    relative: false,
                },
            ];
            game.entity_promise_sequence(ph_idx, &actions);
        }

        // player:die()
        if let Some(pe) = game.entities.get_mut(player_idx) {
            pe.die();
        }

        // Signal game over to the UI layer
        game.game_over = true;
        game.is_paused = true;
    }

    true
}

// ── Spawn helpers ───────────────────────────────────────────────────────

impl JustOneBossGame {
    /// Spawn the player entity at the default grid position.
    /// Matches PICO-8 `spawn_entity(11)` with default x=45, y=20.
    #[no_panic]
    pub fn spawn_player(&mut self) -> EntityIdx {
        let pd = PlayerData {
            tertiary_color: 0, // PICO-8 sets it to 0, not 1
            ..Default::default()
        };
        let mut e = Entity::new(11, 45.0, 20.0, EntityKind::Player(pd));
        e.hurtbox_channel = 1; // player hurtbox
        let idx = self.entities.spawn(e);
        self.player = idx;
        idx
    }

    /// Spawn the player reflection entity.
    /// Matches PICO-8 `spawn_entity(16)`.
    #[no_panic]
    pub fn spawn_player_reflection(&mut self) -> EntityIdx {
        let player_idx = self.player?;

        let pd = PlayerData {
            primary_color: 11, // green — distinguishes the reflection from the player
            secondary_color: 3,
            tertiary_color: 3,
            ..Default::default()
        };

        let mut e = Entity::new(16, 0.0, 0.0, EntityKind::PlayerReflection(pd));
        e.hurtbox_channel = 1; // same as player
        let idx = self.entities.spawn(e);
        self.player_reflection = idx;

        // Copy initial position from player
        if let Some(refl_idx) = idx {
            copy_player_to_reflection(self, player_idx, refl_idx);
            // Poof effect
            if let Some(re) = self.entities.get(refl_idx) {
                self.spawn_poof(re.x, re.y, 0.0, 0.0);
            }
        }
        idx
    }

    /// Spawn the player health bar.
    /// Matches PICO-8 `spawn_entity(12)`.
    #[no_panic]
    pub fn spawn_player_health(&mut self) -> EntityIdx {
        let e = Entity::new(
            12,
            63.0,
            122.0,
            EntityKind::PlayerHealth {
                hearts: 4,
                visible: false,
                anim: PlayerHealthAnim::None,
            },
        );
        let idx = self.entities.spawn(e);
        self.player_health = idx;
        idx
    }
}

// ── Tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn make_player_entity() -> Entity {
        let mut pd = PlayerData::default();
        pd.tertiary_color = 0;
        let mut e = Entity::new(11, 45.0, 20.0, EntityKind::Player(pd));
        e.hurtbox_channel = 1;
        e.frames_to_death = 0;
        e
    }

    #[test]
    fn step_starts_movement() {
        let mut e = make_player_entity();
        assert!(player_step(&mut e, DIR_RIGHT));
        let pd = pd_ref(&e).unwrap();
        assert_eq!(pd.facing, DIR_RIGHT);
        assert_eq!(pd.step_dir, Some(DIR_RIGHT));
        assert_eq!(pd.step_frames, 4);
    }

    #[test]
    fn step_blocked_during_stun() {
        let mut e = make_player_entity();
        pd_mut(&mut e).unwrap().stun_frames = 5;
        assert!(!player_step(&mut e, DIR_LEFT));
    }

    #[test]
    fn step_blocked_during_teeter() {
        let mut e = make_player_entity();
        pd_mut(&mut e).unwrap().teeter_frames = 3;
        assert!(!player_step(&mut e, DIR_UP));
    }

    #[test]
    fn step_blocked_during_bump() {
        let mut e = make_player_entity();
        e.default_counter = 5;
        assert!(!player_step(&mut e, DIR_DOWN));
    }

    #[test]
    fn queue_step_saves_next() {
        let mut e = make_player_entity();
        player_step(&mut e, DIR_RIGHT);
        player_queue_step(&mut e, DIR_UP);
        assert_eq!(pd_ref(&e).unwrap().next_step_dir, Some(DIR_UP));
    }

    #[test]
    fn apply_step_right_velocity() {
        let mut e = make_player_entity();
        player_step(&mut e, DIR_RIGHT);
        // step_frames=4, dist=4: vx += 2*1*4 - 4 = 4
        e.vx = 0.0;
        player_apply_step(&mut e);
        assert_eq!(e.vx, 4.0);
        assert_eq!(pd_ref(&e).unwrap().step_frames, 3);
    }

    #[test]
    fn apply_step_left_velocity() {
        let mut e = make_player_entity();
        player_step(&mut e, DIR_LEFT);
        // step_frames=4, dist=4: vx += 2*0*4 - 4 = -4
        e.vx = 0.0;
        player_apply_step(&mut e);
        assert_eq!(e.vx, -4.0);
    }

    #[test]
    fn apply_step_up_velocity() {
        let mut e = make_player_entity();
        player_step(&mut e, DIR_UP);
        // step_frames=4, dir=2: sign=2*2-5=-1, dist=4>2 so amount=3: vy += -1*3 = -3
        e.vy = 0.0;
        player_apply_step(&mut e);
        assert_eq!(e.vy, -3.0);
    }

    #[test]
    fn apply_step_down_velocity() {
        let mut e = make_player_entity();
        player_step(&mut e, DIR_DOWN);
        // step_frames=4, dir=3: sign=2*3-5=1, dist=4>2 so amount=3: vy += 1*3 = 3
        e.vy = 0.0;
        player_apply_step(&mut e);
        assert_eq!(e.vy, 3.0);
    }

    #[test]
    fn undo_step_snaps_to_prev() {
        let mut e = make_player_entity();
        pd_mut(&mut e).unwrap().prev_col = 5;
        pd_mut(&mut e).unwrap().prev_row = 3;
        player_step(&mut e, DIR_RIGHT);
        player_undo_step(&mut e);
        assert_eq!(e.x, 45.0); // 10*5 - 5
        assert_eq!(e.y, 20.0); // 8*3 - 4
        assert_eq!(pd_ref(&e).unwrap().step_frames, 0);
        assert!(pd_ref(&e).unwrap().step_dir.is_none());
    }

    #[test]
    fn bump_sets_counter_and_returns_shake() {
        let mut e = make_player_entity();
        pd_mut(&mut e).unwrap().prev_col = 5;
        pd_mut(&mut e).unwrap().prev_row = 3;
        let (freeze, shake) = player_bump(&mut e);
        assert_eq!(freeze, 0);
        assert_eq!(shake, 5);
        assert_eq!(e.default_counter, 11);
    }

    #[test]
    fn spawn_player_sets_defaults() {
        let mut g = JustOneBossGame::new(1);
        let idx = g.spawn_player().unwrap();
        let e = g.entities.get(idx).unwrap();
        assert_eq!(e.x, 45.0);
        assert_eq!(e.y, 20.0);
        assert_eq!(e.hurtbox_channel, 1);
        assert!(g.player == Some(idx));
    }

    #[test]
    fn spawn_player_health_defaults() {
        let mut g = JustOneBossGame::new(1);
        let idx = g.spawn_player_health().unwrap();
        let e = g.entities.get(idx).unwrap();
        if let EntityKind::PlayerHealth { hearts, .. } = e.kind {
            assert_eq!(hearts, 4);
        } else {
            panic!("wrong kind");
        }
    }

    fn assert_edge_teeter(x: f32, y: f32, dir: usize) {
        let mut g = JustOneBossGame::new(1);
        let idx = g.spawn_player().unwrap();
        let e = g.entities.get_mut(idx).unwrap();
        e.x = x;
        e.y = y;

        let mut input = PlayerInput::default();
        input.btnp[dir] = true;
        let mut teetered = false;
        for _ in 0..4 {
            player_update(&mut g, &input);
            input.btnp[dir] = false;
            if pd_ref(g.entities.get(idx).unwrap()).unwrap().teeter_frames > 0 {
                teetered = true;
                break;
            }
        }
        assert!(teetered);
        assert_eq!(g.entities.get(idx).unwrap().x, x);
        assert_eq!(g.entities.get(idx).unwrap().y, y);
    }

    #[test]
    fn right_edge_starts_teeter_animation() {
        assert_edge_teeter(75.0, 20.0, 1);
    }

    #[test]
    fn bottom_edge_starts_teeter_animation() {
        assert_edge_teeter(45.0, 36.0, 3);
    }

    #[test]
    fn game_over_screen_can_retry() {
        let mut g = JustOneBossGame::new(1);
        g.game_init();
        g.spawn_game_entities(1);
        let player = g.player.unwrap();
        let health = g.player_health.unwrap();
        if let EntityKind::PlayerHealth { hearts, .. } =
            &mut g.entities.get_mut(health).unwrap().kind
        {
            *hearts = 1;
        }
        assert!(player_get_hurt(&mut g));
        assert!(g.game_over);
        assert!(g.is_paused);

        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);
        for _ in 0..220 {
            g.update(&mut screen);
        }
        g.buttons = 1 << 1;
        g.update(&mut screen);
        g.buttons = 0;
        for _ in 0..36 {
            g.update(&mut screen);
        }

        assert!(!g.game_over);
        assert!(!g.is_paused);
        assert!(g.player.is_some());
        assert!(g.entities.get(player).is_some());
    }

    #[test]
    fn retry_while_boss_mid_attack_does_not_panic() {
        let mut g = JustOneBossGame::new(1);
        g.game_init();
        g.spawn_game_entities(4);

        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);

        // Run a while to let boss attacks / promises / coins / tiles spin up.
        for i in 0..400 {
            if i % 37 == 0 {
                g.buttons = 1 << (i % 4);
            } else {
                g.buttons = 0;
            }
            g.update(&mut screen);
        }

        // Kill the player mid-attack.
        let health = g.player_health.unwrap();
        if let EntityKind::PlayerHealth { hearts, .. } =
            &mut g.entities.get_mut(health).unwrap().kind
        {
            *hearts = 1;
        }
        assert!(player_get_hurt(&mut g));
        assert!(g.game_over);

        for i in 0..260 {
            g.buttons = if i == 220 { 1 << 1 } else { 0 };
            g.update(&mut screen);
        }

        // Retry a few times in a row to also catch entity/promise pool
        // exhaustion from leaked state across repeated retries.
        for _ in 0..3 {
            for i in 0..400 {
                if i % 37 == 0 {
                    g.buttons = 1 << (i % 4);
                } else {
                    g.buttons = 0;
                }
                g.update(&mut screen);
            }
            let health = g.player_health.unwrap();
            if let EntityKind::PlayerHealth { hearts, .. } =
                &mut g.entities.get_mut(health).unwrap().kind
            {
                *hearts = 1;
            }
            player_get_hurt(&mut g);
            for i in 0..260 {
                g.buttons = if i == 220 { 1 << 1 } else { 0 };
                g.update(&mut screen);
            }
        }
    }

    #[test]
    fn full_step_completes_in_4_frames() {
        let mut e = make_player_entity();
        let start_x = e.x;
        player_step(&mut e, DIR_RIGHT);

        // Simulate 4 frames of apply_step + apply_velocity
        for _ in 0..4 {
            e.vx = 0.0;
            e.vy = 0.0;
            player_apply_step(&mut e);
            e.apply_velocity();
        }

        // Should have moved exactly 10 pixels (one grid cell) right
        assert_eq!(e.x, start_x + 10.0);
        assert!(pd_ref(&e).unwrap().step_dir.is_none());
    }

    #[test]
    fn full_step_left_completes_in_4_frames() {
        let mut e = make_player_entity();
        let start_x = e.x;
        player_step(&mut e, DIR_LEFT);

        for _ in 0..4 {
            e.vx = 0.0;
            e.vy = 0.0;
            player_apply_step(&mut e);
            e.apply_velocity();
        }

        assert_eq!(e.x, start_x - 10.0);
    }

    #[test]
    fn full_step_up_completes_in_4_frames() {
        let mut e = make_player_entity();
        let start_y = e.y;
        player_step(&mut e, DIR_UP);

        for _ in 0..4 {
            e.vx = 0.0;
            e.vy = 0.0;
            player_apply_step(&mut e);
            e.apply_velocity();
        }

        assert_eq!(e.y, start_y - 8.0);
    }

    #[test]
    fn copy_player_mirrors_x() {
        let mut g = JustOneBossGame::new(1);
        g.spawn_player();
        g.spawn_player_reflection();

        let refl_idx = g.player_reflection.unwrap();
        let re = g.entities.get(refl_idx).unwrap();
        // Player at x=45, reflection at 80-45=35
        assert_eq!(re.x, 35.0);
    }
}
