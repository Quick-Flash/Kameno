/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Game flow logic: init, start_game, show_title_screen, screen callbacks,
//! spawn_reflection, and promise action dispatch integration.
//!
//! Matches PICO-8 `_init()`, `start_game(phase)`, `show_title_screen()`,
//! `spawn_reflection()`, and screen entity `on_activated` callbacks.

use super::entity::{
    CurtainAnim, Easing, Entity, EntityIdx, EntityKind, ScreenData,
};
use super::promise::{Action, ActionResult};
use super::supporting_entities::slide;
use super::JustOneBossGame;

// ── Init ────────────────────────────────────────────────────────────────

impl JustOneBossGame {
    /// Spawn the curtains entity.
    /// Matches PICO-8 `spawn_entity(4)`.
    pub fn spawn_curtains(&mut self) -> EntityIdx {
        let e = Entity::new(
            4,
            0.0,
            0.0,
            EntityKind::Curtains {
                amount_closed: 0.0,
                anim: CurtainAnim::None,
            },
        );
        let idx = self.entities.spawn(e);
        self.curtains = idx;
        idx
    }

    /// Spawn the title screen entity.
    /// Matches PICO-8 `spawn_entity(6)` with x=192.
    pub fn spawn_title_screen(&mut self) -> EntityIdx {
        let e = Entity::new(
            6,
            192.0,
            0.0,
            EntityKind::TitleScreen(ScreenData {
                is_active: false,
                frames_until_active: 5,
            }),
        );
        let idx = self.entities.spawn(e);
        self.title_screen = idx;
        idx
    }

    /// Game initialization — equivalent to PICO-8 `_init()`.
    /// Spawns curtains and title screen, starts menu music.
    pub fn game_init(&mut self) {
        // music(37) — menu music (handled by audio system)

        // starting_phase = max(starting_phase, ternary(dget(0) > 0, 1, 0))
        // For now, no cart data — starting_phase stays as set

        // Spawn starting entities
        self.spawn_title_screen();
        self.spawn_curtains();
    }

    /// Start the game at the given boss phase.
    /// Matches PICO-8 `start_game(phase)`.
    pub fn start_game(&mut self, phase: i32) {
        let curtain_idx = match self.curtains {
            Some(idx) => idx,
            None => return,
        };

        // Build curtain promise sequence:
        //   wait(35), set_anim("open"), then spawn entities
        let wait_frames = 35; // skip_title_screen would make this 0

        // Set up curtain animation via promise
        let actions = [
            Action::Wait(wait_frames),
            Action::SetCurtainAnim {
                entity: curtain_idx,
                anim: 1, // 1 = Open
            },
        ];
        let _curtain_promise = self.entity_promise_sequence(curtain_idx, &actions);

        // The inline function after set_anim("open") spawns entities:
        self.score_mult = 0;
        self.boss_phase = (phase - 1).max(0);
        self.is_paused = false;

        // Spawn player, health bars
        self.spawn_player();
        self.spawn_player_health();
        self.spawn_boss_health();

        // Clear named entity refs that get reset
        self.player_reflection = None;
        self.player_figment = None;
        self.boss = None;
        self.boss_reflection = None;

        if phase > 0 {
            // Spawn boss
            self.spawn_boss();
            if let Some(bi) = self.boss {
                if let Some(be) = self.entities.get_mut(bi) {
                    be.is_idle = false;
                    if let EntityKind::MagicMirror(ref mut bd) = be.kind {
                        bd.visible = true;
                    }
                }
            }
            if let Some(bhi) = self.boss_health {
                if let Some(bhe) = self.entities.get_mut(bhi) {
                    if let EntityKind::BossHealth { ref mut visible, .. } = bhe.kind {
                        *visible = true;
                    }
                }
            }

            // boss:promise_sequence(n, "intro")
            if let Some(bi) = self.boss {
                let intro_actions = [
                    Action::Wait(30),
                    Action::EntityMethod {
                        entity: bi,
                        method: super::promise::EntityMethod::Intro,
                    },
                ];
                self.entity_promise_sequence(bi, &intro_actions);
            }

            // Phase-specific setup
            if let Some(bi) = self.boss {
                if phase > 1 {
                    if let Some(be) = self.entities.get_mut(bi) {
                        if let EntityKind::MagicMirror(ref mut bd) = be.kind {
                            bd.is_wearing_top_hat = true;
                        }
                    }
                }
            }
            if phase > 3 {
                self.spawn_player_reflection();
            }
        } else {
            // Phase 0: spawn first magic tile
            self.spawn_magic_tile(150 + 30);
        }
    }

    /// Show the title screen (slide in from offscreen).
    /// Matches PICO-8 `show_title_screen(dir)`.
    pub fn show_title_screen(&mut self, dir: i32) {
        if let Some(tsi) = self.title_screen {
            // Position offscreen based on direction
            if let Some(e) = self.entities.get_mut(tsi) {
                e.x = if dir == -1 { -66.0 } else { 192.0 };
                if let EntityKind::TitleScreen(ref mut sd) = e.kind {
                    sd.frames_until_active = 115;
                }
            }
            slide(self, tsi, dir);
        }
        self.starting_phase = 1;
        self.score_data_index = 0;
        self.time_data_index = 1;
    }

    /// Spawn a boss reflection that slides into position.
    /// Matches PICO-8 `spawn_reflection(dx, ...)`.
    /// Returns the reflection entity index.
    pub fn spawn_reflection_at(&mut self, dx: Option<f32>) -> EntityIdx {
        let actual_dx = dx.unwrap_or_else(|| 20.0 * self.rnd_dir() as f32);

        let refl_idx = self.spawn_boss_reflection();
        let ri = match refl_idx {
            Some(idx) => idx,
            None => return None,
        };

        // Move reflection and its hands into position
        // PICO-8: reflection.left_hand:move(params), reflection.right_hand:move(params)
        // reflection:promise_sequence({"move", dx, 0, 15, ease_in, nil, true}, 1, ...)
        if let Some(re) = self.entities.get(ri) {
            if let EntityKind::MagicMirrorReflection(bd) = &re.kind {
                let lh = bd.left_hand;
                let rh = bd.right_hand;
                // Move hands
                if let Some(lhi) = lh {
                    if let Some(lhe) = self.entities.get_mut(lhi) {
                        lhe.start_move_relative(
                            actual_dx,
                            0.0,
                            15,
                            Easing::EaseIn,
                            None,
                        );
                    }
                }
                if let Some(rhi) = rh {
                    if let Some(rhe) = self.entities.get_mut(rhi) {
                        rhe.start_move_relative(
                            actual_dx,
                            0.0,
                            15,
                            Easing::EaseIn,
                            None,
                        );
                    }
                }
            }
        }

        // Move reflection body with promise sequence
        let move_action = Action::MoveTo {
            entity: ri,
            x: actual_dx,
            y: 0.0,
            dur: 15,
            easing: Easing::EaseIn,
            anchors: None,
            relative: true,
        };
        self.entity_promise_sequence(ri, &[move_action, Action::Wait(1)]);

        // sfx(30,2) — reflection spawn
        refl_idx
    }

    /// Dispatch all pending promise actions for this frame.
    /// Called from the update loop after promises.tick().
    pub fn dispatch_pending_actions(&mut self) {
        let pending = self.promises.pending_actions();
        // Copy indices to avoid borrow issues
        let mut indices = [0u8; super::MAX_PROMISES];
        let mut count = 0;
        for &pi in pending.iter() {
            indices[count] = pi;
            count += 1;
        }

        for i in 0..count {
            let promise_idx = indices[i];
            let action = match self.promises.get(promise_idx) {
                Some(p) => p.action,
                None => continue,
            };

            let result = super::boss_patterns::dispatch_action(self, action);

            match result {
                ActionResult::Done => {
                    self.promises.finish(promise_idx);
                }
                ActionResult::Wait(frames) => {
                    if let Some(p) = self.promises.get_mut(promise_idx) {
                        p.waiting = true;
                        p.frames_to_finish = frames;
                    }
                }
                ActionResult::Chain(_next_entity) => {
                    self.promises.finish(promise_idx);
                }
            }
        }
    }
}

// ── Screen on_activated callbacks ────────────────────────────────────────

/// Handle title screen activation (player pressed start).
/// Matches PICO-8 `title_screen:on_activated()`.
pub fn on_activated_title_screen(game: &mut JustOneBossGame) {
    // music(0) — "tutorial"
    // sfx(9,3) — game start
    game.score = if game.starting_phase > 0 { 40 } else { 0 };
    game.timer_seconds = 0;

    // entities = {title_screen, curtains} — keep only these, kill others
    // For now just reset entity state (full cleanup in Phase 10)

    game.start_game(game.starting_phase);
}

/// Handle game over screen activation (player pressed retry).
/// Matches PICO-8 `game_over_screen:on_activated()`.
pub fn on_activated_game_over(game: &mut JustOneBossGame) {
    // slide(player_health), slide(player_figment)
    if let Some(phi) = game.player_health {
        slide(game, phi, 1);
    }
    if let Some(pfi) = game.player_figment {
        slide(game, pfi, 1);
    }

    let bp = game.boss_phase;
    game.score = if bp <= 1 { 40 } else { 0 };

    // Set frames_to_death on existing entities being kept
    if let Some(phi) = game.player_health {
        if let Some(e) = game.entities.get_mut(phi) {
            e.frames_to_death = 100;
        }
    }
    if let Some(pfi) = game.player_figment {
        if let Some(e) = game.entities.get_mut(pfi) {
            e.frames_to_death = 100;
        }
    }

    if bp <= 1 {
        game.timer_seconds = 0;
    }
    // sfx(9,3) — game start
    game.start_game(bp);
}

/// Handle victory screen activation (player pressed continue).
/// Matches PICO-8 `victory_screen:on_activated()`.
pub fn on_activated_victory(game: &mut JustOneBossGame) {
    // Spawn credit screen and slide it in
    let e = Entity::new(
        7,
        192.0,
        0.0,
        EntityKind::CreditScreen(ScreenData {
            is_active: false,
            frames_until_active: 130,
        }),
    );
    let idx = game.entities.spawn(e);
    if let Some(ci) = idx {
        slide(game, ci, 1);
    }
}

/// Handle credit screen activation (player pressed continue).
/// Matches PICO-8 `credit_screen:on_activated()`.
pub fn on_activated_credit(game: &mut JustOneBossGame) {
    game.show_title_screen(1);
}

/// Handle game over "give up" (player pressed left on game over screen).
/// Matches PICO-8 game_over_screen left button handler.
pub fn on_game_over_give_up(game: &mut JustOneBossGame) {
    // music(37) — menu music

    if let Some(goi) = find_game_over_screen(game) {
        slide(game, goi, -1);
    }
    if let Some(phi) = game.player_health {
        slide(game, phi, -1);
    }
    if let Some(pfi) = game.player_figment {
        slide(game, pfi, -1);
    }
    game.show_title_screen(-1);
}

/// Find game over screen entity index.
fn find_game_over_screen(game: &JustOneBossGame) -> EntityIdx {
    for i in 0..super::MAX_ENTITIES as u8 {
        if let Some(e) = game.entities.get(i) {
            if let EntityKind::GameOverScreen(_) = e.kind {
                return Some(i);
            }
        }
    }
    None
}

// ── Curtain set_anim ────────────────────────────────────────────────────

/// Set curtain animation.
/// Matches PICO-8 `curtains:set_anim(anim)`.
pub fn curtain_set_anim(game: &mut JustOneBossGame, anim: CurtainAnim) {
    if let Some(ci) = game.curtains {
        if let Some(e) = game.entities.get_mut(ci) {
            if let EntityKind::Curtains {
                anim: ref mut a, ..
            } = e.kind
            {
                *a = anim;
            }
            e.default_counter = 100;
        }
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
    fn spawn_curtains_creates_entity() {
        let mut g = make_game();
        let idx = g.spawn_curtains().unwrap();
        let e = g.entities.get(idx).unwrap();
        if let EntityKind::Curtains { amount_closed, anim } = &e.kind {
            assert_eq!(*amount_closed, 0.0);
            assert_eq!(*anim, CurtainAnim::None);
        } else {
            panic!("wrong kind");
        }
        assert_eq!(g.curtains, Some(idx));
    }

    #[test]
    fn spawn_title_screen_creates_entity() {
        let mut g = make_game();
        let idx = g.spawn_title_screen().unwrap();
        let e = g.entities.get(idx).unwrap();
        assert_eq!(e.x, 192.0);
        if let EntityKind::TitleScreen(sd) = &e.kind {
            assert!(!sd.is_active);
            assert_eq!(sd.frames_until_active, 5);
        } else {
            panic!("wrong kind");
        }
        assert_eq!(g.title_screen, Some(idx));
    }

    #[test]
    fn game_init_spawns_starting_entities() {
        let mut g = make_game();
        g.game_init();
        assert!(g.title_screen.is_some());
        assert!(g.curtains.is_some());
        assert_eq!(g.entities.count(), 2);
    }

    #[test]
    fn start_game_phase_0_spawns_player_and_tile() {
        let mut g = make_game();
        g.game_init();
        g.start_game(0);

        assert!(g.player.is_some());
        assert!(g.player_health.is_some());
        assert!(g.boss_health.is_some());
        assert!(g.boss.is_none()); // No boss at phase 0
        assert_eq!(g.score_mult, 0);
        assert!(!g.is_paused);
    }

    #[test]
    fn start_game_phase_1_spawns_boss() {
        let mut g = make_game();
        g.game_init();
        g.start_game(1);

        assert!(g.player.is_some());
        assert!(g.boss.is_some());
        assert_eq!(g.boss_phase, 0); // phase-1
    }

    #[test]
    fn start_game_phase_4_spawns_reflection() {
        let mut g = make_game();
        g.game_init();
        g.start_game(4);

        assert!(g.player.is_some());
        assert!(g.boss.is_some());
        assert!(g.player_reflection.is_some());
    }

    #[test]
    fn show_title_screen_sets_position() {
        let mut g = make_game();
        g.game_init();
        g.show_title_screen(1);

        assert_eq!(g.starting_phase, 1);
        assert_eq!(g.score_data_index, 0);
        assert_eq!(g.time_data_index, 1);
    }

    #[test]
    fn curtain_set_anim_updates_state() {
        let mut g = make_game();
        g.spawn_curtains();

        curtain_set_anim(&mut g, CurtainAnim::Open);

        let ci = g.curtains.unwrap();
        let e = g.entities.get(ci).unwrap();
        if let EntityKind::Curtains { anim, .. } = &e.kind {
            assert_eq!(*anim, CurtainAnim::Open);
        }
        assert_eq!(e.default_counter, 100);
    }

    #[test]
    fn on_activated_title_starts_game() {
        let mut g = make_game();
        g.game_init();
        g.starting_phase = 0;

        on_activated_title_screen(&mut g);

        assert!(g.player.is_some());
        assert_eq!(g.score, 0);
        assert_eq!(g.timer_seconds, 0);
    }

    #[test]
    fn on_activated_victory_spawns_credit_screen() {
        let mut g = make_game();
        on_activated_victory(&mut g);

        let mut found = false;
        for i in 0..super::super::MAX_ENTITIES as u8 {
            if let Some(e) = g.entities.get(i) {
                if let EntityKind::CreditScreen(_) = e.kind {
                    found = true;
                }
            }
        }
        assert!(found);
    }

    #[test]
    fn spawn_reflection_creates_entity() {
        let mut g = make_game();
        g.game_init();
        g.start_game(1);

        let ri = g.spawn_reflection_at(Some(20.0));
        assert!(ri.is_some());
        assert!(g.boss_reflection.is_some());
    }

    #[test]
    fn dispatch_pending_actions_finishes_die_action() {
        let mut g = make_game();
        let e = Entity::new(27, 0.0, 0.0, EntityKind::Poof);
        let idx = g.entities.spawn(e).unwrap();
        g.entities.get_mut(idx).unwrap().frames_to_death = 0;

        // Start a Die action promise
        let p = g.entity_promise(idx, Action::Die { entity: idx });
        assert!(p.is_some());

        // Tick to start the promise, then dispatch
        g.promises.tick();
        g.dispatch_pending_actions();

        // Die action should have been dispatched and promise finished
        let pi = p.unwrap();
        assert!(g.promises.get(pi).map_or(true, |p| p.finished));
        assert!(g.entities.get(idx).unwrap().finished);
    }

    #[test]
    fn slide_creates_relative_movement() {
        let mut g = make_game();
        let e = Entity::new(27, 50.0, 20.0, EntityKind::Poof);
        let idx = g.entities.spawn(e).unwrap();
        g.entities.get_mut(idx).unwrap().frames_to_death = 0;

        slide(&mut g, idx, 1);

        let e = g.entities.get(idx).unwrap();
        assert!(e.movement.is_some());
    }
}
