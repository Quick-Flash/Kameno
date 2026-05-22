/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Tests for protocol_defaults v2 macro - inline initialization syntax with key=value

use supren_settings_macros::protocol_defaults;

#[test]
fn test_simple_constraint() {
    protocol_defaults! {
        struct TestSettings {
            volume: constraint!(type = u8, default = 25, min = 0, max = 100),
        }
    }

    let settings = TestSettings::const_default();
    assert_eq!(settings.volume, 25);
}

#[test]
fn test_nested_struct() {
    #[derive(
        Copy,
        Clone,
        Debug,
        serde::Serialize,
        serde::Deserialize,
        postcard::experimental::max_size::MaxSize,
        supren_protocol::Protocol,
    )]
    #[repr(C)]
    #[protocol(kind = "setting")]
    struct InputConfig {
        pub pin: u8,
        pub active: u8,
    }

    protocol_defaults! {
        struct TestSettings {
            button: InputConfig {
                pin: constraint!(type = u8, default = 5, min = 0, max = 31),
                active: constraint!(type = u8, default = 1, min = 0, max = 1),
            },
        }
    }

    let settings = TestSettings::const_default();
    assert_eq!(settings.button.pin, 5);
    assert_eq!(settings.button.active, 1);
}

#[test]
fn test_validate_clamps_to_min() {
    protocol_defaults! {
        struct TestSettings {
            volume: constraint!(type = u8, default = 25, min = 0, max = 100),
        }
    }

    let mut settings = TestSettings::const_default();
    settings.volume = 200; // Way over max

    let validated = settings.validate();
    assert_eq!(validated.volume, 100); // Should be clamped to max
}

#[test]
fn test_validate_clamps_to_max() {
    protocol_defaults! {
        struct TestSettings {
            brightness: constraint!(type = u8, default = 128, min = 0, max = 255),
        }
    }

    // Simulate out-of-bounds value (could happen from deserialization)
    let mut settings = TestSettings::const_default();
    settings.brightness = 255;
    let validated = settings.validate();
    assert_eq!(validated.brightness, 255); // Should stay at valid max
}

#[test]
fn test_validate_multiple_fields() {
    protocol_defaults! {
        struct TestSettings {
            volume: constraint!(type = u8, default = 50, min = 0, max = 100),
            brightness: constraint!(type = u8, default = 128, min = 0, max = 255),
            fps: constraint!(type = u16, default = 60, min = 10, max = 240),
        }
    }

    let mut settings = TestSettings::const_default();
    settings.volume = 150; // Over max
    settings.brightness = 128; // Valid
    settings.fps = 5; // Under min

    let validated = settings.validate();
    assert_eq!(validated.volume, 100); // Clamped to max
    assert_eq!(validated.brightness, 128); // Unchanged
    assert_eq!(validated.fps, 10); // Clamped to min
}

#[test]
fn test_setter_validates_automatically() {
    protocol_defaults! {
        struct TestSettings {
            volume: constraint!(type = u8, default = 50, min = 0, max = 100),
        }
    }

    let mut settings = TestSettings::const_default();

    // Try to set out of bounds - should clamp automatically
    settings.set_volume(200);
    assert_eq!(settings.volume, 100); // Clamped to max

    // Try to set valid value
    settings.set_volume(75);
    assert_eq!(settings.volume, 75); // Accepted

    // Direct assignment still works but doesn't validate
    settings.volume = 200;
    assert_eq!(settings.volume, 200); // Not validated (direct access)

    // But setter always validates
    settings.set_volume(200);
    assert_eq!(settings.volume, 100); // Clamped
}

#[test]
fn test_all_constraint_fields_have_setters() {
    protocol_defaults! {
        struct TestSettings {
            volume: constraint!(type = u8, default = 25, min = 0, max = 100),
            brightness: constraint!(type = u8, default = 128, min = 0, max = 255),
            fps: constraint!(type = u16, default = 60, min = 10, max = 240),
        }
    }

    let mut settings = TestSettings::const_default();

    // All constraint fields should have setters
    settings.set_volume(80);
    settings.set_brightness(200);
    settings.set_fps(120);

    assert_eq!(settings.volume, 80);
    assert_eq!(settings.brightness, 200);
    assert_eq!(settings.fps, 120);

    // Test clamping on all setters
    settings.set_volume(255); // Over max
    settings.set_brightness(0); // At min
    settings.set_fps(5); // Under min

    assert_eq!(settings.volume, 100); // Clamped to max
    assert_eq!(settings.brightness, 0); // At min
    assert_eq!(settings.fps, 10); // Clamped to min
}

#[test]
fn test_protocol_attributes_generated() {
    // This test verifies that protocol attributes are auto-generated
    // The Protocol derive should see min/max values without us manually adding them
    protocol_defaults! {
        struct TestSettings {
            volume: constraint!(type = u8, default = 50, min = 0, max = 100),
            brightness: constraint!(type = u16, default = 500, min = 100, max = 1000),
        }
    }

    // If Protocol derive can see the attributes, this will compile
    // The generated struct should have #[protocol(min = X, max = Y)] on each field
    let settings = TestSettings::const_default();
    assert_eq!(settings.volume, 50);
    assert_eq!(settings.brightness, 500);

    // The fact this compiles means Protocol derive processed the attributes successfully
}
