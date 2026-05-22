/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Tests for protocol_settings macro.

use supren_settings_macros::{protocol_defaults, protocol_settings};

const VERSION: u16 = 1;

// Define some settings types
protocol_defaults! {
    struct GlobalSettings {
        version: readOnly!(type = u16, value = VERSION),
        volume: constraint!(type = u8, default = 50, min = 0, max = 100),
    }
}

protocol_defaults! {
    struct Profile {
        name: textDefault!(type = [u8; 16], text = "Profile"),
        brightness: constraint!(type = u8, default = 128, min = 0, max = 255),
    }
}

// Apply protocol_settings to generate storage code
#[protocol_settings]
struct Settings {
    #[protocol(instances = 1)]
    global: GlobalSettings,

    #[protocol(instances = 64)]
    profiles: Profile,
}

#[test]
fn test_settings_struct_exists() {
    // Should compile if Settings struct was generated
    let _ = Settings;
}

#[test]
fn test_app_cache_struct_exists() {
    // Should have generated AppCache with correct fields
    let cache = AppCache {
        global: GlobalSettings::const_default(),
        active_profiles: Profile::const_default(),
    };

    assert_eq!(cache.global.version, 1);
    assert_eq!(cache.global.volume, 50);
    assert_eq!(cache.active_profiles.brightness, 128);
}

// Note: We can't easily test the StorageEntity impls in this test since we don't
// have supren-protocol available. That will be tested in integration tests.
