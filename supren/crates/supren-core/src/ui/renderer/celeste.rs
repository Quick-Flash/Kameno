/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embassy_time::Instant;

use super::*;

impl<const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize>
    UiRenderer<TASKS, CORES, N2, N3>
{
    /// Maps raw controls to Celeste: d-pad for movement, A for jump, B for
    /// dash. Button state is latched into `celeste_buttons` so the game
    /// reads it during `update`.
    ///
    /// Uses `c.raw` (physically-down-right-now) rather than the `ButtonAction`
    /// edge/hold-repeat fields: this handler recomputes the *whole* button
    /// snapshot whenever any one control changes, and the `ButtonAction`
    /// fields for other still-held buttons can be caught mid-gap (between
    /// their own hold/repeat pulses), misreporting them as released. `raw`
    /// decodes straight from the GPIO word each time, so combos (e.g.
    /// direction + jump) never drop out.
    pub(super) fn celeste_input(&mut self, c: UIControls) -> bool {
        let Some(GameSession::Celeste { game, buttons, .. }) = self.session.as_mut() else {
            return false;
        };
        // The title screen has its own discrete START/LOAD menu (see
        // `celeste_title_input`) instead of continuous movement — there's
        // nothing to steer there anyway, and this also means real button
        // state never reaches `buttons` while it's showing, so a
        // stale jump/dash held at the moment the menu opened can't sneak a
        // `confirm_start()`/`begin_game()` through once real play starts.
        if game.is_title() {
            return self.celeste_title_input(c);
        }
        let mut btns: u8 = 0;
        if c.raw.left {
            btns |= 1 << 0;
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
        // PICO-8 button 4 = jump (Z/C key) → A — a dedicated button now
        // that one exists, instead of overloading up.
        if c.raw.a {
            btns |= 1 << 4;
        }
        // PICO-8 button 5 = dash (X/V key) → B — likewise, instead of
        // overloading center/down/the encoder.
        if c.raw.b {
            btns |= 1 << 5;
        }
        *buttons = btns;
        // Input is always consumed; the game reads buttons on the next update.
        true
    }

    /// Drives Celeste's own title-screen START/LOAD/QUIT menu (see
    /// `ui/pages/celeste.rs::render_title_menu`): up/down move the cursor,
    /// center or B picks the highlighted item. START calls `confirm_start()`
    /// directly (bypassing the original jump/dash-button trigger
    /// entirely); LOAD opens the save-slot picker in Load mode; QUIT
    /// leaves Celeste for the games list — the title screen's own
    /// explicit way out (no more separate pre-game "start/back" screen —
    /// see the Games-list dispatch), replacing a left-press shortcut.
    fn celeste_title_input(&mut self, c: UIControls) -> bool {
        let Some(GameSession::Celeste {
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
                    let mut screen = Pico8Screen::state_only(pico8);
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

    /// Drives Celeste's own pause menu (see `ui/pages/celeste.rs::
    /// render_pause_overlay`): up/down move the cursor, center or B picks
    /// the highlighted item, back resumes (mirrors "back = go back" everywhere
    /// else). Bypasses `game_pause` entirely — see the `handle_input` call
    /// site for why.
    pub(super) fn celeste_pause_input(&mut self, c: UIControls) -> bool {
        if c.back == ButtonAction::Pressed {
            self.menu_system.goto_page(MenuState::GamePlay);
            self.pause_focus_force = [true, true];
            return true;
        }
        let Some(GameSession::Celeste {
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

    /// Drives the save/load slot-picker overlay: up/down move the cursor,
    /// center or B picks the highlighted slot (saving into it, or loading from
    /// it if it's filled — picking an empty slot while loading is a no-op,
    /// the picker just stays open), back cancels back to the underlying
    /// page. See `ui/pages/celeste.rs::render_save_slots`.
    pub(super) fn celeste_save_ui_input(&mut self, c: UIControls) -> bool {
        let Some(GameSession::Celeste {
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
        let mark_dirty = |this: &mut Self| {
            this.pause_focus_force = [true, true];
        };

        if c.back == ButtonAction::Pressed {
            *save_ui = None;
            mark_dirty(self);
            return true;
        }
        if c.up == ButtonAction::Pressed || c.up == ButtonAction::HeldRepeating {
            *save_sel = (*save_sel + SAVE_SLOTS - 1) % SAVE_SLOTS;
            mark_dirty(self);
            return true;
        }
        if c.down == ButtonAction::Pressed || c.down == ButtonAction::HeldRepeating {
            *save_sel = (*save_sel + 1) % SAVE_SLOTS;
            mark_dirty(self);
            return true;
        }
        if c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed {
            match mode {
                page_celeste::SaveUiMode::Save => {
                    self.saves.celeste.slots[*save_sel] = Some(game.checkpoint());
                    self.saves.pending_celeste = Some(self.saves.celeste);
                    *save_ui = None;
                    mark_dirty(self);
                    return true;
                }
                page_celeste::SaveUiMode::Load => {
                    if let Some(cp) = self.saves.celeste.slots[*save_sel] {
                        self.saves.pending_celeste_load = Some(cp);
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
        let mut pico8 = Pico8State::new();
        {
            let mut screen = Pico8Screen::state_only(&mut pico8);
            game.init(&mut screen);
            if let Some(cp) = self.saves.pending_celeste_load.take() {
                game.load_checkpoint(&cp, &mut screen);
            }
        }
        self.session = Some(GameSession::Celeste {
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
