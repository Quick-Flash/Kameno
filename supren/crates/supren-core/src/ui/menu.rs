/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::EncoderAction;
use crate::io::{ButtonAction, UIControls};
use crate::ui::display::DISPLAY_WIDTH;
use embassy_time::Instant;
use embedded_graphics::{
    mono_font::{MonoTextStyle, ascii::FONT_6X10},
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
    text::{Alignment, Text},
};

// Color constants for binary display
const COLOR_TEXT: BinaryColor = BinaryColor::On;
const COLOR_HIGHLIGHT: BinaryColor = BinaryColor::On;
const COLOR_BACKGROUND: BinaryColor = BinaryColor::Off;

const MENU_OVERLAY_PADDING: i32 = 10;
const MENU_ITEM_HEIGHT: i32 = 16;
const MENU_START_Y: i32 = 30;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MenuState {
    Startup { startup_time: Instant },
    MainMenu,
    Calibration,
    Settings,
    About,
}

/// Simple page/state manager with optional menu overlay
pub struct MenuSystem {
    pub current_page: MenuState,
    pub menu_open: bool,           // Whether the menu overlay is shown
    pub selected_item: usize,      // Currently selected menu item (0-3)
    menu_items: [&'static str; 5], // Menu item labels
}

impl MenuSystem {
    pub fn new() -> Self {
        Self {
            current_page: MenuState::Startup {
                startup_time: Instant::now(),
            },
            menu_open: false,
            selected_item: 0,
            menu_items: ["Main", "Calibration", "Settings", "About", "Exit"],
        }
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
        self.menu_open = false; // Close menu when changing pages
    }

    pub fn goto_main(&mut self) {
        self.current_page = MenuState::MainMenu;
        self.menu_open = false;
    }

    pub fn toggle_menu(&mut self) {
        self.menu_open = !self.menu_open;
        if self.menu_open {
            self.selected_item = 0; // Reset selection when opening
        }
    }

    pub fn navigate_up(&mut self) {
        if self.selected_item > 0 {
            self.selected_item -= 1;
        } else {
            self.selected_item = self.menu_items.len() - 1; // Wrap to bottom
        }
    }

    pub fn navigate_down(&mut self) {
        if self.selected_item < self.menu_items.len() - 1 {
            self.selected_item += 1;
        } else {
            self.selected_item = 0; // Wrap to top
        }
    }

    pub fn select_current(&mut self) -> MenuAction {
        if self.menu_open {
            match self.selected_item {
                0 => {
                    self.goto_page(MenuState::MainMenu);
                    MenuAction::GotoPage(MenuState::MainMenu)
                }
                1 => {
                    self.goto_page(MenuState::Calibration);
                    MenuAction::GotoPage(MenuState::Calibration)
                }
                2 => {
                    self.goto_page(MenuState::Settings);
                    MenuAction::GotoPage(MenuState::Settings)
                }
                3 => {
                    self.goto_page(MenuState::About);
                    MenuAction::GotoPage(MenuState::About)
                }
                4 => {
                    self.menu_open = false;
                    MenuAction::Exit
                }
                _ => MenuAction::None,
            }
        } else {
            MenuAction::None
        }
    }

    /// Draw the menu overlay (only when menu_open is true)
    /// Call this AFTER drawing your page content to overlay the menu on top
    pub fn draw_menu_overlay<D>(&self, display: &mut D)
    where
        D: DrawTarget<Color = BinaryColor>,
    {
        if !self.menu_open {
            return; // Don't draw if menu is closed
        }

        // Calculate menu dimensions
        let menu_width = DISPLAY_WIDTH - (MENU_OVERLAY_PADDING * 2);
        let menu_height = 20 + (self.menu_items.len() as i32 * MENU_ITEM_HEIGHT);

        // Draw semi-transparent background (actually just a dark box for binary display)
        Rectangle::new(
            Point::new(MENU_OVERLAY_PADDING, MENU_START_Y),
            Size::new(menu_width as u32, menu_height as u32),
        )
        .into_styled(PrimitiveStyle::with_fill(COLOR_BACKGROUND))
        .draw(display)
        .ok();

        // Draw border
        Rectangle::new(
            Point::new(MENU_OVERLAY_PADDING, MENU_START_Y),
            Size::new(menu_width as u32, menu_height as u32),
        )
        .into_styled(PrimitiveStyle::with_stroke(COLOR_TEXT, 2))
        .draw(display)
        .ok();

        // Draw title
        let text_style = MonoTextStyle::new(&FONT_6X10, COLOR_TEXT);
        Text::with_alignment(
            "MENU",
            Point::new(DISPLAY_WIDTH / 2, MENU_START_Y + 12),
            text_style,
            Alignment::Center,
        )
        .draw(display)
        .ok();

        // Draw menu items
        let items_start_y = MENU_START_Y + 20;
        for (index, item) in self.menu_items.iter().enumerate() {
            let y_pos = items_start_y + (index as i32 * MENU_ITEM_HEIGHT);
            self.draw_menu_item(display, item, y_pos, index == self.selected_item);
        }
    }

    /// Draw a single menu item
    fn draw_menu_item<D>(&self, display: &mut D, label: &str, y_pos: i32, is_selected: bool)
    where
        D: DrawTarget<Color = BinaryColor>,
    {
        let item_x = MENU_OVERLAY_PADDING + 5;
        let item_width = DISPLAY_WIDTH - (MENU_OVERLAY_PADDING * 2) - 10;

        if is_selected {
            // Draw highlight box for selected item
            Rectangle::new(
                Point::new(item_x, y_pos),
                Size::new(item_width as u32, (MENU_ITEM_HEIGHT - 2) as u32),
            )
            .into_styled(PrimitiveStyle::with_fill(COLOR_HIGHLIGHT))
            .draw(display)
            .ok();

            // Draw border
            Rectangle::new(
                Point::new(item_x, y_pos),
                Size::new(item_width as u32, (MENU_ITEM_HEIGHT - 2) as u32),
            )
            .into_styled(PrimitiveStyle::with_stroke(COLOR_TEXT, 1))
            .draw(display)
            .ok();

            // Draw text with inverted colors for selected item
            let text_style = MonoTextStyle::new(&FONT_6X10, COLOR_BACKGROUND);
            Text::new(label, Point::new(item_x + 4, y_pos + 10), text_style)
                .draw(display)
                .ok();
        } else {
            // Draw text normally for non-selected items
            let text_style = MonoTextStyle::new(&FONT_6X10, COLOR_TEXT);
            Text::new(label, Point::new(item_x + 4, y_pos + 10), text_style)
                .draw(display)
                .ok();
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum MenuAction {
    None,
    GotoPage(MenuState),
    Exit,
}

fn menu_selection_state(menu: &mut MenuSystem, ui_controls: UIControls) -> MenuAction {
    // Menu is open, handle navigation
    if ui_controls.up == ButtonAction::Pressed
        || ui_controls.up == ButtonAction::Held
        || ui_controls.up == ButtonAction::HeldRepeating
        || ui_controls.encoder == EncoderAction::ClockwiseDetent
    {
        menu.navigate_up();
        MenuAction::None
    } else if ui_controls.down == ButtonAction::Pressed
        || ui_controls.down == ButtonAction::Held
        || ui_controls.down == ButtonAction::HeldRepeating
        || ui_controls.encoder == EncoderAction::CounterClockwiseDetent
    {
        menu.navigate_down();
        MenuAction::None
    } else if ui_controls.left == ButtonAction::Pressed {
        menu.menu_open = false;
        MenuAction::None
    } else if ui_controls.center == ButtonAction::Pressed {
        menu.select_current();
        MenuAction::None
    } else {
        MenuAction::None
    }
}

pub fn handle_ui_controls(menu: &mut MenuSystem, ui_controls: UIControls) -> MenuAction {
    match menu.current_page {
        MenuState::Startup { .. } => {
            // During startup, allow skipping to main menu
            if ui_controls.center == ButtonAction::Held {
                menu.goto_main();
                MenuAction::GotoPage(MenuState::MainMenu)
            } else {
                MenuAction::None
            }
        }
        MenuState::MainMenu => {
            if menu.menu_open {
                menu_selection_state(menu, ui_controls)
            } else {
                // Menu is closed, only respond to Select to open it
                if ui_controls.center == ButtonAction::Held {
                    menu.toggle_menu();
                    MenuAction::None
                } else {
                    MenuAction::None
                }
                // ButtonEvent::Back => MenuAction::Exit, // Optional: exit app
            }
        }
        MenuState::Calibration => {
            if menu.menu_open {
                menu_selection_state(menu, ui_controls)
            } else {
                // Menu is closed, only respond to Select to open it
                if ui_controls.center == ButtonAction::Held {
                    menu.toggle_menu();
                    MenuAction::None
                } else {
                    MenuAction::None
                }
                // ButtonEvent::Back => MenuAction::Exit, // Optional: exit app
            }
        }
        MenuState::Settings => {
            if menu.menu_open {
                menu_selection_state(menu, ui_controls)
            } else {
                // Menu is closed, only respond to Select to open it
                if ui_controls.center == ButtonAction::Held {
                    menu.toggle_menu();
                    MenuAction::None
                } else {
                    MenuAction::None
                }
                // ButtonEvent::Back => MenuAction::Exit, // Optional: exit app
            }
        }
        MenuState::About => {
            if menu.menu_open {
                menu_selection_state(menu, ui_controls)
            } else {
                // Menu is closed, only respond to Select to open it
                if ui_controls.center == ButtonAction::Held {
                    menu.toggle_menu();
                    MenuAction::None
                } else {
                    MenuAction::None
                }
                // ButtonEvent::Back => MenuAction::Exit, // Optional: exit app
            }
        }
    }
}
