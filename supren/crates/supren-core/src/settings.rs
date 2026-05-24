/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::io::RadioIOConfig;

pub const VERSION: u16 = 0;
pub const NUM_PROFILES: usize = 64;

supren_settings_macros::define_settings! {
    pub struct GlobalSettings {
        #[readonly]
        version: u16 = VERSION,
        active_profile: u8 = 0 in 0..=63,
        auto_save_interval: u8 = 10 in 0..=60,
        target_fps: u16 = 60 in 10..=240,
        volume: u8 = 25 in 0..=100,
        startup_time_ms: u16 = 3000 in 0..=10000,
        animation_time_ms: u16 = 2000 in 0..=5000,
        #[opaque]
        io_config: RadioIOConfig,
    }

    pub struct Profile {
        name: [u8; 16] = "",
        counter: u32 = 0 in 0..=4294967295,
        brightness: u8 = 128 in 0..=255,
        contrast: u8 = 128 in 0..=255,
        gamma: f32 = 2.2 in 0.5..=5.0,
        pixel_clock: u32 = 25000000 in 0..=100000000,
    }

    registry Settings {
        global_settings: GlobalSettings,
        profiles: Profile[64],
    }
}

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

impl Profile {
    pub fn set_name(&mut self, name: &str) {
        let bytes = name.as_bytes();
        let len = bytes.len().min(16);
        self.name[..len].copy_from_slice(&bytes[..len]);
        self.name[len..].fill(0);
    }

    pub fn name_str(&self) -> &str {
        let len = self.name.iter().position(|&c| c == 0).unwrap_or(16);
        core::str::from_utf8(&self.name[..len]).unwrap_or("")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_settings_validation() {
        let mut settings = GlobalSettings::default();
        settings.active_profile = 200;
        settings.target_fps = 250;
        settings.volume = 150;

        let validated = settings.validate();
        assert_eq!(validated.active_profile, 63);
        assert_eq!(validated.target_fps, 240);
        assert_eq!(validated.volume, 100);
    }

    #[test]
    fn test_settings_validated_setters() {
        let mut settings = GlobalSettings::default();

        settings.set_volume(200);
        assert_eq!(settings.volume, 100);

        settings.set_volume(50);
        assert_eq!(settings.volume, 50);

        settings.set_target_fps(500);
        assert_eq!(settings.target_fps, 240);

        settings.set_target_fps(5);
        assert_eq!(settings.target_fps, 10);

        settings.set_active_profile(100);
        assert_eq!(settings.active_profile, 63);
    }

    #[test]
    fn test_profile_name() {
        let mut profile = Profile::default();
        profile.set_name("Test Profile");
        assert_eq!(profile.name_str(), "Test Profile");

        profile.set_name("This is a very long profile name");
        assert_eq!(profile.name_str().len(), 16);
    }

    #[test]
    fn test_storage_key_profile() {
        use supren_protocol::storage::entity_key;
        assert_eq!(entity_key::<GlobalSettings>(None), 1);
        assert_eq!(entity_key::<Profile>(Some(0)), 2);
        assert_eq!(entity_key::<Profile>(Some(5)), 7);
        assert_eq!(entity_key::<Profile>(Some(63)), 65);
    }

    #[test]
    fn test_descriptors() {
        use supren_protocol::ProtocolSettings;
        let gs_descs = GlobalSettings::settings();
        // version, active_profile, auto_save_interval, target_fps, volume,
        // startup_time_ms, animation_time_ms = 7 non-opaque fields
        assert_eq!(gs_descs.len(), 7);
        assert_eq!(gs_descs[0].id, 1);
        assert_eq!(gs_descs[0].name, "version");

        let p_descs = Profile::settings();
        // name, counter, brightness, contrast, gamma, pixel_clock = 6 fields
        assert_eq!(p_descs.len(), 6);
        assert_eq!(p_descs[0].id, 8);
        assert_eq!(p_descs[0].name, "name");
    }

    #[test]
    fn test_dispatch_get() {
        let cache = AppCache::default();
        // ID 1 = version (u16 = VERSION = 1)
        let val = dispatch_get(1, &cache);
        assert!(val.is_some());
        // ID 5 = volume (u8 = 25)
        let val = dispatch_get(5, &cache).unwrap();
        if let supren_protocol::EntityValue::U8(v) = val {
            assert_eq!(v, 25);
        } else {
            panic!("expected U8");
        }
    }

    #[test]
    fn test_validate_setting() {
        // volume (id=5, u8, max=100)
        assert!(validate_setting(5, &[100u8]).is_ok());
        assert!(validate_setting(5, &[101u8]).is_err());
        // version (id=1, readonly)
        assert!(validate_setting(1, &[0u8, 0u8]).is_err());
    }
}
