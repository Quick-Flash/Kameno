/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! One module per `MenuState` page — each owns its own render function and
//! whatever rendering-only helpers (text layout, formatting macros, images)
//! only it needs. Region layout (`RegionId`), shared theme colors/fonts, and
//! `DisplayData` stay in `super::display`: matrix-gui needs one `RegionId`
//! space across all pages (they share `WidgetStates`/`RenderState`), and a
//! shared `Style` is what makes the theme swappable as a unit.

pub mod about;
pub mod arduventure;
pub mod blockdude;
pub mod blockdude_art;
pub mod blockdude_levels;
pub mod blockdude_menu;
pub mod blockdude_theme;
pub mod board;
pub mod calibration;
pub mod celeste;
pub mod game2048;
pub mod game2048_menu;
pub mod game2048_theme;
pub mod game_decor;
pub mod game_initials;
pub mod game_pause;
pub mod game_scores;
pub mod game_theme;
pub mod games;
pub mod main_menu;
pub mod minesweeper;
pub mod minesweeper_menu;
pub mod minesweeper_options;
pub mod minesweeper_theme;
pub mod nav_menu;
pub mod profile_select;
pub mod settings;
pub mod settings_group;
pub mod snake;
pub mod snake_menu;
pub mod snake_options;
pub mod snake_theme;
pub mod startup;
pub mod tetris;
pub mod tetris_menu;
pub mod tetris_options;
pub mod tetris_theme;
pub mod uncleworm;
pub mod uncleworm_menu;
pub mod uncleworm_options;
pub mod uncleworm_theme;
