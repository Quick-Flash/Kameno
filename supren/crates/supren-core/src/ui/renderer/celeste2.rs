/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embassy_time::Instant;

use super::*;

impl<const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize>
    UiRenderer<TASKS, CORES, N2, N3>
{
    /// Maps raw controls to Celeste 2: same layout as Celeste 1.
    pub(super) fn celeste2_input(&mut self, c: UIControls) -> bool {
        let Some(GameSession::Celeste2 { game, buttons, .. }) = self.session.as_mut() else {
            return false;
        };
        if game.is_title() {
            return self.celeste2_title_input(c);
        }
        let mut btns: u8 = 0;
        if c.raw.left {
            btns |= 1;
        }
        if c.raw.right {
            btns |= 1 << 1;
        }
        if c.raw.up {
            btns |= 1 << 2;
        }
        if c.raw.down {
            btns |= 1 << 3;
        }
        if c.raw.a {
            btns |= 1 << 4;
        }
        if c.raw.b {
            btns |= 1 << 5;
        }
        *buttons = btns;
        true
    }

    /// Celeste 2 title-screen START/LOAD/QUIT menu.
    fn celeste2_title_input(&mut self, c: UIControls) -> bool {
        let Some(GameSession::Celeste2 {
            game,
            pico8,
            title_sel,
            save_ui,
            save_sel,
            ..
        }) = self.session.as_mut()
        else {
            return false;
        };
        let held =
            |b: ButtonAction| matches!(b, ButtonAction::Pressed | ButtonAction::HeldRepeating);
        if held(c.up) {
            *title_sel =
                (*title_sel + page_celeste::TITLE_ITEM_COUNT - 1) % page_celeste::TITLE_ITEM_COUNT;
            return true;
        }
        if held(c.down) {
            *title_sel = (*title_sel + 1) % page_celeste::TITLE_ITEM_COUNT;
            return true;
        }
        if c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed {
            match *title_sel {
                page_celeste::TITLE_ITEM_START => {
                    let mut screen = Pico8Screen::state_only(pico8)
                        .with_gfx(supren_games::celeste2::data::gfx_pixel);
                    game.confirm_start(&mut screen);
                }
                page_celeste::TITLE_ITEM_QUIT => {
                    self.menu_system.goto_page(MenuState::Games);
                }
                _ => {
                    *save_ui = Some(page_celeste::SaveUiMode::Load);
                    *save_sel = 0;
                }
            }
            return true;
        }
        false
    }

    /// Celeste 2 pause menu.
    pub(super) fn celeste2_pause_input(&mut self, c: UIControls) -> bool {
        if c.back == ButtonAction::Pressed {
            self.menu_system.goto_page(MenuState::GamePlay);
            self.pause_focus_force = [true, true];
            return true;
        }
        let Some(GameSession::Celeste2 {
            pause_sel,
            save_ui,
            save_sel,
            ..
        }) = self.session.as_mut()
        else {
            return false;
        };
        let held =
            |b: ButtonAction| matches!(b, ButtonAction::Pressed | ButtonAction::HeldRepeating);
        if held(c.up) {
            *pause_sel =
                (*pause_sel + page_celeste::PAUSE_ITEM_COUNT - 1) % page_celeste::PAUSE_ITEM_COUNT;
            self.pause_focus_force = [true, true];
            return true;
        }
        if held(c.down) {
            *pause_sel = (*pause_sel + 1) % page_celeste::PAUSE_ITEM_COUNT;
            self.pause_focus_force = [true, true];
            return true;
        }
        if c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed {
            match *pause_sel {
                page_celeste::PAUSE_ITEM_RESUME => {
                    self.menu_system.goto_page(MenuState::GamePlay);
                }
                page_celeste::PAUSE_ITEM_SAVE => {
                    *save_ui = Some(page_celeste::SaveUiMode::Save);
                    *save_sel = 0;
                }
                _ => {
                    self.session = None;
                    self.menu_system.goto_page(MenuState::GamePlay);
                }
            }
            self.pause_focus_force = [true, true];
            return true;
        }
        false
    }

    /// Celeste 2 save/load slot picker.
    pub(super) fn celeste2_save_ui_input(&mut self, c: UIControls) -> bool {
        let Some(GameSession::Celeste2 {
            game,
            save_ui,
            save_sel,
            ..
        }) = self.session.as_mut()
        else {
            return false;
        };
        let Some(mode) = *save_ui else {
            return false;
        };
        let c2_save_slots = supren_games::celeste2::save::SAVE_SLOTS;
        let mark_dirty = |this: &mut Self| {
            this.pause_focus_force = [true, true];
        };

        if c.back == ButtonAction::Pressed {
            *save_ui = None;
            mark_dirty(self);
            return true;
        }
        if c.up == ButtonAction::Pressed || c.up == ButtonAction::HeldRepeating {
            *save_sel = (*save_sel + c2_save_slots - 1) % c2_save_slots;
            mark_dirty(self);
            return true;
        }
        if c.down == ButtonAction::Pressed || c.down == ButtonAction::HeldRepeating {
            *save_sel = (*save_sel + 1) % c2_save_slots;
            mark_dirty(self);
            return true;
        }
        if c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed {
            match mode {
                page_celeste::SaveUiMode::Save => {
                    self.saves.celeste2.slots[*save_sel] = Some(game.checkpoint());
                    self.saves.pending_celeste2 = Some(self.saves.celeste2);
                    *save_ui = None;
                    mark_dirty(self);
                    return true;
                }
                page_celeste::SaveUiMode::Load => {
                    if let Some(cp) = self.saves.celeste2.slots[*save_sel] {
                        self.saves.pending_celeste2_load = Some(cp);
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
        let mut pico8 = Pico8State::new();
        {
            let mut screen = Pico8Screen::state_only(&mut pico8)
                .with_gfx(supren_games::celeste2::data::gfx_pixel);
            game.init(&mut screen);
            if let Some(cp) = self.saves.pending_celeste2_load.take() {
                game.load_checkpoint(&cp, &mut screen);
            }
        }
        self.session = Some(GameSession::Celeste2 {
            game,
            pico8,
            buttons: 0,
            title_sel: 0,
            pause_sel: 0,
            save_ui: None,
            save_sel: 0,
        });
    }
}
