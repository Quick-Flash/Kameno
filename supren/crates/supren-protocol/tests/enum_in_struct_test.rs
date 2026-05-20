/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use supren_protocol::{Protocol, ProtocolEnum, ProtocolSettings, SettingDescriptor};
use supren_protocol::protocol_type::ProtocolType;

// Define an enum with Protocol
#[derive(Protocol)]
#[repr(u8)]
enum OutputMode {
    Off = 0,
    Dim = 1,
    Bright = 2,
    Pulse = 3,
}

#[derive(Protocol)]
#[repr(u8)]
enum RadioMode {
    Disabled = 0,
    Receive = 1,
    Transmit = 2,
}

// Use enum in a struct
#[derive(Protocol)]
#[protocol(kind = "setting")]
struct DeviceSettings {
    pub enabled: bool,

    #[protocol(enum_type = "OutputMode")]
    pub mode: u8,

    pub brightness: u8,

    #[protocol(enum_type = "RadioMode")]
    pub radio: u8,
}

static mut DEVICE_SETTINGS_MOCK: DeviceSettings = DeviceSettings {
    enabled: true,
    mode: 0,
    brightness: 128,
    radio: 1,
};

impl ProtocolType for DeviceSettings {
    fn protocol_ref() -> &'static Self {
        unsafe { &*core::ptr::addr_of!(DEVICE_SETTINGS_MOCK) }
    }
    
    fn protocol_update<F>(f: F) -> Result<(), ()>
    where
        F: FnOnce(&mut Self),
    {
        unsafe {
            f(&mut *core::ptr::addr_of_mut!(DEVICE_SETTINGS_MOCK));
            Ok(())
        }
    }
}

#[test]
fn test_enum_in_struct() {
    let settings = DeviceSettings::settings();

    // Should have 4 settings
    assert_eq!(settings.len(), 4);

    // First is bool
    if let SettingDescriptor::Bool { info, .. } = &settings[0] {
        assert_eq!(info.name, "enabled");
    } else {
        panic!("Expected Bool");
    }

    // Second is enum (OutputMode)
    if let SettingDescriptor::Enum { info, variants, .. } = &settings[1] {
        assert_eq!(info.name, "mode");
        assert_eq!(variants.len(), 4);
        assert_eq!(variants[0].name, "Off");
        assert_eq!(variants[1].name, "Dim");
        assert_eq!(variants[2].name, "Bright");
        assert_eq!(variants[3].name, "Pulse");
    } else {
        panic!("Expected Enum descriptor for mode");
    }

    // Third is regular u8
    if let SettingDescriptor::U8 { info, .. } = &settings[2] {
        assert_eq!(info.name, "brightness");
    } else {
        panic!("Expected U8");
    }

    // Fourth is enum (RadioMode)
    if let SettingDescriptor::Enum { info, variants, .. } = &settings[3] {
        assert_eq!(info.name, "radio");
        assert_eq!(variants.len(), 3);
        assert_eq!(variants[0].name, "Disabled");
        assert_eq!(variants[1].name, "Receive");
        assert_eq!(variants[2].name, "Transmit");
    } else {
        panic!("Expected Enum descriptor for radio");
    }
}

#[test]
fn test_enum_variants_are_accessible() {
    // Verify we can access enum variants directly
    let output_variants = OutputMode::variants();
    assert_eq!(output_variants.len(), 4);

    let radio_variants = RadioMode::variants();
    assert_eq!(radio_variants.len(), 3);

    // Both via trait and via const
    assert_eq!(OutputMode::variants(), &OutputMode::PROTOCOL_VARIANTS);
}
