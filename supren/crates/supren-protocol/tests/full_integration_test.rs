/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use supren_protocol::Protocol;
use supren_protocol::{ProtocolSettings, ProtocolTelemetry};
use supren_protocol::protocol_type::ProtocolType;

// TODO: Nested struct tests - will be enabled after nested traversal is implemented
// // Realistic embedded config structure matching Supren's needs
// #[derive(Protocol)]
// #[protocol(kind = "setting")]
// struct DisplayConfig {
//     #[protocol(min = 0, max = 255)]
//     pub brightness: u8,
//     #[protocol(min = 0, max = 255)]
//     pub contrast: u8,
//     pub enabled: bool,
// }
//
// #[derive(Protocol)]
// #[protocol(kind = "setting")]
// struct AudioConfig {
//     #[protocol(min = 0, max = 100)]
//     pub volume: u8,
//     pub muted: bool,
// }
//
// #[derive(Protocol)]
// #[protocol(kind = "setting")]
// struct GlobalSettings {
//     pub version: u16,
//     #[protocol(min = 10, max = 240)]
//     pub target_fps: u16,
//     pub display: DisplayConfig,
//     pub audio: AudioConfig,
// }

#[derive(Protocol)]
#[protocol(kind = "telemetry")]
struct SystemTelemetry {
    pub uptime_ms: u64,
    pub heap_free: u32,
    pub cpu_usage: u16,
}
static mut SYSTEM_TELEMETRY_MOCK: SystemTelemetry = SystemTelemetry { uptime_ms: 0, heap_free: 0, cpu_usage: 0 };
impl ProtocolType for SystemTelemetry {
    fn protocol_ref() -> &'static Self {
        unsafe { &*core::ptr::addr_of!(SYSTEM_TELEMETRY_MOCK) }
    }
    fn protocol_update<F>(_f: F) -> Result<(), ()> where F: FnOnce(&mut Self) {
        Err(()) // Telemetry is read-only
    }
}

// TODO: Re-enable nested struct tests after implementation
// Tests for GlobalSettings, DisplayConfig, AudioConfig etc. will be added
// when nested struct traversal is implemented

#[test]
fn test_telemetry_descriptor_count() {
    let telemetry = SystemTelemetry::telemetry();
    
    // Should have 3 telemetry items
    assert_eq!(telemetry.len(), 3);
    
    // Verify types are correct
    assert!(matches!(&telemetry[0], supren_protocol::TelemetryDescriptor::U64 { .. }));
    assert!(matches!(&telemetry[1], supren_protocol::TelemetryDescriptor::U32 { .. }));
    assert!(matches!(&telemetry[2], supren_protocol::TelemetryDescriptor::U16 { .. }));
}

#[test]
fn test_schema_hash_is_generated() {
    // Each Protocol type should have a SCHEMA_HASH_CONTRIBUTION constant
    // let _ = GlobalSettings::SCHEMA_HASH_CONTRIBUTION;
    let _ = SystemTelemetry::SCHEMA_HASH_CONTRIBUTION;
    
    // Hashes should be non-zero and different
    // assert_ne!(GlobalSettings::SCHEMA_HASH_CONTRIBUTION, 0);
    assert_ne!(SystemTelemetry::SCHEMA_HASH_CONTRIBUTION, 0);
    // assert_ne!(
    //     GlobalSettings::SCHEMA_HASH_CONTRIBUTION,
    //     SystemTelemetry::SCHEMA_HASH_CONTRIBUTION,
    //     "Different types should have different hashes"
    // );
}

// TODO: Re-enable after nested traversal is implemented
// #[test]
// fn test_find_setting_by_id() {
//     let settings = GlobalSettings::settings();
//     
//     // Should be able to find any setting by ID
//     for expected_setting in settings {
//         let found = settings.iter()
//             .find(|s| s.info().id == expected_setting.info().id);
//         
//         assert!(found.is_some(), "Should find setting with ID {}", expected_setting.info().id);
//     }
// }
//
// #[test]
// fn test_find_setting_by_name_and_group() {
//     let settings = GlobalSettings::settings();
//     
//     // Find brightness in display group
//     let brightness = settings.iter()
//         .find(|s| s.info().name == "brightness" && s.info().group == "display");
//     
//     assert!(brightness.is_some(), "Should find display.brightness");
//     
//     // Find volume in audio group
//     let volume = settings.iter()
//         .find(|s| s.info().name == "volume" && s.info().group == "audio");
//     
//     assert!(volume.is_some(), "Should find audio.volume");
// }

#[derive(Protocol)]
#[protocol(kind = "setting")]
struct ProfileName {
    pub name: [u8; 16],
}

static mut PROFILE_NAME_MOCK: ProfileName = ProfileName { name: [0; 16] };

impl ProtocolType for ProfileName {
    fn protocol_ref() -> &'static Self {
        unsafe { &*core::ptr::addr_of!(PROFILE_NAME_MOCK) }
    }
    
    fn protocol_update<F>(f: F) -> Result<(), ()>
    where
        F: FnOnce(&mut Self),
    {
        unsafe {
            f(&mut *core::ptr::addr_of_mut!(PROFILE_NAME_MOCK));
            Ok(())
        }
    }
}

#[test]
fn test_byte_array_field() {
    let settings = ProfileName::settings();
    
    assert_eq!(settings.len(), 1);
    
    // Should be Bytes type with max_len 16
    if let supren_protocol::SettingDescriptor::Bytes { info, max_len, .. } = &settings[0] {
        assert_eq!(info.name, "name");
        assert_eq!(*max_len, 16);
    } else {
        panic!("Expected Bytes descriptor");
    }
}

// TODO: Re-enable once ProtocolType trait implementation is added for test types
// For now, these tests are commented out because they require ProtocolType implementation
// which provides protocol_ref() and protocol_update() methods used in getter/setter closures
//
// Test all numeric types
// #[derive(Protocol)]
// #[protocol(kind = "setting")]
// struct AllNumericTypes {
//     pub u8_val: u8,
//     pub u16_val: u16,
//     pub u32_val: u32,
//     pub u64_val: u64,
//     pub i8_val: i8,
//     pub i16_val: i16,
//     pub i32_val: i32,
//     pub i64_val: i64,
//     pub f32_val: f32,
//     pub f64_val: f64,
// }
//
// #[test]
// fn test_schema_hash_changes_with_structure() {
//     // Different structures should have different hashes
//     #[derive(Protocol)]
//     #[protocol(kind = "setting")]
//     struct ConfigV1 {
//         pub field1: u8,
//     }
//     
//     #[derive(Protocol)]
//     #[protocol(kind = "setting")]
//     struct ConfigV2 {
//         pub field1: u8,
//         pub field2: u16,
//     }
//     
//     assert_ne!(
//         ConfigV1::SCHEMA_HASH_CONTRIBUTION,
//         ConfigV2::SCHEMA_HASH_CONTRIBUTION,
//         "Adding fields should change hash"
//     );
// }
