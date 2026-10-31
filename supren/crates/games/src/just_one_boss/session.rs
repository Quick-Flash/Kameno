/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Session lifecycle for Just One Boss — wraps `JustOneBossGame` with
//! pause handling, input routing, and the `Live` type the `GamesHost`
//! `ActiveGame` enum stores while this game is active.

use crate::host::{HostRequest, UpdateOutput};
use crate::input::ButtonAction;
use crate::input::GameControls;
use crate::plugin::CoreGame;
use crate::scores::{HighScores, ScoreEntry};
use crate::ui::MenuNav;
use supren_no_panic::no_panic;

use super::JustOneBossGame;
use super::entity::EntityKind;
use super::title_menu::{TitleMenuItem, title_menu_items};

#[derive(Default)]
pub struct JustOneBossPersisted {
    pub(crate) scores: HighScores,
    pub(crate) pending_score: Option<(ScoreEntry, bool)>,
}

impl JustOneBossPersisted {
    #[no_panic]
    pub fn set_scores(&mut self, scores: HighScores) {
        self.scores = scores;
    }

    #[no_panic]
    pub fn take_pending_score(&mut self) -> Option<(ScoreEntry, bool)> {
        self.pending_score.take()
    }
}

/// Only resident while Just One Boss is the active game.
pub struct JustOneBossLive {
    pub game: JustOneBossGame,
    paused: bool,
    /// Title menu cursor. Reused as the pause-time equivalent isn't
    /// needed — pause has its own fixed resume/quit binding.
    title_nav: MenuNav,
    /// Whether "start" plays the tutorial intro (phase 0) or skips
    /// straight to the boss (phase 1). Only choosable once unlocked
    /// (`game.best_score > 0`); defaults to skipping once unlocked, since
    /// that matches the previous automatic behavior.
    intro_enabled: bool,
    /// Hard mode selection for the next "start". Only choosable once
    /// unlocked.
    want_hard_mode: bool,
    /// Showing the high-score table instead of the item list.
    showing_scores: bool,
}

impl JustOneBossLive {
    /// Initialize large fixed pools in final host-owned storage.
    ///
    /// # Safety
    /// `destination` must be valid for writes and aligned, and hold no live
    /// value. Every field is written before this returns.
    #[no_panic]
    pub unsafe fn init_session(
        destination: *mut Self,
        now_ms: u64,
        persisted: &JustOneBossPersisted,
    ) {
        unsafe {
            JustOneBossGame::init_base(core::ptr::addr_of_mut!((*destination).game), now_ms as u32);
            let game = &mut (*destination).game;
            let unlocked = if let Some(best) = persisted
                .scores
                .entries
                .iter()
                .find(|entry| entry.score > 0)
            {
                game.best_score = (best.score / 100) as i32;
                game.best_time_seconds = best.lines as i32;
                true
            } else {
                false
            };
            game.game_init();
            core::ptr::addr_of_mut!((*destination).paused).write(false);
            core::ptr::addr_of_mut!((*destination).title_nav).write(MenuNav::new());
            core::ptr::addr_of_mut!((*destination).intro_enabled).write(!unlocked);
            core::ptr::addr_of_mut!((*destination).want_hard_mode).write(false);
            core::ptr::addr_of_mut!((*destination).showing_scores).write(false);
        }
    }

    #[no_panic]
    pub fn new(now_ms: u64, persisted: &JustOneBossPersisted) -> Self {
        let mut game = JustOneBossGame::new(now_ms as u32);
        let mut unlocked = false;
        if let Some(best) = persisted
            .scores
            .entries
            .iter()
            .find(|entry| entry.score > 0)
        {
            unlocked = true;
            game.best_score = (best.score / 100) as i32;
            game.best_time_seconds = best.lines as i32;
        }
        game.game_init();
        Self {
            game,
            paused: false,
            title_nav: MenuNav::new(),
            intro_enabled: !unlocked,
            want_hard_mode: false,
            showing_scores: false,
        }
    }

    // ── Public queries ───────────────────────────────────────────────

    #[no_panic]
    pub fn is_frozen(&self) -> bool {
        self.game.game_over
    }

    #[no_panic]
    pub fn stamp(&self) -> u32 {
        self.game.stamp()
    }

    #[no_panic]
    pub fn visual_key(&self, now_ms: u64) -> u64 {
        CoreGame::visual_key(&self.game, now_ms)
    }

    // ── Input ────────────────────────────────────────────────────────

    /// Whether the title screen is the currently interactive screen (its
    /// own `is_active`, same signal the source cart's blink prompt used —
    /// distinguishes this from the credit/victory/game-over screens, which
    /// keep their own source-driven "press to continue" flow).
    #[no_panic]
    fn is_on_title_screen(&self) -> bool {
        let Some(tsi) = self.game.title_screen else {
            return false;
        };
        matches!(
            self.game.entities.get(tsi).map(|e| &e.kind),
            Some(EntityKind::TitleScreen(sd)) if sd.is_active
        )
    }

    #[no_panic]
    pub fn handle_input(&mut self, c: &GameControls) -> UpdateOutput {
        let (redraw, request) = if self.is_on_title_screen() {
            (true, self.input_title_menu(c))
        } else if self.paused {
            (true, self.input_pause(c))
        } else {
            self.input_play(c)
        };
        UpdateOutput { redraw, request }
    }

    #[no_panic]
    fn input_play(&mut self, c: &GameControls) -> (bool, HostRequest) {
        if c.pause_pressed() {
            self.paused = true;
            self.game.is_paused = true;
            return (true, HostRequest::None);
        }
        let (changed, _) = CoreGame::handle_input(&mut self.game, c);
        (changed, HostRequest::None)
    }

    /// Navigate/act on the title menu. Input here never reaches
    /// `CoreGame::handle_input`, so the source cart's own btnp(0)/btnp(1)
    /// title-screen handling (see `supporting_entities::on_activated`)
    /// never fires while this is active — no double-handling.
    #[no_panic]
    fn input_title_menu(&mut self, c: &GameControls) -> HostRequest {
        if c.cancel_pressed() {
            if self.showing_scores {
                self.showing_scores = false;
            } else {
                return HostRequest::Quit;
            }
            return HostRequest::None;
        }

        if self.showing_scores {
            if c.confirm_pressed() {
                self.showing_scores = false;
            }
            return HostRequest::None;
        }

        let (items, count) = title_menu_items();
        if self.title_nav.step(c, count) {
            return HostRequest::None;
        }

        let Some(&item) = items.get(self.title_nav.sel) else {
            return HostRequest::None;
        };
        let toggled = c.left == ButtonAction::Pressed || c.right == ButtonAction::Pressed;
        match item {
            TitleMenuItem::Intro if toggled => {
                self.intro_enabled = !self.intro_enabled;
                return HostRequest::None;
            }
            TitleMenuItem::Mode if toggled => {
                self.want_hard_mode = !self.want_hard_mode;
                return HostRequest::None;
            }
            _ => {}
        }

        if c.confirm_pressed() {
            match item {
                TitleMenuItem::Start => self.activate_title_start(),
                TitleMenuItem::Scores => self.showing_scores = true,
                TitleMenuItem::Quit => return HostRequest::Quit,
                TitleMenuItem::Intro | TitleMenuItem::Mode => {}
            }
        }
        HostRequest::None
    }

    /// Begin a new run using the menu's current intro/mode selection.
    /// Matches `supporting_entities::on_activated`'s `TitleScreen` arm
    /// (score/timer reset + `start_game`), replacing its `starting_phase`
    /// source (`dget(0)>0`-derived default) with the player's own choice.
    #[no_panic]
    fn activate_title_start(&mut self) {
        let phase = if self.intro_enabled { 0 } else { 1 };
        self.game.starting_phase = phase;
        self.game.hard_mode = self.want_hard_mode;
        self.game.score = if phase > 0 { 40 } else { 0 };
        self.game.timer_seconds = 0;
        if let Some(tsi) = self.game.title_screen {
            if let Some(e) = self.game.entities.get_mut(tsi)
                && let EntityKind::TitleScreen(ref mut sd) = e.kind
            {
                sd.is_active = false;
            }
            super::supporting_entities::slide(&mut self.game, tsi, 1);
        }
        self.game.start_game(phase);
    }

    #[no_panic]
    fn input_pause(&mut self, c: &GameControls) -> HostRequest {
        if c.cancel_pressed() || c.pause_pressed() {
            self.paused = false;
            self.game.is_paused = false;
            return HostRequest::None;
        }
        // Quit from pause
        if c.b == ButtonAction::Pressed {
            return HostRequest::Quit;
        }
        HostRequest::None
    }

    // ── Tick ─────────────────────────────────────────────────────────

    #[no_panic]
    pub fn tick(&mut self, now_ms: u64, persisted: &mut JustOneBossPersisted) -> HostRequest {
        if self.paused {
            return HostRequest::None;
        }
        let mut pico8 = self.game.pico8;
        {
            let mut screen = crate::pico8::renderer::Pico8Screen::state_only(&mut pico8);
            self.game.advance(&mut screen, now_ms);
        }
        self.game.pico8 = pico8;
        if self.game.boss_phase == 5 && !self.game.victory_score_taken {
            self.game.victory_score_taken = true;
            let entry = ScoreEntry {
                score: self.game.score.max(0) as u32 * 100,
                lines: self.game.timer_seconds.max(0) as u16,
                level: if self.game.hard_mode { 2 } else { 1 },
                initials: *b"   ",
            };
            let placed = persisted.scores.submit(entry);
            persisted.pending_score = Some((entry, placed));
            if placed {
                self.game.best_score = self.game.score;
                self.game.best_time_seconds = self.game.timer_seconds;
            }
        }
        HostRequest::None
    }

    #[no_panic]
    fn take_audio_event(&mut self) -> Option<crate::plugin::GameAudioEvent> {
        self.game
            .pending_music
            .take()
            .map(crate::plugin::GameAudioEvent::JustOneBossMusic)
            .or_else(|| {
                self.game
                    .pending_sfx
                    .take()
                    .map(crate::plugin::GameAudioEvent::JustOneBossSfx)
            })
    }
}

// ── Rendering (feature-gated) ────────────────────────────────────────

mod render_impl {
    use super::super::title_menu::draw_title_menu;
    use super::*;
    use crate::pico8::renderer::{Pico8Screen, ScreenTarget};

    impl JustOneBossLive {
        /// Run once-per-frame draw preparation before strip rendering.
        #[no_panic]
        pub fn prepare_draw(&mut self) {
            // JOB uses PICO-8 screen — preparation is a no-op for now.
            // Future: advance visual-only state (particles, etc.) here.
        }

        /// Render the game to a PICO-8 screen target (128×128 → scaled).
        #[no_panic]
        pub fn draw(&mut self, target: ScreenTarget<'_>, scores: &HighScores) {
            let mut pico8 = self.game.pico8;
            let mut screen = Pico8Screen::with_target(&mut pico8, target)
                .with_gfx(crate::just_one_boss::data::GFX_DATA);
            self.game.draw(&mut screen);
            if self.paused {
                crate::just_one_boss::drawing::draw_pause_overlay(&mut screen);
            } else if self.is_on_title_screen() {
                draw_title_menu(
                    &mut screen,
                    self.title_nav.sel,
                    self.intro_enabled,
                    self.want_hard_mode,
                    self.showing_scores,
                    scores,
                );
            }
            self.game.pico8 = pico8;
        }
    }
}

impl crate::plugin::GamePlugin for JustOneBossLive {
    // In-place entry chain uses 208 B in audited release graph.
    // Resident pools never become constructor temporaries.
    const SESSION_ENTRY_STACK_BYTES: usize = 8 * 1024;
    const DISPLAY_NAME: &'static str = "Just One Boss";
    const SCORES_META: crate::ScoresMeta = crate::ScoresMeta {
        header: b"JUST ONE BOSS",
        sub_unit: "pts",
        show_level: false,
    };
    const MENU_ITEMS: &'static [crate::MenuItemKind] = &[];
    const RAM_CODE: Option<crate::ram_code::RamCode> = Some(crate::ram_code::RamCode::Pico8);

    type Options = ();
    type Scores = HighScores;
    type Save = ();

    #[no_panic]
    fn new_session(
        ctx: crate::plugin::SessionContext,
        data: &crate::plugin::GameData<Self>,
    ) -> Self {
        let p = JustOneBossPersisted {
            scores: data.scores,
            pending_score: None,
        };
        JustOneBossLive::new(ctx.now_ms, &p)
    }

    #[no_panic]
    unsafe fn init_session(
        destination: *mut Self,
        ctx: crate::plugin::SessionContext,
        data: &crate::plugin::GameData<Self>,
    ) {
        let p = JustOneBossPersisted {
            scores: data.scores,
            pending_score: None,
        };
        unsafe { JustOneBossLive::init_session(destination, ctx.now_ms, &p) };
    }

    #[no_panic]
    fn handle_input(
        &mut self,
        c: &crate::input::GameControls,
        data: &mut crate::plugin::GameData<Self>,
    ) -> (bool, crate::plugin::GameRequest) {
        let out = JustOneBossLive::handle_input(self, c);
        let _ = data;
        let req = match out.request {
            HostRequest::Quit => crate::plugin::GameRequest::Quit,
            HostRequest::None => crate::plugin::GameRequest::None,
        };
        (out.redraw, req)
    }

    #[no_panic]
    fn tick(
        &mut self,
        now_ms: u64,
        data: &mut crate::plugin::GameData<Self>,
    ) -> crate::plugin::GameRequest {
        let mut p = JustOneBossPersisted {
            scores: data.scores,
            pending_score: None,
        };
        let req = JustOneBossLive::tick(self, now_ms, &mut p);
        if let Some((entry, _placed)) = p.take_pending_score() {
            data.scores.submit(entry);
            data.mark_scores_dirty();
        }
        match req {
            HostRequest::Quit => crate::plugin::GameRequest::Quit,
            HostRequest::None => crate::plugin::GameRequest::None,
        }
    }

    #[no_panic]
    fn take_audio_event(&mut self) -> Option<crate::plugin::GameAudioEvent> {
        JustOneBossLive::take_audio_event(self)
    }

    #[no_panic]
    fn is_frozen(&self) -> bool {
        JustOneBossLive::is_frozen(self)
    }

    #[no_panic]
    fn visual_key(&self, now_ms: u64) -> u64 {
        JustOneBossLive::visual_key(self, now_ms)
    }

    #[no_panic]
    fn stamp(&self) -> u32 {
        JustOneBossLive::stamp(self)
    }

    /// Full screen — unlike the other PICO-8 games, JOB extends its canvas
    /// down into the bottom letterbox (see `draw_raw`'s `native_h`), so it
    /// has no fixed viewport band to restrict redraws to.
    #[no_panic]
    fn content_rows(&self, _display_w: i32, _display_h: i32) -> Option<(i32, i32)> {
        None
    }

    #[no_panic]
    fn prepare_draw(&mut self) {
        JustOneBossLive::prepare_draw(self);
    }

    // See arduventure/session.rs's `draw_raw` doc comment.
    #[inline(never)]
    #[no_panic]
    fn draw_raw(
        &mut self,
        buf: crate::plugin::StripBuf<'_>,
        data: &crate::plugin::GameData<Self>,
    ) -> bool {
        // `None` extends the canvas to the bottom edge of the display.
        let target = crate::pico8::renderer::strip_screen_target(buf, None);
        self.draw(target, &data.scores);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_session_initializes() {
        let live = JustOneBossLive::new(12345, &JustOneBossPersisted::default());
        assert!(!live.is_frozen());
        assert!(live.game.title_screen.is_some());
        assert!(live.game.curtains.is_some());
    }

    #[test]
    fn pause_toggle() {
        let mut live = JustOneBossLive::new(0, &JustOneBossPersisted::default());
        assert!(!live.paused);

        let mut c = GameControls::default();
        c.start = ButtonAction::Pressed;
        let out = live.handle_input(&c);
        assert!(out.redraw);
        assert!(live.paused);
        assert!(live.game.is_paused);

        c.start = ButtonAction::Pressed;
        let _out = live.handle_input(&c);
        assert!(!live.paused);
        assert!(!live.game.is_paused);
    }

    #[test]
    fn game_over_does_not_stop_scene_updates() {
        let mut live = JustOneBossLive::new(0, &JustOneBossPersisted::default());
        live.game.game_over = true;

        let mut persisted = JustOneBossPersisted::default();
        live.tick(1_000, &mut persisted);
        live.tick(1_000 + super::super::FRAME_MS, &mut persisted);

        assert_eq!(live.stamp(), 1);
    }

    #[test]
    fn victory_queues_score_once_and_unlocks_hard_mode() {
        let mut persisted = JustOneBossPersisted::default();
        let mut live = JustOneBossLive::new(1, &persisted);
        live.game.boss_phase = 5;
        live.game.score = 123;
        live.game.timer_seconds = 45;

        live.tick(1_000, &mut persisted);
        live.tick(1_100, &mut persisted);

        let (entry, placed) = persisted.take_pending_score().unwrap();
        assert_eq!(entry.score, 12_300);
        assert_eq!(entry.lines, 45);
        assert!(placed);
        assert!(persisted.take_pending_score().is_none());

        let next = JustOneBossLive::new(2, &persisted);
        assert_eq!(next.game.starting_phase, 1);
        assert_eq!(next.game.best_score, 123);
        assert_eq!(next.game.best_time_seconds, 45);
    }
}
