/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Comprehensive test demonstrating all constraint macro types.

#[allow(unused_imports)]
use supren_settings::*;
use supren_settings_macros::protocol_defaults;

const VERSION: u16 = 1;
const NUM_CHANNELS: u8 = 8;

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
)]
#[repr(u8)]
enum Active {
    High = 0,
    Low = 1,
}

// Nested struct for testing nested!()
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
)]
#[repr(C)]
struct NestedConfig {
    enabled: bool,
    value: u8,
}

impl NestedConfig {
    fn const_default() -> Self {
        Self {
            enabled: true,
            value: 42,
        }
    }
}

// Test struct with all constraint types
protocol_defaults! {
    struct ComprehensiveSettings {
        // Read-only field
        version: readOnly!(type = u16, value = VERSION),

        // Numeric constraints
        volume: constraint!(type = u8, default = 50, min = 0, max = 100),
        brightness: constraint!(type = u16, default = 1000, min = 0, max = 4095),
        temperature: constraint!(type = i16, default = 25, min = -40, max = 85),
        gamma: constraint!(type = f32, default = 2.2, min = 0.5, max = 5.0),

        // Enum field
        active_mode: enumDefault!(type = Active, default = Active::Low),

        // Text field
        device_name: textDefault!(type = [u8; 16], text = "Supren"),

        // Array of primitives
        channel_gains: arrayConstraint!(type = f32, count = 8, default = 1.0, min = 0.0, max = 10.0),
    }
}

#[test]
fn test_all_fields_have_correct_defaults() {
    let settings = ComprehensiveSettings::const_default();

    // Read-only
    assert_eq!(settings.version, 1);

    // Numeric
    assert_eq!(settings.volume, 50);
    assert_eq!(settings.brightness, 1000);
    assert_eq!(settings.temperature, 25);
    assert_eq!(settings.gamma, 2.2);

    // Enum
    assert_eq!(settings.active_mode, Active::Low);

    // Text
    assert_eq!(&settings.device_name[..6], b"Supren");
    assert_eq!(&settings.device_name[6..], &[0u8; 10]);

    // Array
    assert_eq!(settings.channel_gains.len(), 8);
    assert!(settings.channel_gains.iter().all(|&x| x == 1.0));
}

#[test]
fn test_all_types_are_correct() {
    let settings = ComprehensiveSettings::const_default();

    // Type checking - these would fail to compile if wrong
    let _: u16 = settings.version;
    let _: u8 = settings.volume;
    let _: u16 = settings.brightness;
    let _: i16 = settings.temperature;
    let _: f32 = settings.gamma;
    let _: Active = settings.active_mode;
    let _: [u8; 16] = settings.device_name;
    let _: [f32; 8] = settings.channel_gains;
}

#[test]
fn test_struct_derives() {
    let settings = ComprehensiveSettings::const_default();

    // Should have Debug
    let _ = format!("{:?}", settings);

    // Should have Clone
    let _cloned = settings.clone();
}

#[test]
fn test_const_expr_in_constraints() {
    const MAX_VOLUME: u8 = 100;

    protocol_defaults! {
        struct TestConst {
            volume: constraint!(type = u8, default = 0, min = 0, max = MAX_VOLUME),
            count: readOnly!(type = u8, value = NUM_CHANNELS),
        }
    }

    let settings = TestConst::const_default();
    assert_eq!(settings.volume, 0);
    assert_eq!(settings.count, 8);
}
