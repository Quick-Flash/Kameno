/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Self-contained Celeste 2 lifecycle — same shape as Celeste 1's
//! `CelesteLive`/`CelestePersisted`, using the same shared PICO-8
//! platform (`celeste::renderer`) with Celeste 2's own sprite-sheet
//! reader and save types.

use crate::celeste::renderer::Pico8Screen;
use crate::host::{HostRequest, Persisted, UpdateOutput};
use crate::input::ButtonAction;
use crate::plugin::{GameControls, GamePlugin, GameRequest, SaveUiMode};

use super::Celeste2Game;
use super::save::{Celeste2Checkpoint, Celeste2SaveSlots, SAVE_SLOTS};

/// A state-only PICO-8 screen (no draw target) bound to Celeste 2's sprite
/// sheet, for calls that only need button-state/camera side effects
/// (`title_input`, `init`, `load_checkpoint`) — see `Pico8Screen::
/// state_only`'s doc comment for why no destination buffer is needed there.
fn state_only_screen(state: &mut crate::celeste::renderer::Pico8State) -> Pico8Screen<'_> {
    Pico8Screen::state_only(state).with_gfx(crate::celeste2::data::GFX_DATA)
}

// ── Celeste2Persisted ────────────────────────────────────────────────

pub struct Celeste2Persisted {
    pub(crate) saves: Persisted<Celeste2SaveSlots>,
}

impl Default for Celeste2Persisted {
    fn default() -> Self {
        Self::new()
    }
}

impl Celeste2Persisted {
    pub fn new() -> Self {
        Self {
            saves: Persisted::new(),
        }
    }

    pub fn set_saves(&mut self, saves: Celeste2SaveSlots) {
        self.saves.val = saves;
    }

    pub fn take_pending_saves(&mut self) -> Option<Celeste2SaveSlots> {
        self.saves.take_pending()
    }
}

// ── Celeste2Live ─────────────────────────────────────────────────────

pub struct Celeste2Live {
    game: Celeste2Game,
    paused: bool,
}

impl Default for Celeste2Live {
    fn default() -> Self {
        Self::new()
    }
}

impl Celeste2Live {
    pub fn new() -> Self {
        let mut game = Celeste2Game::new(0);
        init_game(&mut game);
        Self {
            game,
            paused: false,
        }
    }

    // ── Public queries ───────────────────────────────────────────────

    pub fn is_frozen(&self) -> bool {
        false
    }

    /// Run once-per-frame draw preparation (advance snow/cloud drift).
    /// Must be called before the first strip [`draw`].
    pub fn prepare_draw(&mut self) {
        self.game.prepare_draw();
    }

    pub fn visual_key(&self, now_ms: u64) -> u64 {
        GamePlugin::visual_key(&self.game, now_ms)
    }

    // ── Input ────────────────────────────────────────────────────────

    pub fn handle_input(&mut self, c: &GameControls, p: &mut Celeste2Persisted) -> UpdateOutput {
        let (redraw, request) = if self.game.save_ui.is_some() {
            (true, self.input_save_ui(c, p))
        } else if self.paused {
            (true, self.input_pause(c))
        } else if self.game.is_title() {
            (true, self.input_title(c))
        } else {
            self.input_play(c)
        };
        UpdateOutput { redraw, request }
    }

    fn input_play(&mut self, c: &GameControls) -> (bool, HostRequest) {
        if c.start == ButtonAction::Pressed {
            self.paused = true;
            return (true, HostRequest::None);
        }
        let (changed, _) = GamePlugin::handle_input(&mut self.game, c);
        (changed, HostRequest::None)
    }

    fn input_title(&mut self, c: &GameControls) -> HostRequest {
        let mut pico8 = self.game.pico8;
        let (_changed, req) = {
            let mut screen = state_only_screen(&mut pico8);
            self.game.title_input(c, &mut screen)
        };
        self.game.pico8 = pico8;
        match req {
            GameRequest::Quit => HostRequest::Quit,
            GameRequest::OpenSaveUi(mode) => {
                self.game.save_ui = Some(mode);
                self.game.save_sel = 0;
                HostRequest::None
            }
            _ => HostRequest::None,
        }
    }

    fn input_pause(&mut self, c: &GameControls) -> HostRequest {
        if c.back == ButtonAction::Pressed {
            self.paused = false;
            return HostRequest::None;
        }
        let (changed, req) = self.game.pause_input(c);
        if !changed {
            return HostRequest::None;
        }
        match req {
            GameRequest::Resume => self.paused = false,
            GameRequest::Restart => {
                let mut game = Celeste2Game::new(c.now_ms as u32);
                init_game(&mut game);
                self.game = game;
                self.paused = false;
            }
            GameRequest::OpenSaveUi(mode) => {
                self.game.save_ui = Some(mode);
                self.game.save_sel = 0;
            }
            _ => {}
        }
        HostRequest::None
    }

    fn input_save_ui(&mut self, c: &GameControls, p: &mut Celeste2Persisted) -> HostRequest {
        let Some(mode) = self.game.save_ui else {
            return HostRequest::None;
        };
        if c.back == ButtonAction::Pressed {
            self.game.save_ui = None;
            return HostRequest::None;
        }
        if c.up == ButtonAction::Pressed || c.up == ButtonAction::HeldRepeating {
            self.game.save_sel = (self.game.save_sel + SAVE_SLOTS - 1) % SAVE_SLOTS;
            return HostRequest::None;
        }
        if c.down == ButtonAction::Pressed || c.down == ButtonAction::HeldRepeating {
            self.game.save_sel = (self.game.save_sel + 1) % SAVE_SLOTS;
            return HostRequest::None;
        }
        if c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed {
            match mode {
                SaveUiMode::Save => {
                    p.saves.val.slots[self.game.save_sel] = Some(self.game.checkpoint());
                    p.saves.persist();
                    self.game.save_ui = None;
                }
                SaveUiMode::Load => {
                    if let Some(cp) = p.saves.val.slots[self.game.save_sel] {
                        self.load_checkpoint(c.now_ms as u32, cp);
                        self.game.save_ui = None;
                    }
                }
            }
        }
        HostRequest::None
    }

    fn load_checkpoint(&mut self, seed: u32, cp: Celeste2Checkpoint) {
        let mut game = Celeste2Game::new(seed);
        {
            let mut pico8 = game.pico8;
            {
                let mut screen = state_only_screen(&mut pico8);
                game.init(&mut screen);
                game.load_checkpoint(&cp, &mut screen);
            }
            game.pico8 = pico8;
        }
        self.game = game;
        self.paused = false;
    }

    // ── Tick ─────────────────────────────────────────────────────────

    pub fn tick(&mut self, now_ms: u64) {
        if self.paused || self.game.save_ui.is_some() {
            return;
        }
        self.game.tick(now_ms);
    }

    /// Monotonic frame counter for render gating.
    pub fn stamp(&self) -> u32 {
        self.game.stamp()
    }
}

fn init_game(game: &mut Celeste2Game) {
    let mut pico8 = game.pico8;
    {
        let mut screen = state_only_screen(&mut pico8);
        game.init(&mut screen);
    }
    game.pico8 = pico8;
}

// ── Rendering (feature-gated) ────────────────────────────────────────

#[cfg(feature = "render")]
mod render_impl {
    use super::*;
    use crate::celeste::menu as celeste_menu;
    use crate::celeste::renderer::{Pico8Screen, Pico8State, ScreenTarget};
    use crate::celeste2::menu as celeste2_menu;

    impl Celeste2Live {
        pub fn draw(&mut self, target: ScreenTarget<'_>, p: &Celeste2Persisted) {
            if let Some(mode) = self.game.save_ui {
                let mut menu_pico8 = Pico8State::new();
                let mut screen = Pico8Screen::with_target(&mut menu_pico8, target)
                    .with_gfx(crate::celeste2::data::GFX_DATA);
                celeste2_menu::render_save_slots_c2(
                    &mut screen,
                    mode,
                    &p.saves.val,
                    self.game.save_sel,
                );
                return;
            }
            let mut pico8 = self.game.pico8;
            let mut screen = Pico8Screen::with_target(&mut pico8, target)
                .with_gfx(crate::celeste2::data::GFX_DATA);
            self.game.draw(&mut screen);
            if self.paused {
                celeste_menu::render_pause_overlay(&mut screen, self.game.pause_sel);
            } else if self.game.is_title() {
                celeste2_menu::render_title_menu_c2(&mut screen, self.game.title_sel);
            }
            self.game.pico8 = pico8;
        }
    }
}
