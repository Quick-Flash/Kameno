/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Session lifecycle for the Mario port — wraps `MarioGame` with pause
//! handling, input routing, and the `Live` type the `GamesHost`
//! `ActiveGame` enum stores while this game is active.

use crate::host::{HostRequest, UpdateOutput};
use crate::input::ButtonAction;
use crate::pico8::renderer::{Pico8Screen, ScreenTarget};
use crate::input::GameControls;
use crate::plugin::{CoreGame, };

use super::MarioGame;

// ── MarioPersisted ────────────────────────────────────────────────────────

/// Always-resident Mario state (survives game switch).
/// Mario has no save slots — just high score tracking.
#[derive(Default)]
pub struct MarioPersisted {
    /// Best score ever achieved (displayed on title screen).
    pub top_score: u32,
}

// ── MarioLive ────────────────────────────────────────────────────────────

/// Only resident while Mario is the active game.
pub struct MarioLive {
    pub game: MarioGame,
    paused: bool,
}

impl MarioLive {
    pub fn new(now_ms: u64, _persisted: &MarioPersisted) -> Self {
        let mut game = MarioGame::new(now_ms as u32);
        game.game_init();
        Self {
            game,
            paused: false,
        }
    }

    // ── Queries ───────────────────────────────────────────────────────

    pub fn is_frozen(&self) -> bool {
        self.game.eb
    }

    pub fn stamp(&self) -> u32 {
        self.game.stamp()
    }

    pub fn visual_key(&self, now_ms: u64) -> u64 {
        CoreGame::visual_key(&self.game, now_ms)
    }

    // ── Input ─────────────────────────────────────────────────────────

    pub fn handle_input(&mut self, c: &GameControls) -> UpdateOutput {
        if self.paused {
            let request = self.input_pause(c);
            return UpdateOutput {
                redraw: true,
                request,
            };
        }

        if c.pause_pressed() {
            self.paused = true;
            return UpdateOutput {
                redraw: true,
                request: HostRequest::None,
            };
        }

        let (changed, _) = CoreGame::handle_input(&mut self.game, c);
        UpdateOutput {
            redraw: changed,
            request: HostRequest::None,
        }
    }

    fn input_pause(&mut self, c: &GameControls) -> HostRequest {
        if c.cancel_pressed() || c.pause_pressed() {
            self.paused = false;
        } else if c.b == ButtonAction::Pressed {
            return HostRequest::Quit;
        }
        HostRequest::None
    }

    // ── Tick ──────────────────────────────────────────────────────────

    pub fn tick(&mut self, now_ms: u64) -> HostRequest {
        if self.paused {
            return HostRequest::None;
        }
        let mut pico8 = self.game.pico8;
        {
            let mut screen = Pico8Screen::state_only(&mut pico8);
            self.game.advance(&mut screen);
        }
        self.game.pico8 = pico8;
        let _ = now_ms;
        HostRequest::None
    }

    // ── Draw ──────────────────────────────────────────────────────────

    pub fn draw(&mut self, target: ScreenTarget<'_>) {
        let mut pico8 = self.game.pico8;
        let mut screen =
            Pico8Screen::with_target(&mut pico8, target).with_gfx(crate::mario::data::GFX_DATA);
        self.game.draw(&mut screen);
        self.game.pico8 = pico8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_session_initializes() {
        let persisted = MarioPersisted::default();
        let live = MarioLive::new(12345, &persisted);
        assert!(!live.is_frozen());
        assert_eq!(live.stamp(), 0);
    }

    #[test]
    fn pause_toggle() {
        let mut live = MarioLive::new(0, &MarioPersisted::default());
        assert!(!live.paused);

        let mut c = GameControls::default();
        c.start = ButtonAction::Pressed;
        let out = live.handle_input(&c);
        assert!(out.redraw);
        assert!(live.paused);

        c.start = ButtonAction::Pressed;
        live.handle_input(&c);
        assert!(!live.paused);
    }
}

impl crate::plugin::GamePlugin for MarioLive {
    const DISPLAY_NAME: &'static str = "Super Mario Bros";
    const SCORES_META: crate::ScoresMeta = crate::ScoresMeta {
        header: b"SUPER MARIO BROS",
        sub_unit: "pts",
        show_level: false,
    };
    const MENU_ITEMS: &'static [crate::MenuItemKind] = &[];

    type Options = ();
    type Scores = ();
    type Save = ();

    fn new_session(
        ctx: crate::plugin::SessionContext,
        data: &crate::plugin::GameData<Self>,
    ) -> Self {
        let _ = data;
        MarioLive::new(ctx.now_ms, &MarioPersisted::default())
    }

    fn handle_input(
        &mut self,
        c: &crate::input::GameControls,
        data: &mut crate::plugin::GameData<Self>,
    ) -> (bool, crate::plugin::GameRequest) {
        let out = MarioLive::handle_input(self, c);
        let _ = data;
        let req = match out.request {
            HostRequest::Quit => crate::plugin::GameRequest::Quit,
            HostRequest::None => crate::plugin::GameRequest::None,
        };
        (out.redraw, req)
    }

    fn tick(
        &mut self,
        now_ms: u64,
        data: &mut crate::plugin::GameData<Self>,
    ) -> crate::plugin::GameRequest {
        let req = MarioLive::tick(self, now_ms);
        let _ = data;
        match req {
            HostRequest::Quit => crate::plugin::GameRequest::Quit,
            HostRequest::None => crate::plugin::GameRequest::None,
        }
    }

    fn is_frozen(&self) -> bool {
        MarioLive::is_frozen(self)
    }

    fn visual_key(&self, now_ms: u64) -> u64 {
        MarioLive::visual_key(self, now_ms)
    }

    fn stamp(&self) -> u32 {
        MarioLive::stamp(self)
    }

    fn content_rows(&self, display_w: i32, display_h: i32) -> Option<(i32, i32)> {
        let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
        Some((
            geo.origin_y.max(0),
            (geo.origin_y + geo.scaled_h).min(display_h),
        ))
    }

    // See arduventure/session.rs's `draw_raw` doc comment.
    #[inline(never)]
    fn draw_raw(
        &mut self,
        buf: crate::plugin::StripBuf<'_>,
        _data: &crate::plugin::GameData<Self>,
    ) -> bool {
        let target = crate::pico8::renderer::strip_screen_target(
            buf,
            Some(crate::pico8::renderer::NATIVE_H),
        );
        self.draw(target);
        true
    }
}
