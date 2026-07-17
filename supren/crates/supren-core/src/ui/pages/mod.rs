/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! One module per non-game `MenuState` page — each owns its own render
//! function and whatever rendering-only helpers (text layout, formatting
//! macros, images) only it needs. Region layout (`RegionId`), shared
//! theme colors/fonts stay in `super::display`:
//! matrix-gui needs one `RegionId` space across all pages (they share
//! `WidgetStates`/`RenderState`), and a shared `Style` is what makes the
//! theme swappable as a unit.
//!
//! Games own their own rendering entirely inside the `games` crate — see
//! `GamesHost`. This crate has no per-game pages left: `GamesHost::draw`
//! and `GamesHost::draw_raw` cover every game, and `RawPixelBytes`
//! (`ui/display.rs`) is the only piece of raw-framebuffer plumbing that
//! has to stay here (orphan rule — see its doc comment).

pub mod about;
pub mod alt_about;
pub mod alt_common;
pub mod alt_games;
pub mod alt_main_menu;
pub mod alt_nav_menu;
pub mod alt_profile_select;
pub mod alt_settings;
pub mod alt_settings_group;
pub mod calibration;
pub mod games;
pub mod main_menu;
pub mod nav_menu;
pub mod profile_select;
pub mod settings;
pub mod settings_group;
pub mod startup;
