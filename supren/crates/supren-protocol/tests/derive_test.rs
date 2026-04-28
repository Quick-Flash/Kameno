/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use supren_protocol::Protocol;
use supren_protocol::{ProtocolSettings, ProtocolTelemetry};

// Note: #[derive(Protocol)] is metadata-only!
// It does NOT change your struct layout or storage format.
// It only generates type-specific descriptor arrays.

#[derive(Protocol)]
#[protocol(kind = "setting")]
struct SimpleSettings {
    pub enabled: bool,
    pub volume: u8,
    pub brightness: u16,
}

#[derive(Protocol)]
#[protocol(kind = "telemetry")]
struct SystemStats {
    pub cpu_usage: u16,
    pub heap_free: u32,
}

#[derive(Protocol)]
#[protocol(kind = "setting", replicate = 4)]
struct Profile {
    pub value: u8,
}

#[test]
fn test_simple_settings() {
    let settings = SimpleSettings::settings();

    assert_eq!(settings.len(), 3);

    // Check first setting (bool)
    if let supren_protocol::SettingDescriptor::Bool { info, .. } = &settings[0] {
        assert_eq!(info.id, 1);
        assert_eq!(info.name, "enabled");
        assert_eq!(info.group, "");
    } else {
        panic!("Expected Bool descriptor");
    }

    // Check second setting (u8 with potential min/max)
    if let supren_protocol::SettingDescriptor::U8 { info, .. } = &settings[1] {
        assert_eq!(info.id, 2);
        assert_eq!(info.name, "volume");
    } else {
        panic!("Expected U8 descriptor");
    }
}

#[test]
fn test_telemetry() {
    let telemetry = SystemStats::telemetry();

    assert_eq!(telemetry.len(), 2);

    // Telemetry is read-only, no setters
    if let supren_protocol::TelemetryDescriptor::U16 { info, .. } = &telemetry[0] {
        assert_eq!(info.id, 1);
        assert_eq!(info.name, "cpu_usage");
    } else {
        panic!("Expected U16 telemetry descriptor");
    }
}

#[test]
fn test_profile_replication() {
    let settings = Profile::settings();

    // 1 field × 4 instances = 4 settings
    assert_eq!(settings.len(), 4);

    // Check first profile (instance 0)
    if let supren_protocol::SettingDescriptor::U8 { info, instance, .. } = &settings[0] {
        assert_eq!(info.id, 1);
        assert_eq!(info.name, "value");
        assert_eq!(*instance, Some(0));
    } else {
        panic!("Expected U8 descriptor");
    }

    // Check second profile (instance 1) - ID jumps by 1000
    if let supren_protocol::SettingDescriptor::U8 { info, instance, .. } = &settings[1] {
        assert_eq!(info.id, 1001);
        assert_eq!(info.name, "value");
        assert_eq!(*instance, Some(1));
    } else {
        panic!("Expected U8 descriptor");
    }
}
