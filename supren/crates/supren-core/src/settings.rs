/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use supren_settings_macros::protocol_settings;

use crate::io::{
    Active, EncoderConfig, InputConfig, RadioIOConfig, SwitchesConfig, ThreePosSwitchConfig,
    TrimButtonsConfig, TwoPosSwitchConfig, UIButtonsConfig,
};

pub const VERSION: u16 = 0;
pub const NUM_PROFILES: usize = 64;

supren_settings_macros::protocol_defaults! {
    pub struct GlobalSettings {
        pub version: readOnly!(type = u16, value = VERSION),
        pub active_profile: constraint!(type = u8, default = 0, min = 0, max = 63),
        pub auto_save_interval: constraint!(type = u8, default = 10, min = 0, max = 60),
        pub target_fps: constraint!(type = u16, default = 60, min = 10, max = 240),
        pub volume: constraint!(type = u8, default = 25, min = 0, max = 100),
        pub startup_time_ms: constraint!(type = u16, default = 3000, min = 0, max = 10000),
        pub animation_time_ms: constraint!(type = u16, default = 2000, min = 0, max = 5000),
        pub io_config: RadioIOConfig {
            ui: UIButtonsConfig {
                left: InputConfig {
                    pin: constraint!(type = u8, default = 0, min = 0, max = 31),
                    active: enumDefault!(type = Active, default = Active::Low),
                },
                up: InputConfig {
                    pin: constraint!(type = u8, default = 1, min = 0, max = 31),
                    active: enumDefault!(type = Active, default = Active::Low),
                },
                right: InputConfig {
                    pin: constraint!(type = u8, default = 2, min = 0, max = 31),
                    active: enumDefault!(type = Active, default = Active::Low),
                },
                down: InputConfig {
                    pin: constraint!(type = u8, default = 3, min = 0, max = 31),
                    active: enumDefault!(type = Active, default = Active::Low),
                },
                center: InputConfig {
                    pin: constraint!(type = u8, default = 4, min = 0, max = 31),
                    active: enumDefault!(type = Active, default = Active::Low),
                },
            },
            encoder: EncoderConfig {
                a: InputConfig {
                    pin: constraint!(type = u8, default = 5, min = 0, max = 31),
                    active: enumDefault!(type = Active, default = Active::Low),
                },
                b: InputConfig {
                    pin: constraint!(type = u8, default = 6, min = 0, max = 31),
                    active: enumDefault!(type = Active, default = Active::Low),
                },
            },
            trims: TrimButtonsConfig {
                roll_up: InputConfig {
                    pin: constraint!(type = u8, default = 7, min = 0, max = 31),
                    active: enumDefault!(type = Active, default = Active::Low),
                },
                roll_down: InputConfig {
                    pin: constraint!(type = u8, default = 8, min = 0, max = 31),
                    active: enumDefault!(type = Active, default = Active::Low),
                },
                pitch_up: InputConfig {
                    pin: constraint!(type = u8, default = 9, min = 0, max = 31),
                    active: enumDefault!(type = Active, default = Active::Low),
                },
                pitch_down: InputConfig {
                    pin: constraint!(type = u8, default = 10, min = 0, max = 31),
                    active: enumDefault!(type = Active, default = Active::Low),
                },
                yaw_up: InputConfig {
                    pin: constraint!(type = u8, default = 11, min = 0, max = 31),
                    active: enumDefault!(type = Active, default = Active::Low),
                },
                yaw_down: InputConfig {
                    pin: constraint!(type = u8, default = 12, min = 0, max = 31),
                    active: enumDefault!(type = Active, default = Active::Low),
                },
                throttle_up: InputConfig {
                    pin: constraint!(type = u8, default = 13, min = 0, max = 31),
                    active: enumDefault!(type = Active, default = Active::Low),
                },
                throttle_down: InputConfig {
                    pin: constraint!(type = u8, default = 14, min = 0, max = 31),
                    active: enumDefault!(type = Active, default = Active::Low),
                },
            },
            switches: SwitchesConfig {
                two_pos: [
                    TwoPosSwitchConfig {
                        pin: InputConfig {
                            pin: constraint!(type = u8, default = 15, min = 0, max = 31),
                            active: enumDefault!(type = Active, default = Active::Low),
                        },
                    },
                    TwoPosSwitchConfig {
                        pin: InputConfig {
                            pin: constraint!(type = u8, default = 16, min = 0, max = 31),
                            active: enumDefault!(type = Active, default = Active::Low),
                        },
                    },
                    TwoPosSwitchConfig {
                        pin: InputConfig {
                            pin: constraint!(type = u8, default = 17, min = 0, max = 31),
                            active: enumDefault!(type = Active, default = Active::Low),
                        },
                    },
                    TwoPosSwitchConfig {
                        pin: InputConfig {
                            pin: constraint!(type = u8, default = 18, min = 0, max = 31),
                            active: enumDefault!(type = Active, default = Active::Low),
                        },
                    },
                ],
                three_pos: [
                    ThreePosSwitchConfig {
                        high: InputConfig {
                            pin: constraint!(type = u8, default = 19, min = 0, max = 31),
                            active: enumDefault!(type = Active, default = Active::Low),
                        },
                        low: InputConfig {
                            pin: constraint!(type = u8, default = 20, min = 0, max = 31),
                            active: enumDefault!(type = Active, default = Active::Low),
                        },
                    },
                    ThreePosSwitchConfig {
                        high: InputConfig {
                            pin: constraint!(type = u8, default = 21, min = 0, max = 31),
                            active: enumDefault!(type = Active, default = Active::Low),
                        },
                        low: InputConfig {
                            pin: constraint!(type = u8, default = 22, min = 0, max = 31),
                            active: enumDefault!(type = Active, default = Active::Low),
                        },
                    },
                    ThreePosSwitchConfig {
                        high: InputConfig {
                            pin: constraint!(type = u8, default = 23, min = 0, max = 31),
                            active: enumDefault!(type = Active, default = Active::Low),
                        },
                        low: InputConfig {
                            pin: constraint!(type = u8, default = 24, min = 0, max = 31),
                            active: enumDefault!(type = Active, default = Active::Low),
                        },
                    },
                    ThreePosSwitchConfig {
                        high: InputConfig {
                            pin: constraint!(type = u8, default = 25, min = 0, max = 31),
                            active: enumDefault!(type = Active, default = Active::Low),
                        },
                        low: InputConfig {
                            pin: constraint!(type = u8, default = 26, min = 0, max = 31),
                            active: enumDefault!(type = Active, default = Active::Low),
                        },
                    },
                ],
            },
        },
    }
}

// const_default() is auto-generated by #[protocol_defaults] macro
// RadioIOConfig::const_default() provides the hardware pin configuration

// validate() method is auto-generated by protocol_defaults! macro
// It automatically clamps all constraint fields to their min/max ranges

// Default implementation is auto-generated by protocol_defaults! macro

supren_settings_macros::protocol_defaults! {
    pub struct Profile {
        pub name: textDefault!(type = [u8; 16], text = ""),
        pub counter: constraint!(type = u32, default = 0, min = 0, max = 4294967295),
        pub brightness: constraint!(type = u8, default = 128, min = 0, max = 255),
        pub contrast: constraint!(type = u8, default = 128, min = 0, max = 255),
        pub gamma: constraint!(type = f32, default = 2.2, min = 0.5, max = 5.0),
        pub pixel_clock: constraint!(type = u32, default = 25000000, min = 0, max = 100000000),
    }
}

// Add PartialEq for tests (macro already generates the other derives)
impl PartialEq for Profile {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.counter == other.counter
            && self.brightness == other.brightness
            && self.contrast == other.contrast
            && self.gamma == other.gamma
            && self.pixel_clock == other.pixel_clock
    }
}

// const_default() is auto-generated by #[protocol_defaults] macro

impl Profile {
    /// Set profile name from a string slice
    pub fn set_name(&mut self, name: &str) {
        let bytes = name.as_bytes();
        let len = bytes.len().min(16);
        self.name[..len].copy_from_slice(&bytes[..len]);
        // Zero the rest
        self.name[len..].fill(0);
    }

    /// Get profile name as a string
    pub fn name_str(&self) -> &str {
        let len = self.name.iter().position(|&c| c == 0).unwrap_or(16);
        core::str::from_utf8(&self.name[..len]).unwrap_or("")
    }
}

// Default implementation is auto-generated by #[protocol_defaults]

// Use protocol_settings to auto-generate StorageEntity implementations and AppCache
#[protocol_settings]
pub struct Settings {
    #[protocol(instances = 1)]
    global_settings: GlobalSettings,

    #[protocol(instances = 64)]
    profiles: Profile,
}

// AppCache is auto-generated by protocol_settings with these fields:
// - global_settings: GlobalSettings (non-instanced)
// - active_profiles: Profile (instanced, note the "active_" prefix)
//
// Default implementation is also auto-generated

// StorageEntity implementations are auto-generated by #[protocol_settings]
//
// GlobalSettings: storage_key = 1 (non-instanced, single global config)
// Profile: storage_key = 2, instances = 64 (instanced, keys 2-65 for 64 profiles)
//
// Access via: supren_protocol::storage::entity_key::<T>(instance_opt)

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_settings_validation() {
        let mut settings = GlobalSettings::default();
        settings.active_profile = 200; // Invalid - over max
        settings.target_fps = 250; // Too high
        settings.volume = 150; // Too high

        let validated = settings.validate();
        // Auto-generated validate() clamps to constraint bounds
        assert_eq!(validated.active_profile, 63); // Clamped to max
        assert_eq!(validated.target_fps, 240); // Clamped to max
        assert_eq!(validated.volume, 100); // Clamped to max
    }

    #[test]
    fn test_settings_validated_setters() {
        let mut settings = GlobalSettings::default();

        // Auto-generated setters clamp to valid ranges automatically
        settings.set_volume(200); // Over max
        assert_eq!(settings.volume, 100); // Clamped to max

        settings.set_volume(50); // Valid
        assert_eq!(settings.volume, 50);

        settings.set_target_fps(500); // Way over max
        assert_eq!(settings.target_fps, 240); // Clamped to max

        settings.set_target_fps(5); // Under min
        assert_eq!(settings.target_fps, 10); // Clamped to min

        settings.set_active_profile(100); // Over max
        assert_eq!(settings.active_profile, 63); // Clamped to max
    }

    #[test]
    fn test_profile_name() {
        let mut profile = Profile::default();
        profile.set_name("Test Profile");
        assert_eq!(profile.name_str(), "Test Profile");

        // Test truncation
        profile.set_name("This is a very long profile name");
        assert_eq!(profile.name_str().len(), 16);
    }

    #[test]
    fn test_storage_key_profile() {
        use supren_protocol::storage::entity_key;
        // Test protocol-based automatic storage keys
        assert_eq!(entity_key::<GlobalSettings>(None), 1);
        assert_eq!(entity_key::<Profile>(Some(0)), 2);
        assert_eq!(entity_key::<Profile>(Some(5)), 7);
        assert_eq!(entity_key::<Profile>(Some(63)), 65);
    }
}
