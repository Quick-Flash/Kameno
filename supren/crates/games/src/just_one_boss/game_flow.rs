/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Game flow logic: init, start_game, show_title_screen, screen callbacks,
//! spawn_reflection, and promise action dispatch integration.
//!
//! Matches PICO-8 `_init()`, `start_game(phase)`, `show_title_screen()`,
//! `spawn_reflection()`, and screen entity `on_activated` callbacks.

use super::JustOneBossGame;
use super::entity::{CurtainAnim, Easing, Entity, EntityIdx, EntityKind, ScreenData};
use super::promise::Action;
use super::supporting_entities::slide;
use supren_no_panic::no_panic;

// ── Init ────────────────────────────────────────────────────────────────

impl JustOneBossGame {
    /// Spawn the curtains entity.
    /// Matches PICO-8 `spawn_entity(4)`.
    #[no_panic]
    pub fn spawn_curtains(&mut self) -> EntityIdx {
        let e = Entity::new(
            4,
            0.0,
            0.0,
            EntityKind::Curtains {
                amount_closed: 62.0,
                anim: CurtainAnim::None,
            },
        );
        let idx = self.entities.spawn(e);
        self.curtains = idx;
        idx
    }

    /// Spawn the title screen entity.
    /// Matches PICO-8 `spawn_entity(6)`, inheriting screen x=63.
    #[no_panic]
    pub fn spawn_title_screen(&mut self) -> EntityIdx {
        let e = Entity::new(
            6,
            63.0,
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
    #[no_panic]
    pub fn game_init(&mut self) {
        self.pending_music = Some(37);

        // starting_phase = max(starting_phase, ternary(dget(0) > 0, 1, 0))
        // dget(0) > 0 means a score was previously saved; best_score > 0 is
        // the equivalent here (set from persisted scores before game_init()).
        if self.best_score > 0 {
            self.starting_phase = self.starting_phase.max(1);
        }

        // Spawn starting entities
        self.spawn_title_screen();
        self.spawn_curtains();
        self.entities.sort_for_render();
    }

    /// Start the game at the given boss phase.
    /// Matches PICO-8 `start_game(phase)`.
    #[no_panic]
    pub fn start_game(&mut self, phase: i32) {
        self.game_over = false;
        self.game_over_score_taken = false;
        self.victory_score_taken = false;
        let curtain_idx = match self.curtains {
            Some(idx) => idx,
            None => return,
        };
        let title_idx = match self.title_screen {
            Some(idx) => idx,
            None => return,
        };

        self.promises.clear();
        self.entities.retain_two(curtain_idx, title_idx);
        self.player = None;
        self.player_health = None;
        self.player_reflection = None;
        self.player_figment = None;
        self.boss = None;
        self.boss_health = None;
        self.boss_reflection = None;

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
            Action::SpawnGameEntities { phase },
        ];
        self.entity_promise_sequence(curtain_idx, &actions);
    }

    #[no_panic]
    pub(crate) fn spawn_game_entities(&mut self, phase: i32) {
        self.score_mult = 0;
        self.boss_phase = (phase - 1).max(0);
        self.is_paused = false;

        // Spawn player, health bars
        self.spawn_player();
        self.spawn_player_health();
        self.spawn_boss_health();

        if phase > 0 {
            // Spawn boss
            self.spawn_boss();
            if let Some(bi) = self.boss
                && let Some(be) = self.entities.get_mut(bi)
            {
                be.is_idle = false;
                if let EntityKind::MagicMirror(ref mut bd) = be.kind {
                    bd.visible = true;
                }
            }
            if let Some(bhi) = self.boss_health
                && let Some(bhe) = self.entities.get_mut(bhi)
                && let EntityKind::BossHealth {
                    ref mut visible, ..
                } = bhe.kind
            {
                *visible = true;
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
            if let Some(bi) = self.boss
                && phase > 1
                && let Some(be) = self.entities.get_mut(bi)
                && let EntityKind::MagicMirror(ref mut bd) = be.kind
            {
                bd.is_wearing_top_hat = true;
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
    #[no_panic]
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
    #[no_panic]
    pub fn spawn_reflection_at(&mut self, dx: Option<f32>) -> EntityIdx {
        self.spawn_reflection_sequence(dx, &[])
    }

    #[no_panic]
    pub(crate) fn spawn_reflection_sequence(
        &mut self,
        dx: Option<f32>,
        trailing_actions: &[Action],
    ) -> EntityIdx {
        let actual_dx = dx.unwrap_or_else(|| 20.0 * self.rnd_dir() as f32);

        let refl_idx = self.spawn_boss_reflection();
        let ri = refl_idx?;

        // Move reflection and its hands into position
        // PICO-8: reflection.left_hand:move(params), reflection.right_hand:move(params)
        // reflection:promise_sequence({"move", dx, 0, 15, ease_in, nil, true}, 1, ...)
        if let Some(re) = self.entities.get(ri)
            && let EntityKind::MagicMirrorReflection(bd) = &re.kind
        {
            let lh = bd.left_hand;
            let rh = bd.right_hand;
            // Move hands
            if let Some(lhi) = lh
                && let Some(lhe) = self.entities.get_mut(lhi)
            {
                lhe.start_move_relative(actual_dx, 0.0, 15, Easing::EaseIn, None);
            }
            if let Some(rhi) = rh
                && let Some(rhe) = self.entities.get_mut(rhi)
            {
                rhe.start_move_relative(actual_dx, 0.0, 15, Easing::EaseIn, None);
            }
        }

        // Move reflection body with promise sequence
        let mut actions = [Action::Noop; 12];
        actions[0] = Action::MoveTo {
            entity: ri,
            x: actual_dx,
            y: 0.0,
            dur: 15,
            easing: Easing::EaseIn,
            anchors: None,
            relative: true,
        };
        actions[1] = Action::Wait(1);
        let count = trailing_actions.len().min(actions.len() - 2);
        for (target, source) in actions[2..2 + count]
            .iter_mut()
            .zip(&trailing_actions[..count])
        {
            *target = match *source {
                Action::EntityMethod { entity: 0, method } => {
                    Action::EntityMethod { entity: ri, method }
                }
                Action::SetExpression { entity: 0, expr } => {
                    Action::SetExpression { entity: ri, expr }
                }
                Action::Die { entity: 0 } => Action::Die { entity: ri },
                action => action,
            };
        }
        self.entity_promise_sequence(ri, &actions[..2 + count]);

        self.pending_sfx = Some(30);
        refl_idx
    }

    /// Dispatch all pending promise actions for this frame.
    /// Called from the update loop after promises.tick().
    #[no_panic]
    pub fn dispatch_pending_actions(&mut self) {
        // PICO-8 promise.finish() starts immediate children synchronously.
        // Continue dispatching until chain reaches real wait/move/child block.
        let mut dispatch_budget = super::MAX_PROMISES * 2;
        while dispatch_budget > 0 {
            let pending = self.promises.pending_actions();
            let promise_idx = match pending.iter().next() {
                Some(&idx) => idx,
                None => break,
            };
            let action = match self.promises.get(promise_idx) {
                Some(p) => p.action,
                None => break,
            };

            let result = super::boss_patterns::dispatch_action(self, action);
            self.promises.set_result(promise_idx, result);
            dispatch_budget -= 1;
        }
    }
}

// ── Screen on_activated callbacks ────────────────────────────────────────

/// Handle title screen activation (player pressed start).
/// Matches PICO-8 `title_screen:on_activated()`.
#[no_panic]
pub fn on_activated_title_screen(game: &mut JustOneBossGame) {
    game.pending_music = Some(0);
    game.pending_sfx = Some(9);
    game.score = if game.starting_phase > 0 { 40 } else { 0 };
    game.timer_seconds = 0;

    // entities = {title_screen, curtains} — keep only these, kill others
    // For now just reset entity state (full cleanup in Phase 10)

    game.start_game(game.starting_phase);
}

/// Handle game over screen activation (player pressed retry).
/// Matches PICO-8 `game_over_screen:on_activated()`.
#[no_panic]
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
    if let Some(phi) = game.player_health
        && let Some(e) = game.entities.get_mut(phi)
    {
        e.frames_to_death = 100;
    }
    if let Some(pfi) = game.player_figment
        && let Some(e) = game.entities.get_mut(pfi)
    {
        e.frames_to_death = 100;
    }

    if bp <= 1 {
        game.timer_seconds = 0;
    }
    game.pending_sfx = Some(9);
    game.start_game(bp);
}

/// Handle victory screen activation (player pressed continue).
/// Matches PICO-8 `victory_screen:on_activated()`.
#[no_panic]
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
#[no_panic]
pub fn on_activated_credit(game: &mut JustOneBossGame) {
    game.show_title_screen(1);
}

/// Handle game over "give up" (player pressed left on game over screen).
/// Matches PICO-8 game_over_screen left button handler.
#[no_panic]
pub fn on_game_over_give_up(game: &mut JustOneBossGame) {
    game.pending_music = Some(37);

    if let Some(goi) = find_game_over_screen(game) {
        slide(game, goi, -1);
    }
    if let Some(phi) = game.player_health {
        slide(game, phi, -1);
    }
    if let Some(pfi) = game.player_figment {
        slide(game, pfi, -1);
    }
    game.game_over = false;
    game.game_over_score_taken = false;
    game.is_paused = true;
    game.show_title_screen(-1);
}

/// Find game over screen entity index.
#[no_panic]
fn find_game_over_screen(game: &JustOneBossGame) -> EntityIdx {
    for i in 0..super::MAX_ENTITIES as u8 {
        if let Some(e) = game.entities.get(i)
            && let EntityKind::GameOverScreen(_) = e.kind
        {
            return Some(i);
        }
    }
    None
}

// ── Curtain set_anim ────────────────────────────────────────────────────

/// Set curtain animation.
/// Matches PICO-8 `curtains:set_anim(anim)`.
#[no_panic]
pub fn curtain_set_anim(game: &mut JustOneBossGame, anim: CurtainAnim) {
    if let Some(ci) = game.curtains
        && let Some(e) = game.entities.get_mut(ci)
    {
        if let EntityKind::Curtains {
            anim: ref mut a, ..
        } = e.kind
        {
            *a = anim;
        }
        e.default_counter = 100;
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

    fn finish_start_transition(game: &mut JustOneBossGame) {
        let mut state = crate::pico8::renderer::Pico8State::new();
        let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut state);
        for _ in 0..36 {
            game.update(&mut screen);
        }
    }

    #[test]
    fn spawn_curtains_creates_entity() {
        let mut g = make_game();
        let idx = g.spawn_curtains().unwrap();
        let e = g.entities.get(idx).unwrap();
        if let EntityKind::Curtains {
            amount_closed,
            anim,
        } = &e.kind
        {
            assert_eq!(*amount_closed, 62.0);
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
        assert_eq!(e.x, 63.0);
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

        assert!(g.player.is_none());
        finish_start_transition(&mut g);
        assert!(g.player.is_some());
        assert!(g.player_health.is_some());
        assert!(g.boss_health.is_some());
        assert!(g.boss.is_none()); // No boss at phase 0
        assert_eq!(g.score_mult, 0);
        assert!(!g.is_paused);
    }

    #[test]
    fn start_game_removes_previous_scene_and_resets_game_over() {
        let mut g = make_game();
        g.game_init();
        g.start_game(1);
        finish_start_transition(&mut g);
        let first_player = g.player.unwrap();
        g.entities.get_mut(first_player).unwrap().frames_alive = 99;
        g.game_over = true;
        g.game_over_score_taken = true;

        g.start_game(1);
        finish_start_transition(&mut g);

        assert!(!g.game_over);
        assert!(!g.game_over_score_taken);
        assert_eq!(g.entities.get(g.player.unwrap()).unwrap().frames_alive, 2);
        assert_eq!(g.entities.count(), 8);
    }

    #[test]
    fn start_game_phase_1_spawns_boss() {
        let mut g = make_game();
        g.game_init();
        g.start_game(1);
        finish_start_transition(&mut g);

        assert!(g.player.is_some());
        assert!(g.boss.is_some());
        assert_eq!(g.boss_phase, 0); // phase-1
    }

    #[test]
    fn start_game_phase_4_spawns_reflection() {
        let mut g = make_game();
        g.game_init();
        g.start_game(4);
        finish_start_transition(&mut g);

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

        assert!(g.player.is_none());
        finish_start_transition(&mut g);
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
