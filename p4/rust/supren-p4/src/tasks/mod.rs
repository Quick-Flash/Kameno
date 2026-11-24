/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Task-side modules with the same paths as the RP2350 firmware, because
//! `define_settings!` generates code that calls `crate::tasks::storage`.

pub mod settings_state;
pub mod storage;
