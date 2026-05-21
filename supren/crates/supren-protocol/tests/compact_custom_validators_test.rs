/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Test custom validator proc macro support

use supren_protocol::ProtocolSettings;
use supren_protocol::entity::set_setting;

// Custom validator functions
fn validate_even(_ptr: *const u8, _offset: u16, bytes: &[u8]) -> Result<(), &'static str> {
    let value = bytes[0];
    if value % 2 == 0 {
        Ok(())
    } else {
        Err("Value must be even")
    }
}

fn validate_multiple_of_5(_ptr: *const u8, _offset: u16, bytes: &[u8]) -> Result<(), &'static str> {
    let value = bytes[0];
    if value % 5 == 0 {
        Ok(())
    } else {
        Err("Value must be multiple of 5")
    }
}

fn validate_positive_f32(_ptr: *const u8, _offset: u16, bytes: &[u8]) -> Result<(), &'static str> {
    let value = f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    if value > 0.0 {
        Ok(())
    } else {
        Err("Value must be positive")
    }
}

// Test struct with validators
#[repr(C)]
#[derive(supren_protocol::Protocol)]
#[protocol(kind = "setting")]
struct Settings {
    #[protocol(validator = "validate_even")]
    pub even_value: u8,
    
    #[protocol(validator = "validate_multiple_of_5")]
    pub multiple_of_5: u8,
    
    #[protocol(validator = "validate_positive_f32", min = 0, max = 100)]
    pub positive_volume: f32,
    
    // Field without validator
    pub regular_field: u32,
}

#[test]
fn test_validators_generated() {
    // Check that validators table is generated
    let validators = Settings::validators();
    
    // Should have 3 validators (one for each unique validator function)
    assert_eq!(validators.len(), 3, "Should have 3 validators");
    
    println!("✅ Validators table generated with {} entries", validators.len());
}

#[test]
fn test_validator_ids_assigned() {
    let descriptors = Settings::settings();
    
    // Find descriptors with validators
    let even_desc = descriptors.iter().find(|d| d.name == "even_value").unwrap();
    let multiple_desc = descriptors.iter().find(|d| d.name == "multiple_of_5").unwrap();
    let volume_desc = descriptors.iter().find(|d| d.name == "positive_volume").unwrap();
    let regular_desc = descriptors.iter().find(|d| d.name == "regular_field").unwrap();
    
    // Check validator IDs are assigned (1-based, 0 = no validator)
    assert!(even_desc.has_validator(), "even_value should have validator");
    assert!(multiple_desc.has_validator(), "multiple_of_5 should have validator");
    assert!(volume_desc.has_validator(), "positive_volume should have validator");
    assert!(!regular_desc.has_validator(), "regular_field should NOT have validator");
    
    assert_ne!(even_desc.validator_id, 0, "even_value validator_id should not be 0");
    assert_ne!(multiple_desc.validator_id, 0, "multiple_of_5 validator_id should not be 0");
    assert_ne!(volume_desc.validator_id, 0, "positive_volume validator_id should not be 0");
    assert_eq!(regular_desc.validator_id, 0, "regular_field validator_id should be 0");
    
    println!("✅ Validator IDs: even={}, mult5={}, volume={}, regular={}", 
        even_desc.validator_id, multiple_desc.validator_id, 
        volume_desc.validator_id, regular_desc.validator_id);
}

#[test]
fn test_even_validator_accepts_valid() {
    let mut settings = Settings {
        even_value: 10,
        multiple_of_5: 0,
        positive_volume: 50.0,
        regular_field: 0,
    };
    
    let descriptors = Settings::settings();
    let groups = Settings::groups();
    let validators = Settings::validators();
    
    let even_desc = descriptors.iter().find(|d| d.name == "even_value").unwrap();
    
    // Set to even value (should succeed)
    let result = unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            even_desc,
            groups,
            validators,
            None,
            42u8,
        )
    };
    
    assert!(result.is_ok(), "Should accept even value");
    assert_eq!(settings.even_value, 42);
    
    println!("✅ Even validator accepts valid value (42)");
}

#[test]
fn test_even_validator_rejects_invalid() {
    let mut settings = Settings {
        even_value: 10,
        multiple_of_5: 0,
        positive_volume: 50.0,
        regular_field: 0,
    };
    
    let descriptors = Settings::settings();
    let groups = Settings::groups();
    let validators = Settings::validators();
    
    let even_desc = descriptors.iter().find(|d| d.name == "even_value").unwrap();
    
    // Set to odd value (should fail)
    let result = unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            even_desc,
            groups,
            validators,
            None,
            43u8,
        )
    };
    
    assert!(result.is_err(), "Should reject odd value");
    assert_eq!(result.unwrap_err(), "Value must be even");
    assert_eq!(settings.even_value, 10, "Value should not change on validation failure");
    
    println!("✅ Even validator rejects invalid value (43)");
}

#[test]
fn test_multiple_of_5_validator() {
    let mut settings = Settings {
        even_value: 10,
        multiple_of_5: 0,
        positive_volume: 50.0,
        regular_field: 0,
    };
    
    let descriptors = Settings::settings();
    let groups = Settings::groups();
    let validators = Settings::validators();
    
    let desc = descriptors.iter().find(|d| d.name == "multiple_of_5").unwrap();
    
    // Valid: 15 is multiple of 5
    let result = unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            desc,
            groups,
            validators,
            None,
            15u8,
        )
    };
    
    assert!(result.is_ok());
    assert_eq!(settings.multiple_of_5, 15);
    
    // Invalid: 17 is not multiple of 5
    let result = unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            desc,
            groups,
            validators,
            None,
            17u8,
        )
    };
    
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), "Value must be multiple of 5");
    assert_eq!(settings.multiple_of_5, 15, "Value unchanged");
    
    println!("✅ Multiple of 5 validator works");
}

#[test]
fn test_positive_f32_validator() {
    let mut settings = Settings {
        even_value: 10,
        multiple_of_5: 0,
        positive_volume: 50.0,
        regular_field: 0,
    };
    
    let descriptors = Settings::settings();
    let groups = Settings::groups();
    let validators = Settings::validators();
    
    let desc = descriptors.iter().find(|d| d.name == "positive_volume").unwrap();
    
    // Valid: 75.5 is positive
    let result = unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            desc,
            groups,
            validators,
            None,
            75.5f32,
        )
    };
    
    assert!(result.is_ok());
    assert_eq!(settings.positive_volume, 75.5);
    
    // Invalid: -10.0 is not positive
    // Note: Constraint check (min=0) happens before custom validator
    let result = unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            desc,
            groups,
            validators,
            None,
            -10.0f32,
        )
    };
    
    assert!(result.is_err());
    // Constraint check fails first (min=0)
    assert_eq!(result.unwrap_err(), "value below minimum");
    assert_eq!(settings.positive_volume, 75.5, "Value unchanged");
    
    // Test edge case: 0.0 passes constraint (min=0) but fails custom validator (must be > 0)
    let result = unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            desc,
            groups,
            validators,
            None,
            0.0f32,
        )
    };
    
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), "Value must be positive");
    assert_eq!(settings.positive_volume, 75.5, "Value unchanged");
    
    println!("✅ Positive F32 validator works");
}

#[test]
fn test_field_without_validator() {
    let mut settings = Settings {
        even_value: 10,
        multiple_of_5: 0,
        positive_volume: 50.0,
        regular_field: 0,
    };
    
    let descriptors = Settings::settings();
    let groups = Settings::groups();
    let validators = Settings::validators();
    
    let desc = descriptors.iter().find(|d| d.name == "regular_field").unwrap();
    
    // Should accept any value (no validator)
    let result = unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            desc,
            groups,
            validators,
            None,
            12345u32,
        )
    };
    
    assert!(result.is_ok());
    assert_eq!(settings.regular_field, 12345);
    
    println!("✅ Field without validator accepts any value");
}

#[test]
fn test_validators_and_constraints_combined() {
    let mut settings = Settings {
        even_value: 10,
        multiple_of_5: 0,
        positive_volume: 50.0,
        regular_field: 0,
    };
    
    let descriptors = Settings::settings();
    let groups = Settings::groups();
    let validators = Settings::validators();
    
    let desc = descriptors.iter().find(|d| d.name == "positive_volume").unwrap();
    
    // This field has both constraints (min=0, max=100) AND custom validator (positive)
    
    // Test constraint: value > max (should fail constraint check first)
    let result = unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            desc,
            groups,
            validators,
            None,
            150.0f32,
        )
    };
    
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), "value above maximum");
    
    // Test constraint: negative value (should fail min constraint check first, before custom validator)
    let result = unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            desc,
            groups,
            validators,
            None,
            -5.0f32,
        )
    };
    
    assert!(result.is_err());
    // Constraint check happens first (min=0), so this fails on min constraint
    assert_eq!(result.unwrap_err(), "value below minimum");
    
    // Test valid: within range AND positive
    let result = unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            desc,
            groups,
            validators,
            None,
            75.0f32,
        )
    };
    
    assert!(result.is_ok());
    assert_eq!(settings.positive_volume, 75.0);
    
    println!("✅ Validators and constraints work together");
}

#[test]
fn test_multiple_fields_same_validator() {
    // Test that same validator can be reused across fields
    #[repr(C)]
    #[derive(supren_protocol::Protocol)]
    #[protocol(kind = "setting")]
    struct SettingsWithSharedValidator {
        #[protocol(validator = "validate_even")]
        pub field1: u8,
        
        #[protocol(validator = "validate_even")]
        pub field2: u8,
        
        #[protocol(validator = "validate_even")]
        pub field3: u8,
    }
    
    let validators = SettingsWithSharedValidator::validators();
    let descriptors = SettingsWithSharedValidator::settings();
    
    // Should only have 1 unique validator
    assert_eq!(validators.len(), 1, "Should deduplicate validators");
    
    // All fields should reference the same validator ID
    let id1 = descriptors[0].validator_id;
    let id2 = descriptors[1].validator_id;
    let id3 = descriptors[2].validator_id;
    
    assert_eq!(id1, id2);
    assert_eq!(id2, id3);
    assert_ne!(id1, 0);
    
    println!("✅ Multiple fields can share same validator");
}
