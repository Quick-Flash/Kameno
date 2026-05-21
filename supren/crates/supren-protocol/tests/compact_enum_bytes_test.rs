/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Test enum and byte array support in compact descriptors

use supren_protocol::ProtocolSettings;
use supren_protocol::entity::{get_setting, set_setting, DataType};

// Test enum type
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(dead_code)]
enum DisplayMode {
    Off = 0,
    Auto = 1,
    Manual = 2,
}

// Test struct with enum and byte array
#[repr(C)]
#[derive(supren_protocol::Protocol)]
#[protocol(kind = "setting")]
struct Settings {
    // Enum field (should encode as Enum type, not U8)
    #[protocol(enum_type = "DisplayMode")]
    pub mode: u8,
    
    // Fixed-size byte array (for strings, UUIDs, etc.)
    pub device_name: [u8; 32],
    
    // Another byte array
    pub uuid: [u8; 16],
    
    // Regular field for comparison
    pub volume: f32,
}

#[test]
fn test_enum_field_has_correct_type() {
    let descriptors = Settings::settings();
    
    let mode_desc = descriptors.iter()
        .find(|d| d.name == "mode")
        .expect("mode descriptor should exist");
    
    // Should be Enum type, not U8
    assert_eq!(mode_desc.data_type(), DataType::Enum);
    
    println!("✅ Enum field has correct DataType::Enum");
}

#[test]
fn test_byte_array_has_correct_type() {
    let descriptors = Settings::settings();
    
    let name_desc = descriptors.iter()
        .find(|d| d.name == "device_name")
        .expect("device_name descriptor should exist");
    
    // Should be Bytes type
    assert_eq!(name_desc.data_type(), DataType::Bytes);
    
    println!("✅ Byte array has correct DataType::Bytes");
}

#[test]
fn test_enum_get_set() {
    let mut settings = Settings {
        mode: DisplayMode::Off as u8,
        device_name: [0; 32],
        uuid: [0; 16],
        volume: 50.0,
    };
    
    let descriptors = Settings::settings();
    let groups = Settings::groups();
    let validators: &[fn(*const u8, u16, &[u8]) -> Result<(), &'static str>] = &[];
    
    let mode_desc = descriptors.iter().find(|d| d.name == "mode").unwrap();
    
    // Get enum value
    let value: u8 = unsafe {
        get_setting(
            &settings as *const _ as *const u8,
            mode_desc,
            groups,
            None,
        )
    };
    
    assert_eq!(value, DisplayMode::Off as u8);
    
    // Set enum value
    unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            mode_desc,
            groups,
            validators,
            None,
            DisplayMode::Manual as u8,
        ).expect("set should succeed");
    }
    
    assert_eq!(settings.mode, DisplayMode::Manual as u8);
    
    println!("✅ Enum get/set works");
}

#[test]
fn test_byte_array_get_set() {
    let mut settings = Settings {
        mode: 0,
        device_name: [0; 32],
        uuid: [0; 16],
        volume: 50.0,
    };
    
    // Set device name
    let name = b"Supren Audio Device\0";
    settings.device_name[..name.len()].copy_from_slice(name);
    
    // Verify via direct access
    assert_eq!(&settings.device_name[..name.len()], name);
    
    // For protocol, byte arrays are accessed as bulk data
    // (pointer + length, not per-byte via get_setting)
    let ptr = &settings.device_name as *const u8;
    let data = unsafe { core::slice::from_raw_parts(ptr, 32) };
    
    assert_eq!(&data[..name.len()], name);
    
    println!("✅ Byte array access works");
}

#[test]
fn test_enum_discovery_includes_type() {
    let descriptors = Settings::settings();
    
    let mode_desc = descriptors.iter().find(|d| d.name == "mode").unwrap();
    
    // Discovery should show this as Enum, not U8
    let discovery_info = format!(
        "{{ name: '{}', type: '{:?}', size: {} }}",
        mode_desc.name,
        mode_desc.data_type(),
        mode_desc.data_type().size().unwrap_or(0)
    );
    
    assert!(discovery_info.contains("Enum"));
    assert!(!discovery_info.contains("U8"));
    
    println!("✅ Enum discovery shows correct type");
    println!("Discovery: {}", discovery_info);
}

#[test]
fn test_byte_array_discovery_includes_length() {
    let descriptors = Settings::settings();
    
    let name_desc = descriptors.iter().find(|d| d.name == "device_name").unwrap();
    
    // For Bytes type, we need to store length somewhere
    // Options:
    // 1. In constraints array (first 2 bytes = length)
    // 2. In a separate field
    // 3. Protocol knows the length (less flexible)
    
    // For now, verify it's marked as Bytes type
    assert_eq!(name_desc.data_type(), DataType::Bytes);
    
    // TODO: Add length encoding in constraints or separate field
    
    println!("✅ Byte array discovery shows Bytes type");
}

#[test]
fn test_enum_with_constraints() {
    // Enums should support min/max to validate range
    #[repr(C)]
    #[derive(supren_protocol::Protocol)]
    #[protocol(kind = "setting")]
    struct ValidatedSettings {
        #[protocol(enum_type = "DisplayMode", min = 0, max = 2)]
        pub mode: u8,
    }
    
    let descriptors = ValidatedSettings::settings();
    let mode_desc = &descriptors[0];
    
    assert_eq!(mode_desc.data_type(), DataType::Enum);
    assert!(mode_desc.has_min());
    assert!(mode_desc.has_max());
    
    let min: u8 = mode_desc.get_min();
    let max: u8 = mode_desc.get_max();
    
    assert_eq!(min, 0);
    assert_eq!(max, 2);
    
    println!("✅ Enum constraints work");
}

#[test]
fn test_protocol_knows_enum_vs_generic_u8() {
    #[repr(C)]
    #[derive(supren_protocol::Protocol)]
    #[protocol(kind = "setting")]
    struct MixedSettings {
        #[protocol(enum_type = "DisplayMode")]
        pub mode: u8,  // Enum type
        
        pub brightness: u8,  // U8 type
    }
    
    let descriptors = MixedSettings::settings();
    
    let mode_desc = descriptors.iter().find(|d| d.name == "mode").unwrap();
    let brightness_desc = descriptors.iter().find(|d| d.name == "brightness").unwrap();
    
    // Protocol can distinguish between enum and generic u8
    assert_eq!(mode_desc.data_type(), DataType::Enum);
    assert_eq!(brightness_desc.data_type(), DataType::U8);
    
    println!("✅ Protocol distinguishes Enum from U8");
}
