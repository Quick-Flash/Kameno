/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![no_std]

pub mod app;
pub mod io;
pub mod settings;
pub mod ui;

// Re-export key types
pub use app::{App, AppConfig, AppState};
pub use io::{
    ButtonAction, EncoderAction, RadioIO, RadioIOConfig, RadioIOState, Switches,
    ThreePosSwitchPosition, TrimButtons, TwoPosSwitchPosition, UIControls,
};
pub use settings::{AppCache, GlobalSettings, NUM_PROFILES, Profile, StorageKey, VERSION};
pub use ui::display::DisplayData;
