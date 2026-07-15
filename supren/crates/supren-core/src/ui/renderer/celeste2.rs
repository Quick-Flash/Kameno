/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embassy_time::Instant;

use super::*;

/// Celeste 2's persistent extras: save slots, plus a load request queued
/// for the next session init.
pub(super) struct Celeste2Persist {
    pub(super) saves: Persisted<Celeste2SaveSlots>,
    pub(super) pending_load: Option<Celeste2Checkpoint>,
}

impl Celeste2Persist {
    pub(super) fn new() -> Self {
        Self {
            saves: Persisted::new(),
            pending_load: None,
        }
    }
}

impl<const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize>
    UiRenderer<TASKS, CORES, N2, N3>
{
    /// Maps raw controls to Celeste 2 via the `GamePlugin` trait: same
    /// layout as Celeste 1.
    pub(super) fn celeste2_input(&mut self, c: UIControls) -> bool {
        let Some(GameSession::Celeste2(game)) = self.session.as_mut() else {
            return false;
        };
        if game.is_title() {
            return self.celeste2_title_input(c);
        }
        let gc = to_game_controls(&c, Instant::now().as_millis());
        let (changed, _request) = GamePlugin::handle_input(game, &gc);
        changed
    }

    /// Celeste 2 title-screen START/LOAD/QUIT menu — delegates cursor nav +
    /// selection to `Celeste2Game::title_input`, then interprets the
    /// `GameRequest` it returns. See `celeste.rs::celeste_title_input`.
    fn celeste2_title_input(&mut self, c: UIControls) -> bool {
        let now_ms = Instant::now().as_millis();
        let Some(GameSession::Celeste2(game)) = self.session.as_mut() else {
            return false;
        };
        let gc = to_game_controls(&c, now_ms);
        // Copy `pico8` out and back in — see `CelesteGame::tick` for why.
        let mut pico8 = game.pico8;
        let mut screen =
            Pico8Screen::state_only(&mut pico8).with_gfx(supren_games::celeste2::data::gfx_pixel);
        let (changed, req) = game.title_input(&gc, &mut screen);
        game.pico8 = pico8;
        if !changed {
            return false;
        }
        match req {
            GameRequest::Quit => self.menu_system.goto_page(MenuState::Games),
            GameRequest::OpenSaveUi(mode) => {
                game.save_ui = Some(mode);
                game.save_sel = 0;
            }
            _ => {}
        }
        true
    }

    /// Celeste 2 pause menu — same pattern as Celeste 1's
    /// `celeste_pause_input`.
    pub(super) fn celeste2_pause_input(&mut self, c: UIControls) -> bool {
        if c.back == ButtonAction::Pressed {
            self.menu_system.goto_page(MenuState::GamePlay);
            self.pause_focus_force = [true, true];
            return true;
        }
        let now_ms = Instant::now().as_millis();
        let Some(GameSession::Celeste2(game)) = self.session.as_mut() else {
            return false;
        };
        let gc = to_game_controls(&c, now_ms);
        let (changed, req) = game.pause_input(&gc);
        if !changed {
            return false;
        }
        self.pause_focus_force = [true, true];
        match req {
            GameRequest::Resume => self.menu_system.goto_page(MenuState::GamePlay),
            GameRequest::Restart => {
                self.session = None;
                self.menu_system.goto_page(MenuState::GamePlay);
            }
            GameRequest::OpenSaveUi(mode) => {
                game.save_ui = Some(mode);
                game.save_sel = 0;
            }
            _ => {}
        }
        true
    }

    /// Celeste 2 save/load slot picker.
    pub(super) fn celeste2_save_ui_input(&mut self, c: UIControls) -> bool {
        let Some(GameSession::Celeste2(game)) = self.session.as_mut() else {
            return false;
        };
        let Some(mode) = game.save_ui else {
            return false;
        };
        let c2_save_slots = supren_games::celeste2::save::SAVE_SLOTS;
        let mark_dirty = |this: &mut Self| {
            this.pause_focus_force = [true, true];
        };

        if c.back == ButtonAction::Pressed {
            game.save_ui = None;
            mark_dirty(self);
            return true;
        }
        if c.up == ButtonAction::Pressed || c.up == ButtonAction::HeldRepeating {
            game.save_sel = (game.save_sel + c2_save_slots - 1) % c2_save_slots;
            mark_dirty(self);
            return true;
        }
        if c.down == ButtonAction::Pressed || c.down == ButtonAction::HeldRepeating {
            game.save_sel = (game.save_sel + 1) % c2_save_slots;
            mark_dirty(self);
            return true;
        }
        if c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed {
            match mode {
                SaveUiMode::Save => {
                    self.celeste2.saves.val.slots[game.save_sel] = Some(game.checkpoint());
                    self.celeste2.saves.persist();
                    game.save_ui = None;
                    mark_dirty(self);
                    return true;
                }
                SaveUiMode::Load => {
                    if let Some(cp) = self.celeste2.saves.val.slots[game.save_sel] {
                        self.celeste2.pending_load = Some(cp);
                        self.session = None;
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Initialises the Celeste 2 game and resets platform state.
    #[inline(never)]
    pub(super) fn init_celeste2_session(&mut self) {
        let seed = Instant::now().as_millis() as u32;
        let mut game = Celeste2Game::new(seed);
        let mut pico8 = game.pico8;
        {
            let mut screen = Pico8Screen::state_only(&mut pico8)
                .with_gfx(supren_games::celeste2::data::gfx_pixel);
            game.init(&mut screen);
            if let Some(cp) = self.celeste2.pending_load.take() {
                game.load_checkpoint(&cp, &mut screen);
            }
        }
        game.pico8 = pico8;
        self.session = Some(GameSession::Celeste2(game));
    }

    /// Advances Celeste 2 one tick — called from `update()` while
    /// `GamePlay` is showing.
    pub(super) fn tick_celeste2(&mut self, now_ms: u64) {
        let Some(GameSession::Celeste2(game)) = self.session.as_mut() else {
            return;
        };
        game.tick(now_ms);
    }

    /// Draws Celeste 2 straight into `fbuf`'s raw RGB565 bytes — same
    /// raw-draw approach as Celeste 1.
    pub(super) fn render_celeste2_raw<
        D: DrawTarget<Color = Rgb565> + page_celeste::RawPixelBytes,
    >(
        &mut self,
        fbuf: &mut D,
        current_page: MenuState,
    ) {
        if !matches!(current_page, MenuState::GamePlay | MenuState::GamePause) {
            return;
        }
        let Some(GameSession::Celeste2(game)) = self.session.as_mut() else {
            return;
        };
        if let Some(mode) = game.save_ui {
            let target = page_celeste::game_screen_target(fbuf);
            let mut menu_pico8 = Pico8State::new();
            let mut screen = Pico8Screen::with_target(&mut menu_pico8, target);
            celeste2_menu::render_save_slots_c2(
                &mut screen,
                mode,
                &self.celeste2.saves.val,
                game.save_sel,
            );
        } else {
            let target = page_celeste::game_screen_target(fbuf);
            // Copy `pico8` out and back in — see `CelesteGame::tick` for why.
            let mut pico8 = game.pico8;
            let mut screen = Pico8Screen::with_target(&mut pico8, target)
                .with_gfx(supren_games::celeste2::data::gfx_pixel);
            game.draw(&mut screen);
            if matches!(current_page, MenuState::GamePause) {
                celeste_menu::render_pause_overlay(&mut screen, game.pause_sel);
            } else if game.is_title() {
                celeste2_menu::render_title_menu_c2(&mut screen, game.title_sel);
            }
            game.pico8 = pico8;
        }
    }
}
