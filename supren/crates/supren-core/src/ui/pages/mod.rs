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
pub mod calibration;
pub mod channels;
pub mod common;
pub mod elrs;
pub mod games;
pub mod hid_outputs;
pub mod main_menu;
pub mod music;
pub mod nav_menu;
pub mod profile_select;
pub mod raw_inputs;
pub mod roms;
pub mod settings;
pub mod settings_group;
pub mod settings_group_data;
pub mod startup;
pub mod stick_inputs;
pub(crate) mod widgets;
