/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Settings storage. The path matters: `define_settings!` generates code
//! that calls `crate::settings::storage`.

pub mod settings_state;
pub mod storage;
