/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The frame's screens. Each has a model (what it shows), a layout used both
//! to draw and to hit-test, and `draw`/`hit` functions.

pub mod app;
pub mod controller;
pub mod gamepad;
pub mod groups;
pub mod home;
pub mod library;
pub mod music;
pub mod options;
pub mod overlay;
pub mod place;
pub mod recipes;
pub mod scores;
pub mod settings;
pub mod shelf;
pub mod sleep;
pub mod status;
pub mod sticks;
pub mod wifi;
