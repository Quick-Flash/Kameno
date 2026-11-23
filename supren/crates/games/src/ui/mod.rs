/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Shared game rendering infrastructure — display constants, the block-art
//! kit, grid-board geometry, and shared UI helpers.

pub mod board;
pub mod controls;
pub mod display;
pub mod emu_menu;
pub mod game_theme;
pub mod initials;
pub mod menu_nav;
pub mod pause;
pub mod scores;

pub use menu_nav::MenuNav;
