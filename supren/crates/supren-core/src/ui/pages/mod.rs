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
pub mod calibration;
pub mod game_pause;
pub mod games;
pub mod high_scores;
pub mod main_menu;
pub mod nav_menu;
pub mod profile_select;
pub mod settings;
pub mod settings_group;
pub mod startup;
pub mod tetris;
pub mod tetris_initials;
pub mod tetris_menu;
pub mod tetris_options;
pub mod tetris_theme;
