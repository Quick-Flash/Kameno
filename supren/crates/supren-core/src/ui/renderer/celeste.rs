/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embassy_time::Instant;

use super::*;

/// Celeste's persistent extras: save slots, plus a load request queued for
/// the next session init.
pub(super) struct CelestePersist {
    pub(super) saves: Persisted<CelesteSaveSlots>,
    pub(super) pending_load: Option<CelesteCheckpoint>,
}

impl CelestePersist {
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
    /// Maps raw controls to Celeste via the `GamePlugin` trait: d-pad for
    /// movement, A for jump, B for dash, latched into `game.buttons` for
    /// `update()` to apply next tick. See `CelesteGame`'s `handle_input`
    /// for why `c.raw` is used instead of the `ButtonAction` edge/hold-
    /// repeat fields.
    pub(super) fn celeste_input(&mut self, c: UIControls) -> bool {
        let Some(GameSession::Celeste(game)) = self.session.as_mut() else {
            return false;
        };
        // The title screen has its own discrete START/LOAD menu (see
        // `celeste_title_input`) instead of continuous movement — there's
        // nothing to steer there anyway, and this also means real button
        // state never reaches `game.buttons` while it's showing, so a
        // stale jump/dash held at the moment the menu opened can't sneak a
        // `confirm_start()`/`begin_game()` through once real play starts.
        if game.is_title() {
            return self.celeste_title_input(c);
        }
        let gc = to_game_controls(&c, Instant::now().as_millis());
        let (changed, _request) = GamePlugin::handle_input(game, &gc);
        changed
    }

    /// Drives Celeste's own title-screen START/LOAD/QUIT menu (see
    /// `supren_games::celeste::menu::render_title_menu`) by delegating
    /// cursor nav + selection to `CelesteGame::title_input`, then
    /// interpreting the `GameRequest` it returns — `Quit` leaves for the
    /// games list; `OpenSaveUi` opens the save-slot picker (the framework
    /// owns save-slot storage and the picker's own navigation, so that part
    /// stays here rather than in the game).
    fn celeste_title_input(&mut self, c: UIControls) -> bool {
        let now_ms = Instant::now().as_millis();
        let Some(GameSession::Celeste(game)) = self.session.as_mut() else {
            return false;
        };
        let gc = to_game_controls(&c, now_ms);
        // Copy `pico8` out and back in around the call — see
        // `CelesteGame::tick` for why (borrow-checker, not `game.title_input`
        // needing `&mut self` too).
        let mut pico8 = game.pico8;
        let mut screen = Pico8Screen::state_only(&mut pico8);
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

    /// Drives Celeste's own pause menu (see `supren_games::celeste::menu::
    /// render_pause_overlay`) the same way — `back` resumes directly
    /// (mirrors "back = go back" everywhere else, so it's handled before
    /// even reaching the game); up/down/center/B go through
    /// `CelesteGame::pause_input`. Bypasses `game_pause` entirely — see the
    /// `handle_input` call site for why.
    pub(super) fn celeste_pause_input(&mut self, c: UIControls) -> bool {
        if c.back == ButtonAction::Pressed {
            self.menu_system.goto_page(MenuState::GamePlay);
            self.pause_focus_force = [true, true];
            return true;
        }
        let now_ms = Instant::now().as_millis();
        let Some(GameSession::Celeste(game)) = self.session.as_mut() else {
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

    /// Drives the save/load slot-picker overlay: up/down move the cursor,
    /// center or B picks the highlighted slot (saving into it, or loading from
    /// it if it's filled — picking an empty slot while loading is a no-op,
    /// the picker just stays open), back cancels back to the underlying
    /// page. See `ui/pages/celeste.rs::render_save_slots`.
    pub(super) fn celeste_save_ui_input(&mut self, c: UIControls) -> bool {
        let Some(GameSession::Celeste(game)) = self.session.as_mut() else {
            return false;
        };
        let Some(mode) = game.save_ui else {
            return false;
        };
        let mark_dirty = |this: &mut Self| {
            this.pause_focus_force = [true, true];
        };

        if c.back == ButtonAction::Pressed {
            game.save_ui = None;
            mark_dirty(self);
            return true;
        }
        if c.up == ButtonAction::Pressed || c.up == ButtonAction::HeldRepeating {
            game.save_sel = (game.save_sel + SAVE_SLOTS - 1) % SAVE_SLOTS;
            mark_dirty(self);
            return true;
        }
        if c.down == ButtonAction::Pressed || c.down == ButtonAction::HeldRepeating {
            game.save_sel = (game.save_sel + 1) % SAVE_SLOTS;
            mark_dirty(self);
            return true;
        }
        if c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed {
            match mode {
                SaveUiMode::Save => {
                    self.celeste.saves.val.slots[game.save_sel] = Some(game.checkpoint());
                    self.celeste.saves.persist();
                    game.save_ui = None;
                    mark_dirty(self);
                    return true;
                }
                SaveUiMode::Load => {
                    if let Some(cp) = self.celeste.saves.val.slots[game.save_sel] {
                        self.celeste.pending_load = Some(cp);
                        self.session = None;
                        return true;
                    }
                    // Empty slot: nothing to load, stay in the picker.
                }
            }
        }
        false
    }

    /// Initialises the Celeste game and sets it as the active session.
    #[inline(never)]
    pub(super) fn init_celeste_session(&mut self) {
        let seed = Instant::now().as_millis() as u32;
        let mut game = CelesteGame::new(seed);
        let mut pico8 = game.pico8;
        {
            let mut screen = Pico8Screen::state_only(&mut pico8);
            game.init(&mut screen);
            if let Some(cp) = self.celeste.pending_load.take() {
                game.load_checkpoint(&cp, &mut screen);
            }
        }
        game.pico8 = pico8;
        self.session = Some(GameSession::Celeste(game));
    }

    /// Advances Celeste one tick — called from `update()` while `GamePlay`
    /// is showing.
    pub(super) fn tick_celeste(&mut self, now_ms: u64) {
        let Some(GameSession::Celeste(game)) = self.session.as_mut() else {
            return;
        };
        game.tick(now_ms);
    }

    /// Draws Celeste straight into `fbuf`'s raw RGB565 bytes rather than
    /// through the widget-based `ui` — see `ui/pages/celeste.rs` for why:
    /// no separate 16 KB indexed pixel buffer, no separate scale/convert
    /// blit pass. Called from `render()` after `ui`'s borrow of `fbuf` has
    /// ended, so this is free to reborrow it.
    pub(super) fn render_celeste_raw<
        D: DrawTarget<Color = Rgb565> + page_celeste::RawPixelBytes,
    >(
        &mut self,
        fbuf: &mut D,
        current_page: MenuState,
    ) {
        if !matches!(current_page, MenuState::GamePlay | MenuState::GamePause) {
            return;
        }
        let Some(GameSession::Celeste(game)) = self.session.as_mut() else {
            return;
        };
        if let Some(mode) = game.save_ui {
            let target = page_celeste::game_screen_target(fbuf);
            let mut menu_pico8 = Pico8State::new();
            let mut screen = Pico8Screen::with_target(&mut menu_pico8, target);
            celeste_menu::render_save_slots(
                &mut screen,
                mode,
                &self.celeste.saves.val,
                game.save_sel,
            );
        } else {
            let target = page_celeste::game_screen_target(fbuf);
            // Copy `pico8` out and back in — see `CelesteGame::tick` for why.
            let mut pico8 = game.pico8;
            let mut screen = Pico8Screen::with_target(&mut pico8, target);
            game.draw(&mut screen);
            if matches!(current_page, MenuState::GamePause) {
                celeste_menu::render_pause_overlay(&mut screen, game.pause_sel);
            } else if game.is_title() {
                celeste_menu::render_title_menu(&mut screen, game.title_sel);
            }
            game.pico8 = pico8;
        }
    }
}
