/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use postcard::experimental::max_size::MaxSize;
use serde::{Deserialize, Serialize};
use supren_protocol::storage::StorageEntity;

use crate::io::{
    Active, EncoderConfig, InputConfig, RadioIOConfig, SwitchesConfig, ThreePosSwitchConfig,
    TrimButtonsConfig, TwoPosSwitchConfig, UIButtonsConfig,
};

pub const VERSION: u16 = 0;
pub const NUM_PROFILES: usize = 64;

#[derive(Serialize, Deserialize, Debug, Clone, MaxSize, supren_protocol::Protocol)]
#[repr(C)]
#[protocol(kind = "setting")]
pub struct GlobalSettings {
    pub version: u16,
    pub active_profile: u8,
    pub auto_save_interval: u8,
    pub target_fps: u16,
    pub volume: u8,
    pub startup_time_ms: u16,
    pub animation_time_ms: u16,
    pub io_config: RadioIOConfig,
}

impl GlobalSettings {
    pub const fn const_default() -> Self {
        Self {
            version: VERSION,
            active_profile: 0,
            auto_save_interval: 10,
            target_fps: 30,
            volume: 25,
            startup_time_ms: 3000,
            animation_time_ms: 2000,
            io_config: RadioIOConfig::new(
                UIButtonsConfig {
                    left: InputConfig {
                        pin: 0,
                        active: Active::Low,
                    },
                    up: InputConfig {
                        pin: 1,
                        active: Active::Low,
                    },
                    right: InputConfig {
                        pin: 2,
                        active: Active::Low,
                    },
                    down: InputConfig {
                        pin: 3,
                        active: Active::Low,
                    },
                    center: InputConfig {
                        pin: 4,
                        active: Active::Low,
                    },
                },
                EncoderConfig {
                    a: InputConfig {
                        pin: 5,
                        active: Active::Low,
                    },
                    b: InputConfig {
                        pin: 6,
                        active: Active::Low,
                    },
                },
                TrimButtonsConfig {
                    roll_up: InputConfig {
                        pin: 7,
                        active: Active::Low,
                    },
                    roll_down: InputConfig {
                        pin: 8,
                        active: Active::Low,
                    },
                    pitch_up: InputConfig {
                        pin: 9,
                        active: Active::Low,
                    },
                    pitch_down: InputConfig {
                        pin: 10,
                        active: Active::Low,
                    },
                    yaw_up: InputConfig {
                        pin: 11,
                        active: Active::Low,
                    },
                    yaw_down: InputConfig {
                        pin: 12,
                        active: Active::Low,
                    },
                    throttle_up: InputConfig {
                        pin: 13,
                        active: Active::Low,
                    },
                    throttle_down: InputConfig {
                        pin: 14,
                        active: Active::Low,
                    },
                },
                SwitchesConfig {
                    two_pos: [
                        TwoPosSwitchConfig {
                            pin: InputConfig {
                                pin: 15,
                                active: Active::Low,
                            },
                        },
                        TwoPosSwitchConfig {
                            pin: InputConfig {
                                pin: 16,
                                active: Active::Low,
                            },
                        },
                        TwoPosSwitchConfig {
                            pin: InputConfig {
                                pin: 17,
                                active: Active::Low,
                            },
                        },
                        TwoPosSwitchConfig {
                            pin: InputConfig {
                                pin: 18,
                                active: Active::Low,
                            },
                        },
                    ],
                    three_pos: [
                        ThreePosSwitchConfig {
                            high: InputConfig {
                                pin: 19,
                                active: Active::Low,
                            },
                            low: InputConfig {
                                pin: 20,
                                active: Active::Low,
                            },
                        },
                        ThreePosSwitchConfig {
                            high: InputConfig {
                                pin: 21,
                                active: Active::Low,
                            },
                            low: InputConfig {
                                pin: 22,
                                active: Active::Low,
                            },
                        },
                        ThreePosSwitchConfig {
                            high: InputConfig {
                                pin: 23,
                                active: Active::Low,
                            },
                            low: InputConfig {
                                pin: 24,
                                active: Active::Low,
                            },
                        },
                        ThreePosSwitchConfig {
                            high: InputConfig {
                                pin: 25,
                                active: Active::Low,
                            },
                            low: InputConfig {
                                pin: 26,
                                active: Active::Low,
                            },
                        },
                    ],
                },
            ),
        }
    }

    /// Validate settings and return a corrected version if needed
    pub fn validate(&self) -> Self {
        let mut validated = self.clone();

        // Clamp active profile to valid range
        if validated.active_profile as usize >= NUM_PROFILES {
            validated.active_profile = 0;
        }

        // Ensure reasonable FPS range
        if validated.target_fps < 10 || validated.target_fps > 240 {
            validated.target_fps = 60;
        }

        // Clamp volume
        if validated.volume > 100 {
            validated.volume = 100;
        }

        validated
    }
}

impl Default for GlobalSettings {
    fn default() -> Self {
        Self::const_default()
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, MaxSize, PartialEq, supren_protocol::Protocol)]
#[repr(C)]
#[protocol(kind = "setting")]
pub struct Profile {
    pub name: [u8; 16],
    pub counter: u32,
    pub brightness: u8,
    pub contrast: u8,
    pub gamma: f32,
    pub pixel_clock: u32,
}

impl Profile {
    pub const fn const_default() -> Self {
        Self {
            name: [0; 16],
            counter: 0,
            brightness: 0,
            contrast: 0,
            gamma: 0.0,
            pixel_clock: 0,
        }
    }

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

impl Default for Profile {
    fn default() -> Self {
        Self::const_default()
    }
}

#[derive(Debug, Clone)]
pub struct AppCache {
    pub global_settings: GlobalSettings,
    pub active_profile: Profile,
}

impl AppCache {
    pub const fn const_default() -> Self {
        Self {
            global_settings: GlobalSettings::const_default(),
            active_profile: Profile::const_default(),
        }
    }
}

impl Default for AppCache {
    fn default() -> Self {
        AppCache::const_default()
    }
}

// Storage keys are automatically managed by the protocol system via StorageEntity trait.
// GlobalSettings: key 1 (non-instanced)
// Profile: keys 2-65 (instanced, 64 profiles)
//
// Use supren_protocol::storage::entity_key::<T>(instance) to get the storage key for any entity.

// Implement StorageEntity for GlobalSettings (non-instanced)
impl StorageEntity for GlobalSettings {
    const STORAGE_KEY: u16 = 1; // Storage key 1 for global settings
}

// Implement StorageEntity for Profile (instanced with 64 profiles)
impl StorageEntity for Profile {
    const STORAGE_KEY: u16 = 2; // Storage keys 2-65 for 64 profile instances
    const IS_INSTANCED: bool = true;
    const INSTANCE_COUNT: usize = NUM_PROFILES;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_settings_validation() {
        let mut settings = GlobalSettings::default();
        settings.active_profile = 200; // Invalid
        settings.target_fps = 500; // Too high
        settings.volume = 150; // Too high

        let validated = settings.validate();
        assert_eq!(validated.active_profile, 0);
        assert_eq!(validated.target_fps, 60);
        assert_eq!(validated.volume, 100);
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
