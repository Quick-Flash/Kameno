/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::io::{
    ButtonAction, UIControls, is_menu_cancel, is_menu_confirm, is_menu_next, is_menu_previous,
    is_system_menu_open,
};
use crate::time::InstantExt as _;
use embassy_time::Instant;
use supren_no_panic::no_panic;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MenuState {
    Startup {
        startup_time: Instant,
    },
    MainMenu,
    ButtonCalibration,
    StickCalibration,
    RawInputs,
    HidOutputs,
    StickInputs,
    Settings,
    SettingsGroup(u8),
    ProfileSelect,
    About,
    Menu,
    /// Games list — pick a game to play.
    Games,
    /// The active game, playing — each game manages its own menu, options,
    /// pause, scores, and initials entry internally (see `GamesHost`), so
    /// this is the only games-related page the app-wide nav system needs.
    GamePlay,
    /// Music browser and now-playing controls for `/MUSIC`.
    Music,
    /// A console's ROMs, picked from the games page.
    RomList,
    /// ExpressLRS link status.
    Elrs,
    /// ExpressLRS module settings tree.
    ElrsConfig,
    /// The active profile's ELRS channel map.
    ElrsChannels,
}

impl MenuState {
    #[no_panic]
    pub fn page_id(self) -> u16 {
        match self {
            MenuState::Startup { .. } => 0,
            MenuState::MainMenu => 1,
            MenuState::ButtonCalibration => 2,
            MenuState::StickCalibration => 11,
            MenuState::RawInputs => 9,
            MenuState::HidOutputs => 13,
            MenuState::StickInputs => 10,
            MenuState::Settings => 3,
            MenuState::SettingsGroup(g) => 0x0100 | g as u16,
            MenuState::ProfileSelect => 6,
            MenuState::About => 4,
            MenuState::Menu => 5,
            MenuState::Games => 7,
            MenuState::GamePlay => 8,
            MenuState::Music => 12,
            MenuState::Elrs => 14,
            MenuState::ElrsConfig => 15,
            MenuState::RomList => 16,
            MenuState::ElrsChannels => 17,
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
    #[no_panic]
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
    #[no_panic]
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
    #[no_panic]
    pub fn exit_menu(&mut self) {
        self.current_page = self.from_page;
    }
}

impl Default for MenuSystem {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

impl MenuSystem {
    #[no_panic]
    pub fn transition(&mut self, startup_time_ms: u64) {
        if let MenuState::Startup { startup_time } = self.current_page
            && Instant::now()
                .wrapping_duration_since(startup_time)
                .as_millis()
                >= startup_time_ms
        {
            self.current_page = MenuState::MainMenu;
        }
    }

    #[no_panic]
    pub fn goto_page(&mut self, page: MenuState) {
        self.current_page = page;
    }

    #[no_panic]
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
    /// Left/right pressed on the main menu: move between tile columns.
    FocusLeft,
    FocusRight,
}

#[no_panic]
fn encoder_direction(controls: UIControls) -> MenuAction {
    if is_menu_previous(controls.up, controls.encoder) {
        MenuAction::FocusPrev
    } else if is_menu_next(controls.down, controls.encoder) {
        MenuAction::FocusNext
    } else if is_menu_confirm(controls.center, controls.b) {
        MenuAction::FocusTrigger
    } else {
        MenuAction::None
    }
}

#[no_panic]
fn menu_selection_state(menu: &mut MenuSystem, ui_controls: UIControls) -> MenuAction {
    if ui_controls.left == ButtonAction::Pressed {
        menu.exit_menu();
        MenuAction::None
    } else {
        encoder_direction(ui_controls)
    }
}

#[no_panic]
pub fn handle_ui_controls(menu: &mut MenuSystem, ui_controls: UIControls) -> MenuAction {
    let (physical_left, physical_right) = (ui_controls.left, ui_controls.right);
    // Back is "go back"/"cancel" everywhere in here — every arm below only
    // ever checks `left` for that, and Left no longer does (freed up for
    // pure directional use elsewhere, e.g. moving a cursor). Substituting
    // Back for Left once here covers every arm instead of duplicating the
    // check per arm.
    let ui_controls = UIControls {
        left: if is_menu_cancel(ui_controls.back) {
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
        MenuState::Menu | MenuState::Games | MenuState::RomList | MenuState::ElrsChannels
            if physical_left == ButtonAction::Pressed =>
        {
            MenuAction::FocusLeft
        }
        MenuState::Menu | MenuState::Games | MenuState::RomList | MenuState::ElrsChannels
            if physical_right == ButtonAction::Pressed =>
        {
            MenuAction::FocusRight
        }
        MenuState::Menu => menu_selection_state(menu, ui_controls),
        MenuState::Settings => {
            if ui_controls.left == ButtonAction::Pressed {
                menu.goto_page(MenuState::Menu);
                MenuAction::None
            } else if ui_controls.right == ButtonAction::Held {
                MenuAction::OpenProfileSelect
            } else if is_system_menu_open(ui_controls.center, ui_controls.start) {
                menu.open_menu();
                MenuAction::None
            } else {
                encoder_direction(ui_controls)
            }
        }
        MenuState::SettingsGroup(_) => {
            if ui_controls.left == ButtonAction::Pressed {
                MenuAction::MenuBack
            } else if is_system_menu_open(ui_controls.center, ui_controls.start) {
                menu.open_menu();
                MenuAction::None
            } else {
                encoder_direction(ui_controls)
            }
        }
        MenuState::ProfileSelect => {
            if ui_controls.left == ButtonAction::Pressed {
                MenuAction::MenuBack
            } else if is_system_menu_open(ui_controls.center, ui_controls.start) {
                menu.open_menu();
                MenuAction::None
            } else {
                encoder_direction(ui_controls)
            }
        }
        MenuState::MainMenu => {
            if ui_controls.right == ButtonAction::Held {
                MenuAction::OpenProfileSelect
            } else if is_system_menu_open(ui_controls.center, ui_controls.start) {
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
            } else if is_system_menu_open(ui_controls.center, ui_controls.start) {
                menu.open_menu();
                MenuAction::None
            } else {
                encoder_direction(ui_controls)
            }
        }
        MenuState::Elrs | MenuState::ElrsConfig | MenuState::ElrsChannels => {
            if ui_controls.left == ButtonAction::Pressed {
                MenuAction::MenuBack
            } else if is_system_menu_open(ui_controls.center, ui_controls.start) {
                menu.open_menu();
                MenuAction::None
            } else {
                encoder_direction(ui_controls)
            }
        }
        MenuState::Music | MenuState::RomList => {
            if ui_controls.left == ButtonAction::Pressed {
                // `Music`'s own `handle_input` arm decides what "back" means
                // (leave the NowPlaying sub-view, or leave the page) — it
                // needs to see this as an action, not a direct page jump.
                MenuAction::MenuBack
            } else if is_system_menu_open(ui_controls.center, ui_controls.start) {
                menu.open_menu();
                MenuAction::None
            } else {
                encoder_direction(ui_controls)
            }
        }
        // `MenuState::GamePlay` and calibration pages also fall
        // through to this generic arm on paper — but both are given an
        // early return in `Renderer::handle_input` before this function is
        // ever called, so neither actually reaches here in practice.
        // GamePlay: self-contained games (`GamesHost`) consume all input
        // themselves while active. Calibration: it owns input entirely via
        // raw (unmapped) GPIO samples fed through `feed_raw_io` — running
        // *mapped* `UIControls` through this match would let a physical
        // button the *old* stored mapping happens to call `center`/`start`
        // trigger the "open menu" shortcut below mid-calibration, exiting
        // the wizard on the very input it's there to relearn. Nothing left
        // to special-case here for either.
        _ => {
            if is_system_menu_open(ui_controls.center, ui_controls.start) {
                menu.open_menu();
                MenuAction::None
            } else {
                MenuAction::None
            }
        }
    }
}
