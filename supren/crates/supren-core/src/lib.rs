/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![no_std]

pub mod adc_ring;
pub mod audio_codec;
pub mod boot_config;
pub mod cpu_stats;
pub mod crsf;
pub mod crsf_field;
pub mod crsf_link;
pub mod elrs_menu;
pub mod io;
pub mod playback;
pub mod settings;
pub mod telemetry;
pub mod time;
pub mod ui;

// Re-export key types
pub use boot_config::{BootConfig, OverclockPreset};
pub use io::{
    ButtonAction, EncoderAction, RadioIO, RadioIOConfig, RadioIOState, Switches,
    ThreePosSwitchPosition, TrimButtons, TwoPosSwitchPosition, UIControls,
};
pub use settings::*;
