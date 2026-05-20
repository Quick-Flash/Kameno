/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use supren_protocol::Protocol;
use supren_protocol::ProtocolSettings;
use supren_protocol::protocol_type::ProtocolType;

// Example: Profile replication with nested groups
// Note: Nested struct traversal is not yet implemented in the proc macro
// But the group system is designed to support it

#[derive(Protocol)]
#[protocol(kind = "setting", replicate = 4)]
struct Profile {
    pub brightness: u8,
    pub contrast: u8,
    // Future: If this had a nested struct field, it would create groups like:
    // "io" with instance 0, 1, 2, 3
}

static mut PROFILE_MOCK: Profile = Profile {
    brightness: 128,
    contrast: 128,
};

impl ProtocolType for Profile {
    fn protocol_ref() -> &'static Self {
        unsafe { &*core::ptr::addr_of!(PROFILE_MOCK) }
    }
    
    fn protocol_update<F>(f: F) -> Result<(), ()>
    where
        F: FnOnce(&mut Self),
    {
        unsafe {
            f(&mut *core::ptr::addr_of_mut!(PROFILE_MOCK));
            Ok(())
        }
    }
}

#[derive(Protocol)]
#[protocol(kind = "setting")]
struct GlobalSettings {
    pub version: u16,
    pub volume: u8,
    // If this had a nested IOConfig field, it would create:
    // group "io" with fields "mode" and "rate"
}

static mut GLOBAL_SETTINGS_MOCK: GlobalSettings = GlobalSettings {
    version: 1,
    volume: 50,
};

impl ProtocolType for GlobalSettings {
    fn protocol_ref() -> &'static Self {
        unsafe { &*core::ptr::addr_of!(GLOBAL_SETTINGS_MOCK) }
    }
    
    fn protocol_update<F>(f: F) -> Result<(), ()>
    where
        F: FnOnce(&mut Self),
    {
        unsafe {
            f(&mut *core::ptr::addr_of_mut!(GLOBAL_SETTINGS_MOCK));
            Ok(())
        }
    }
}

#[test]
fn test_group_queries() {
    let settings = GlobalSettings::settings();

    // Get all settings (no group filter)
    assert_eq!(settings.len(), 2);

    // Get only root-level settings (empty group)
    let root_settings: Vec<_> = GlobalSettings::settings_in_group("").collect();
    assert_eq!(root_settings.len(), 2);

    // If we had nested structs, we could do:
    // let io_settings: Vec<_> = GlobalSettings::settings_in_group("io").collect();
    // This would return only settings where group == "io"
}

#[test]
fn test_profile_instances() {
    let settings = Profile::settings();

    // 2 fields × 4 instances = 8 settings
    assert_eq!(settings.len(), 8);

    // Each instance should have the same field names
    let names: Vec<_> = settings.iter().map(|s| s.info().name).collect();

    // Should be: brightness, contrast, brightness, contrast, ...
    assert_eq!(names[0], "brightness");
    assert_eq!(names[1], "contrast");
    assert_eq!(names[2], "brightness");
    assert_eq!(names[3], "contrast");
}

#[test]
fn test_get_by_id() {
    // Test finding settings by ID
    let setting = GlobalSettings::setting_by_id(1);
    assert!(setting.is_some());
    assert_eq!(setting.unwrap().info().name, "version");

    let not_found = GlobalSettings::setting_by_id(999);
    assert!(not_found.is_none());
}

#[test]
fn test_group_prefix() {
    // This demonstrates how you'd query nested groups
    // If GlobalSettings had a field:
    //   pub io: IOConfig
    // Then its fields would be in group "io"

    // Get all settings (including nested)
    let all: Vec<_> = GlobalSettings::settings_with_prefix("").collect();
    assert_eq!(all.len(), 2);

    // In a nested scenario:
    // let io_and_nested: Vec<_> = SomeStruct::settings_with_prefix("io").collect();
    // Would return settings in "io", "io.uart", "io.spi", etc.
}
