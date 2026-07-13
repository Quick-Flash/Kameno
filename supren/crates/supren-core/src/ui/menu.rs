/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::EncoderAction;
use crate::io::{ButtonAction, UIControls};
use embassy_time::Instant;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MenuState {
    Startup {
        startup_time: Instant,
    },
    MainMenu,
    Calibration,
    Settings,
    SettingsGroup(u8),
    ProfileSelect,
    About,
    Menu,
    /// Games list — pick a game to play.
    Games,
    /// The active game's start menu (renderer routes on its `active_game`).
    GameMenu,
    /// The active game, playing.
    GamePlay,
    /// In-game pause menu (center held during gameplay).
    GamePause,
    /// The active game's score tables.
    GameScores,
    /// Arcade-style initials entry after making a score table.
    GameInitials,
    /// A game's options page (game-specific rows; renderer routes on active_game).
    GameOptions,
}

impl MenuState {
    pub fn page_id(self) -> u16 {
        match self {
            MenuState::Startup { .. } => 0,
            MenuState::MainMenu => 1,
            MenuState::Calibration => 2,
            MenuState::Settings => 3,
            MenuState::SettingsGroup(g) => 0x0100 | g as u16,
            MenuState::ProfileSelect => 6,
            MenuState::About => 4,
            MenuState::Menu => 5,
            MenuState::Games => 7,
            MenuState::GamePlay => 8,
            MenuState::GamePause => 9,
            MenuState::GameScores => 10,
            MenuState::GameMenu => 11,
            MenuState::GameInitials => 12,
            MenuState::GameOptions => 13,
        }
    }
}

/// Top-level page router. Navigation menu is a full page (`MenuState::Menu`)
/// rather than an overlay, eliminating all overlay dirty-tracking complexity.
pub struct MenuSystem {
    pub current_page: MenuState,
    from_page: MenuState,
}

impl MenuSystem {
    pub fn new() -> Self {
        Self {
            current_page: MenuState::Startup {
                startup_time: Instant::now(),
            },
            from_page: MenuState::MainMenu,
        }
    }

    /// Navigate to the menu page, remembering the current page to return to.
    /// No-ops if already on the menu page.
    pub fn open_menu(&mut self) {
        if matches!(self.current_page, MenuState::Menu) {
            return;
        }
        self.from_page = match self.current_page {
            MenuState::Startup { .. } => MenuState::MainMenu,
            p => p,
        };
        self.current_page = MenuState::Menu;
    }

    /// Return to the page that was active when `open_menu` was called.
    pub fn exit_menu(&mut self) {
        self.current_page = self.from_page;
    }

    /// Page to return to when the user selects "Back" on the menu.
    pub fn from_page(&self) -> MenuState {
        self.from_page
    }
}

impl Default for MenuSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuSystem {
    pub fn transition(&mut self, startup_time_ms: u64) {
        if let MenuState::Startup { startup_time } = self.current_page
            && startup_time.elapsed().as_millis() >= startup_time_ms
        {
            self.current_page = MenuState::MainMenu;
        }
    }

    pub fn goto_page(&mut self, page: MenuState) {
        self.current_page = page;
    }

    pub fn goto_main(&mut self) {
        self.current_page = MenuState::MainMenu;
    }
}

#[derive(Debug, Clone, Copy)]
pub enum MenuAction {
    None,
    /// Encoder/d-pad moved: advance focus to next menu item.
    FocusNext,
    /// Encoder/d-pad moved: retreat focus to previous menu item.
    FocusPrev,
    /// Center button pressed: trigger the currently focused item.
    FocusTrigger,
    /// Left button pressed: renderer decides whether to cancel edit or navigate back.
    MenuBack,
    /// Right button held on the main menu: jump straight to profile switching.
    OpenProfileSelect,
}

fn encoder_direction(controls: UIControls) -> MenuAction {
    if controls.up == ButtonAction::Pressed
        || controls.up == ButtonAction::Held
        || controls.up == ButtonAction::HeldRepeating
        || controls.encoder == EncoderAction::ClockwiseDetent
    {
        MenuAction::FocusPrev
    } else if controls.down == ButtonAction::Pressed
        || controls.down == ButtonAction::Held
        || controls.down == ButtonAction::HeldRepeating
        || controls.encoder == EncoderAction::CounterClockwiseDetent
    {
        MenuAction::FocusNext
    } else if controls.center == ButtonAction::Pressed || controls.b == ButtonAction::Pressed {
        MenuAction::FocusTrigger
    } else {
        MenuAction::None
    }
}

fn menu_selection_state(menu: &mut MenuSystem, ui_controls: UIControls) -> MenuAction {
    if ui_controls.left == ButtonAction::Pressed {
        menu.exit_menu();
        MenuAction::None
    } else {
        encoder_direction(ui_controls)
    }
}

pub fn handle_ui_controls(menu: &mut MenuSystem, ui_controls: UIControls) -> MenuAction {
    // Back is "go back"/"cancel" everywhere in here — every arm below only
    // ever checks `left` for that, and Left no longer does (freed up for
    // pure directional use elsewhere, e.g. moving a cursor). Substituting
    // Back for Left once here covers every arm instead of duplicating the
    // check per arm.
    let ui_controls = UIControls {
        left: if ui_controls.back == ButtonAction::Pressed {
            ButtonAction::Pressed
        } else {
            ButtonAction::None
        },
        ..ui_controls
    };
    match menu.current_page {
        MenuState::Startup { .. } => {
            if ui_controls.center == ButtonAction::Held {
                menu.goto_main();
                MenuAction::None
            } else {
                MenuAction::None
            }
        }
        MenuState::Menu => menu_selection_state(menu, ui_controls),
        MenuState::Settings => {
            if ui_controls.left == ButtonAction::Pressed {
                menu.goto_page(MenuState::Menu);
                MenuAction::None
            } else if ui_controls.right == ButtonAction::Held {
                MenuAction::OpenProfileSelect
            } else if ui_controls.center == ButtonAction::Held
                || ui_controls.start == ButtonAction::Pressed
            {
                menu.open_menu();
                MenuAction::None
            } else {
                encoder_direction(ui_controls)
            }
        }
        MenuState::SettingsGroup(_) => {
            if ui_controls.left == ButtonAction::Pressed {
                MenuAction::MenuBack
            } else if ui_controls.center == ButtonAction::Held
                || ui_controls.start == ButtonAction::Pressed
            {
                menu.open_menu();
                MenuAction::None
            } else {
                encoder_direction(ui_controls)
            }
        }
        MenuState::ProfileSelect => {
            if ui_controls.left == ButtonAction::Pressed {
                MenuAction::MenuBack
            } else if ui_controls.center == ButtonAction::Held
                || ui_controls.start == ButtonAction::Pressed
            {
                menu.open_menu();
                MenuAction::None
            } else {
                encoder_direction(ui_controls)
            }
        }
        MenuState::MainMenu => {
            if ui_controls.right == ButtonAction::Held {
                MenuAction::OpenProfileSelect
            } else if ui_controls.center == ButtonAction::Held
                || ui_controls.start == ButtonAction::Pressed
            {
                menu.open_menu();
                MenuAction::None
            } else {
                MenuAction::None
            }
        }
        MenuState::Games => {
            if ui_controls.left == ButtonAction::Pressed {
                menu.goto_page(MenuState::Menu);
                MenuAction::None
            } else if ui_controls.center == ButtonAction::Held
                || ui_controls.start == ButtonAction::Pressed
            {
                menu.open_menu();
                MenuAction::None
            } else {
                encoder_direction(ui_controls)
            }
        }
        MenuState::GameMenu => {
            if ui_controls.left == ButtonAction::Pressed {
                menu.goto_page(MenuState::Games);
                MenuAction::None
            } else if ui_controls.center == ButtonAction::Held
                || ui_controls.start == ButtonAction::Pressed
            {
                menu.open_menu();
                MenuAction::None
            } else {
                encoder_direction(ui_controls)
            }
        }
        // Gameplay input is consumed by the renderer before `handle_ui_controls`
        // runs; only a held center or a Start press reaches this arm and
        // pauses the game (see `Renderer::handle_input`'s matching carve-out).
        MenuState::GamePlay => {
            if ui_controls.center == ButtonAction::Held
                || ui_controls.start == ButtonAction::Pressed
            {
                menu.goto_page(MenuState::GamePause);
            }
            MenuAction::None
        }
        // Initials entry consumes all input in the renderer; nothing (not even
        // the nav-menu shortcut) may navigate away mid-entry.
        MenuState::GameInitials => MenuAction::None,
        MenuState::GameOptions => {
            if ui_controls.left == ButtonAction::Pressed {
                // Renderer decides: cancel the value edit, or leave the page.
                MenuAction::MenuBack
            } else if ui_controls.center == ButtonAction::Held
                || ui_controls.start == ButtonAction::Pressed
            {
                menu.open_menu();
                MenuAction::None
            } else {
                encoder_direction(ui_controls)
            }
        }
        MenuState::GamePause => {
            if ui_controls.left == ButtonAction::Pressed {
                // Back resumes — mirrors "back = go back" everywhere else.
                menu.goto_page(MenuState::GamePlay);
                MenuAction::None
            } else if ui_controls.center == ButtonAction::Held
                || ui_controls.start == ButtonAction::Pressed
            {
                menu.open_menu();
                MenuAction::None
            } else {
                encoder_direction(ui_controls)
            }
        }
        MenuState::GameScores => {
            if ui_controls.left == ButtonAction::Pressed {
                menu.goto_page(MenuState::GameMenu);
                MenuAction::None
            } else if ui_controls.center == ButtonAction::Held
                || ui_controls.start == ButtonAction::Pressed
            {
                menu.open_menu();
                MenuAction::None
            } else {
                // Up/down (or encoder) toggles marathon <-> sprint tables.
                encoder_direction(ui_controls)
            }
        }
        _ => {
            if ui_controls.center == ButtonAction::Held
                || ui_controls.start == ButtonAction::Pressed
            {
                menu.open_menu();
                MenuAction::None
            } else {
                MenuAction::None
            }
        }
    }
}
