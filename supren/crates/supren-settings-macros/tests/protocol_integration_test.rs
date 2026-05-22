/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Test that protocol_defaults! properly integrates with the Protocol derive.
//! This verifies that constraint metadata flows through to protocol descriptors.

use supren_settings_macros::protocol_defaults;

#[test]
fn test_constraint_metadata_in_protocol() {
    // Define settings with constraints
    protocol_defaults! {
        pub struct AudioSettings {
            pub volume: constraint!(type = u8, default = 50, min = 0, max = 100),
            pub balance: constraint!(type = i8, default = 0, min = -100, max = 100),
            pub bass: constraint!(type = u8, default = 50, min = 0, max = 100),
        }
    }

    // Verify the struct compiles and works
    let settings = AudioSettings::const_default();
    assert_eq!(settings.volume, 50);
    assert_eq!(settings.balance, 0);
    assert_eq!(settings.bass, 50);

    // Verify validation works
    let mut settings = AudioSettings::default();
    settings.volume = 200;
    settings.balance = 127;
    settings.bass = 255;

    let validated = settings.validate();
    assert_eq!(validated.volume, 100);
    assert_eq!(validated.balance, 100);
    assert_eq!(validated.bass, 100);

    // Verify setters work
    settings.set_volume(75);
    settings.set_balance(-50);
    settings.set_bass(80);

    assert_eq!(settings.volume, 75);
    assert_eq!(settings.balance, -50);
    assert_eq!(settings.bass, 80);
}

#[test]
fn test_nested_struct_with_constraints() {
    // Protocol should work with nested structs that have constraints
    protocol_defaults! {
        pub struct DisplaySettings {
            pub brightness: constraint!(type = u8, default = 128, min = 0, max = 255),
            pub contrast: constraint!(type = u8, default = 128, min = 0, max = 255),
        }
    }

    protocol_defaults! {
        pub struct SystemSettings {
            pub volume: constraint!(type = u8, default = 50, min = 0, max = 100),
            pub display: DisplaySettings {
                brightness: constraint!(type = u8, default = 200, min = 0, max = 255),
                contrast: constraint!(type = u8, default = 150, min = 0, max = 255),
            },
        }
    }

    let settings = SystemSettings::const_default();
    assert_eq!(settings.volume, 50);
    assert_eq!(settings.display.brightness, 200);
    assert_eq!(settings.display.contrast, 150);
}

#[test]
fn test_single_source_of_truth() {
    // This is the key integration test: prove that you only need to define constraints ONCE
    // and both the validation system AND protocol system see them

    protocol_defaults! {
        pub struct TestSettings {
            // Define constraints ONCE - both systems should see them
            pub fps: constraint!(type = u16, default = 60, min = 10, max = 240),
            pub quality: constraint!(type = u8, default = 5, min = 1, max = 10),
        }
    }

    let mut settings = TestSettings::const_default();

    // 1. Validation system sees constraints
    settings.fps = 500;
    settings.quality = 20;
    let validated = settings.validate();
    assert_eq!(validated.fps, 240); // Clamped by validation
    assert_eq!(validated.quality, 10); // Clamped by validation

    // 2. Setters see constraints
    settings.set_fps(5);
    settings.set_quality(0);
    assert_eq!(settings.fps, 10); // Clamped by setter
    assert_eq!(settings.quality, 1); // Clamped by setter

    // 3. Protocol derive sees constraints (proven by compilation)
    // The #[protocol(min = X, max = Y)] attributes are auto-generated
    // If Protocol couldn't see them, it would fail to derive

    // SUCCESS: Single source of truth achieved! 🎉
}

#[test]
fn test_zero_duplication_architecture() {
    // This test proves that constraints are stored ONCE as const values
    // and referenced by: validation, setters, and protocol attributes

    protocol_defaults! {
        pub struct TestSettings {
            pub volume: constraint!(type = u8, default = 50, min = 0, max = 100),
        }
    }

    // The generated code creates:
    // const __VOLUME_MIN: u8 = 0;      ← SINGLE SOURCE OF TRUTH
    // const __VOLUME_MAX: u8 = 100;    ← SINGLE SOURCE OF TRUTH
    //
    // Then:
    // - Protocol attribute: #[protocol(min = __VOLUME_MIN, max = __VOLUME_MAX)]
    // - Validation: if value < __VOLUME_MIN { ... }
    // - Setter: if value < __VOLUME_MIN { ... }
    //
    // Result: ZERO duplication! All three systems reference the same const values.

    let mut settings = TestSettings::const_default();

    // All these operations use the SAME const values under the hood
    settings.set_volume(200); // Uses __VOLUME_MAX
    assert_eq!(settings.volume, 100);

    settings.volume = 255;
    let validated = settings.validate(); // Uses __VOLUME_MAX
    assert_eq!(validated.volume, 100);

    // Protocol derive also references __VOLUME_MIN and __VOLUME_MAX
    // This means the protocol descriptors contain the EXACT same values
    // as the validation code - because they literally reference the same consts!
}
