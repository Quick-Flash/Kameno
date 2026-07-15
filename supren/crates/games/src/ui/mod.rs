/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Shared game rendering infrastructure — display constants, the block-art
//! kit, and grid-board geometry. Only compiled when the `render` feature is
//! enabled (the firmware display target); host-only tests skip this entirely.

pub mod board;
pub mod display;
pub mod game_theme;
pub mod initials;
pub mod pause;
pub mod scores;
