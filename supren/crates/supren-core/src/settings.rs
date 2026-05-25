/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::io::{
    Active, EncoderConfig, InputConfig, RadioIOConfig, SwitchesConfig, THREE_POS_SWITCH_MAX_COUNT,
    TWO_POS_SWITCH_MAX_COUNT, ThreePosSwitchConfig, TrimButtonsConfig, TwoPosSwitchConfig,
    UIButtonsConfig,
};
use supren_settings_macros::define_settings;

pub const VERSION: u16 = 0;
pub const NUM_PROFILES: usize = 64;

define_settings! {
    pub struct GlobalSettings {
        #[readonly]
        version: u16 = VERSION,
        active_profile: u8 = 0 in 0..=63,
        auto_save_interval: u8 = 10 in 0..=60,
        target_fps: u16 = 60 in 10..=120,
        volume: u8 = 25 in 0..=100,
        startup_time_ms: u16 = 3000 in 0..=10000,
        animation_time_ms: u16 = 2000 in 0..=5000,

        io_config: RadioIOConfig {
            ui: UIButtonsConfig {
                left: InputConfig {
                    pin: u8 = 0 in 0..=29,
                    active: Active = Active::Low,
                },
                up: InputConfig {
                    pin: u8 = 1 in 0..=29,
                    active: Active = Active::Low,
                },
                right: InputConfig {
                    pin: u8 = 2 in 0..=29,
                    active: Active = Active::Low,
                },
                down: InputConfig {
                    pin: u8 = 3 in 0..=29,
                    active: Active = Active::Low,
                },
                center: InputConfig {
                    pin: u8 = 4 in 0..=29,
                    active: Active = Active::Low,
                },
            },
            encoder: EncoderConfig {
                a: InputConfig {
                    pin: u8 = 5 in 0..=29,
                    active: Active = Active::Low,
                },
                b: InputConfig {
                    pin: u8 = 6 in 0..=29,
                    active: Active = Active::Low,
                },
            },
            trims: TrimButtonsConfig {
                roll_up: InputConfig {
                    pin: u8 = 7 in 0..=29,
                    active: Active = Active::Low,
                },
                roll_down: InputConfig {
                    pin: u8 = 8 in 0..=29,
                    active: Active = Active::Low,
                },
                pitch_up: InputConfig {
                    pin: u8 = 9 in 0..=29,
                    active: Active = Active::Low,
                },
                pitch_down: InputConfig {
                    pin: u8 = 10 in 0..=29,
                    active: Active = Active::Low,
                },
                yaw_up: InputConfig {
                    pin: u8 = 11 in 0..=29,
                    active: Active = Active::Low,
                },
                yaw_down: InputConfig {
                    pin: u8 = 12 in 0..=29,
                    active: Active = Active::Low,
                },
                throttle_up: InputConfig {
                    pin: u8 = 13 in 0..=29,
                    active: Active = Active::Low,
                },
                throttle_down: InputConfig {
                    pin: u8 = 14 in 0..=29,
                    active: Active = Active::Low,
                },
            },
            switches: SwitchesConfig {
                two_pos: [TwoPosSwitchConfig; TWO_POS_SWITCH_MAX_COUNT = 4] {
                    pin: InputConfig {
                        pin: u8 = 15 step 1 in 0..=29,
                        active: Active = Active::Low,
                    },
                },
                three_pos: [ThreePosSwitchConfig; THREE_POS_SWITCH_MAX_COUNT = 4] {
                    high: InputConfig {
                        pin: u8 = (15 + TWO_POS_SWITCH_MAX_COUNT) as u8 step 2 in 0..=29,
                        active: Active = Active::Low,
                    },
                    low: InputConfig {
                        pin: u8 = (15 + TWO_POS_SWITCH_MAX_COUNT + 1) as u8 step 2 in 0..=29,
                        active: Active = Active::Low,
                    },
                },
            },
        },
    }

    pub struct Profile {
        name: [u8; 16] = "",
        counter: u32 = 0 in 0..=4294967295,
        brightness: u8 = 128 in 0..=255,
        contrast: u8 = 128 in 0..=255,
        gamma: f32 = 2.2 in 0.5..=5.0,
        pixel_clock: u32 = 25000000 in 0..=100000000,
    }

    registry {
        global_settings: GlobalSettings,
        profiles: Profile[64],
    }
}
