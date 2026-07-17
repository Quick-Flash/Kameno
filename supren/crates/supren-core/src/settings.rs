/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::boot_config::OverclockPreset;
use supren_settings_macros::define_settings;

pub const VERSION: u16 = 0;
pub const NUM_PROFILES: usize = 64;
/// `entity_group` index of the `Profile` registry entry — matches its
/// position (0-based) in the `registry { ... }` block below.
pub const PROFILES_ENTITY_GROUP: u8 = 1;

define_settings! {
    pub struct GlobalSettings {
        #[readonly]
        version: u16 = VERSION,
        auto_save_interval: u8 = 250 in 1..=250,
        target_fps: u16 = 60 in 60..=120,
        volume: u8 = 25 in 0..=100,
        backlight: u8 = 80 in 5..=100,
        startup_time_ms: u16 = 3000 in 0..=10000,
        animation_time_ms: u16 = 2000 in 0..=5000,
        overclock_preset: OverclockPreset = OverclockPreset::Mhz275, // TODO find more valid clock settings
        alt_main_menu: bool = false,
    }

    pub struct Profile {
        name: [u8; 16] = "",
        counter: u32 = 0 in 0..=4294967295,
    }

    registry {
        global_settings: GlobalSettings,
        profiles: Profile[NUM_PROFILES],
    }
}
