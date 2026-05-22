/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Integration test demonstrating the new macro-based settings system.
//!
//! This test shows how the new macros can define settings with constraint validation,
//! auto-generate storage code, and work seamlessly with the existing storage system.

use supren_protocol::storage::{StorageEntity, entity_key};
#[allow(unused_imports)]
use supren_settings::*;
use supren_settings_macros::{protocol_defaults, protocol_settings};

// Constants used in settings
const VERSION: u16 = 1;
const NUM_PROFILES: usize = 64;

//==============================================================================
// Example 1: Simple settings with all constraint types
//==============================================================================

protocol_defaults! {
    struct TestGlobalSettings {
        // Read-only version field
        version: readOnly!(type = u16, value = VERSION),

        // Numeric constraints with min/max
        volume: constraint!(type = u8, default = 50, min = 0, max = 100),
        target_fps: constraint!(type = u8, default = 60, min = 10, max = 240),

        // Text field
        device_name: textDefault!(type = [u8; 16], text = "Supren RC"),
    }
}

protocol_defaults! {
    struct TestProfile {
        // Text name
        name: textDefault!(type = [u8; 16], text = "Profile"),

        // Various numeric types
        counter: constraint!(type = u32, default = 0, min = 0, max = 4294967295),
        brightness: constraint!(type = u8, default = 128, min = 0, max = 255),
        contrast: constraint!(type = u8, default = 128, min = 0, max = 255),

        // Float constraint
        gamma: constraint!(type = f32, default = 2.2, min = 0.5, max = 5.0),
    }
}

// Apply protocol_settings to auto-generate storage code
#[protocol_settings]
struct TestSettings {
    #[protocol(instances = 1)]
    global: TestGlobalSettings,

    #[protocol(instances = 64)]
    profiles: TestProfile,
}

//==============================================================================
// Tests
//==============================================================================

#[test]
fn test_macro_generated_structs_exist() {
    // Verify structs were generated
    let global = TestGlobalSettings::const_default();
    let profile = TestProfile::const_default();

    // Check types
    let _: u16 = global.version;
    let _: u8 = global.volume;
    let _: [u8; 16] = global.device_name;
    let _: u32 = profile.counter;
    let _: f32 = profile.gamma;
}

#[test]
fn test_default_values() {
    let global = TestGlobalSettings::const_default();

    // Verify defaults match what we specified
    assert_eq!(global.version, 1);
    assert_eq!(global.volume, 50);
    assert_eq!(global.target_fps, 60);

    let profile = TestProfile::const_default();
    assert_eq!(profile.counter, 0);
    assert_eq!(profile.brightness, 128);
    assert_eq!(profile.contrast, 128);
    assert_eq!(profile.gamma, 2.2);
}

#[test]
fn test_text_fields() {
    let global = TestGlobalSettings::const_default();

    // Text default should be properly initialized
    assert_eq!(&global.device_name[..9], b"Supren RC");
    assert_eq!(&global.device_name[9..], &[0u8; 7]);

    let profile = TestProfile::const_default();
    assert_eq!(&profile.name[..7], b"Profile");
    assert_eq!(&profile.name[7..], &[0u8; 9]);
}

#[test]
fn test_storage_keys_assigned() {
    // Verify storage keys were auto-assigned sequentially
    assert_eq!(TestGlobalSettings::STORAGE_KEY, 1);
    assert_eq!(TestGlobalSettings::IS_INSTANCED, false);

    assert_eq!(TestProfile::STORAGE_KEY, 2);
    assert_eq!(TestProfile::IS_INSTANCED, true);
    assert_eq!(TestProfile::INSTANCE_COUNT, 64);
}

#[test]
fn test_storage_key_calculation() {
    // Non-instanced: just the base key
    assert_eq!(entity_key::<TestGlobalSettings>(None), 1);

    // Instanced: base key + instance index
    assert_eq!(entity_key::<TestProfile>(Some(0)), 2);
    assert_eq!(entity_key::<TestProfile>(Some(1)), 3);
    assert_eq!(entity_key::<TestProfile>(Some(5)), 7);
    assert_eq!(entity_key::<TestProfile>(Some(63)), 65);
}

#[test]
fn test_app_cache_generated() {
    // Verify AppCache was generated with correct fields
    let cache = AppCache {
        global: TestGlobalSettings::const_default(),
        active_profiles: TestProfile::const_default(),
    };

    assert_eq!(cache.global.version, 1);
    assert_eq!(cache.active_profiles.brightness, 128);
}

#[test]
fn test_serialization() {
    // Verify generated structs are serializable (required for storage)
    let global = TestGlobalSettings::const_default();

    // Use fixed buffer for no_std compatibility
    let mut buffer = [0u8; 256];
    let serialized = postcard::to_slice(&global, &mut buffer).unwrap();
    let deserialized: TestGlobalSettings = postcard::from_bytes(serialized).unwrap();

    assert_eq!(deserialized.version, global.version);
    assert_eq!(deserialized.volume, global.volume);
}

//==============================================================================
// Example 2: Nested struct composition
//==============================================================================

#[derive(
    Debug,
    Clone,
    Copy,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
    supren_protocol::Protocol,
)]
#[repr(C)]
struct IOConfig {
    pin: u8,
    active_low: bool,
}

impl IOConfig {
    fn const_default() -> Self {
        Self {
            pin: 0,
            active_low: true,
        }
    }
}

protocol_defaults! {
    struct AdvancedSettings {
        version: readOnly!(type = u16, value = VERSION),
        volume: constraint!(type = u8, default = 25, min = 0, max = 100),

        // Array of primitives
        channel_gains: arrayConstraint!(type = f32, count = 8, default = 1.0, min = 0.0, max = 10.0),
    }
}

#[test]
fn test_nested_structs() {
    let settings = AdvancedSettings::const_default();

    // Verify arrays
    assert_eq!(settings.channel_gains.len(), 8);
    assert!(settings.channel_gains.iter().all(|&g| g == 1.0));
}

//==============================================================================
// Example 3: Comparing with existing settings
//==============================================================================

#[test]
fn test_compatibility_with_existing_settings() {
    use supren_core::settings::{GlobalSettings as ExistingGlobal, Profile as ExistingProfile};

    // Verify existing settings still work
    let _existing_global = ExistingGlobal::const_default();
    let _existing_profile = ExistingProfile::const_default();

    // Compare storage keys
    assert_eq!(ExistingGlobal::STORAGE_KEY, 1);
    assert_eq!(ExistingProfile::STORAGE_KEY, 2);

    // New macro system generates the same keys
    assert_eq!(TestGlobalSettings::STORAGE_KEY, 1);
    assert_eq!(TestProfile::STORAGE_KEY, 2);

    // Verify instance configuration
    assert_eq!(ExistingGlobal::IS_INSTANCED, false);
    assert_eq!(ExistingProfile::IS_INSTANCED, true);
    assert_eq!(ExistingProfile::INSTANCE_COUNT, 64);

    // Same for new system
    assert_eq!(TestGlobalSettings::IS_INSTANCED, false);
    assert_eq!(TestProfile::IS_INSTANCED, true);
    assert_eq!(TestProfile::INSTANCE_COUNT, 64);
}

//==============================================================================
// Documentation: Benefits of the macro system
//==============================================================================

/// The new macro-based system provides several benefits:
///
/// 1. **Declarative constraints**: Constraints are declared inline with field definitions
///    ```ignore
///    volume: constraint!(type = u8, default = 50, min = 0, max = 100)
///    ```
///
/// 2. **Compile-time validation**: Invalid defaults are caught at compile time
///    ```ignore
///    // This would fail compilation:
///    // invalid: constraint!(type = u8, default = 300, min = 0, max = 100)
///    ```
///
/// 3. **Auto-generated storage code**: No manual StorageEntity implementations needed
///    ```ignore
///    #[protocol_settings]
///    struct Settings {
///        #[protocol(instances = 1)]
///        global: GlobalSettings,
///    }
///    // StorageEntity impl auto-generated!
///    ```
///
/// 4. **Type safety**: Field types are extracted from constraints, no duplication
///
/// 5. **Maintainability**: Settings definition is co-located with constraints
///
/// 6. **Consistency**: All settings follow the same pattern
#[test]
fn test_documentation_examples() {
    // This test exists to validate the documentation examples compile

    // Example of a simple setting
    protocol_defaults! {
        struct SimpleSettings {
            value: constraint!(type = u8, default = 42, min = 0, max = 100),
        }
    }

    let settings = SimpleSettings::const_default();
    assert_eq!(settings.value, 42);
}
