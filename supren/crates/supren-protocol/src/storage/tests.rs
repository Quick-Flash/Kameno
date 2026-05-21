/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Comprehensive tests for the storage system.

use super::*;
use crate::ProtocolSettings;
use crate::entity::{GroupInfo, SettingDescriptor, ValidatorFn};
extern crate alloc;
use alloc::vec;
use alloc::vec::Vec;

// Test entities
#[derive(Clone, Debug, PartialEq)]
struct SimpleSettings {
    volume: u8,
    brightness: u8,
}

impl SimpleSettings {
    const fn const_default() -> Self {
        Self {
            volume: 50,
            brightness: 100,
        }
    }
}

impl ProtocolSettings for SimpleSettings {
    const DESCRIPTOR_COUNT: usize = 0;
    fn settings() -> &'static [SettingDescriptor] {
        &[]
    }
    fn groups() -> &'static [GroupInfo] {
        &[]
    }
    fn validators() -> &'static [ValidatorFn] {
        &[]
    }
}

impl StorageEntity for SimpleSettings {
    const STORAGE_KEY: u16 = 1;

    fn const_default() -> Self {
        Self::const_default()
    }
}

#[derive(Clone, Debug, PartialEq)]
struct ProfileData {
    name: [u8; 4],
    value: u32,
}

impl ProfileData {
    const fn const_default() -> Self {
        Self {
            name: [0; 4],
            value: 0,
        }
    }
}

impl ProtocolSettings for ProfileData {
    const DESCRIPTOR_COUNT: usize = 0;
    fn settings() -> &'static [SettingDescriptor] {
        &[]
    }
    fn groups() -> &'static [GroupInfo] {
        &[]
    }
    fn validators() -> &'static [ValidatorFn] {
        &[]
    }
}

impl StorageEntity for ProfileData {
    const STORAGE_KEY: u16 = 100;
    const IS_INSTANCED: bool = true;
    const INSTANCE_COUNT: usize = 4;

    fn const_default() -> Self {
        Self::const_default()
    }
}

// Tests
#[test]
fn test_storage_entity_key_non_instanced() {
    assert_eq!(entity_key::<SimpleSettings>(None), 1);
}

#[test]
#[should_panic]
fn test_storage_entity_key_non_instanced_with_instance() {
    entity_key::<SimpleSettings>(Some(0));
}

#[test]
fn test_storage_entity_key_instanced() {
    assert_eq!(entity_key::<ProfileData>(Some(0)), 100);
    assert_eq!(entity_key::<ProfileData>(Some(1)), 101);
    assert_eq!(entity_key::<ProfileData>(Some(2)), 102);
    assert_eq!(entity_key::<ProfileData>(Some(3)), 103);
}

#[test]
#[should_panic]
fn test_storage_entity_key_instanced_no_instance() {
    entity_key::<ProfileData>(None);
}

#[test]
#[should_panic]
fn test_storage_entity_key_instanced_out_of_bounds() {
    entity_key::<ProfileData>(Some(4));
}

#[test]
fn test_validate_instance_non_instanced() {
    assert!(validate_instance::<SimpleSettings>(None).is_ok());
    assert_eq!(
        validate_instance::<SimpleSettings>(Some(0)),
        Err(StorageError::InvalidInstance)
    );
}

#[test]
fn test_validate_instance_instanced() {
    assert_eq!(
        validate_instance::<ProfileData>(None),
        Err(StorageError::InvalidInstance)
    );

    for i in 0..4 {
        assert!(validate_instance::<ProfileData>(Some(i)).is_ok());
    }

    assert_eq!(
        validate_instance::<ProfileData>(Some(4)),
        Err(StorageError::InvalidInstance)
    );
}

#[test]
fn test_const_default() {
    let settings = SimpleSettings::const_default();
    assert_eq!(settings.volume, 50);
    assert_eq!(settings.brightness, 100);

    let profile = ProfileData::const_default();
    assert_eq!(profile.name, [0; 4]);
    assert_eq!(profile.value, 0);
}

#[test]
fn test_storage_entity_constants() {
    assert_eq!(SimpleSettings::STORAGE_KEY, 1);
    assert_eq!(SimpleSettings::IS_INSTANCED, false);
    assert_eq!(SimpleSettings::INSTANCE_COUNT, 1);

    assert_eq!(ProfileData::STORAGE_KEY, 100);
    assert_eq!(ProfileData::IS_INSTANCED, true);
    assert_eq!(ProfileData::INSTANCE_COUNT, 4);
}

#[test]
fn test_multiple_entity_types() {
    // Ensure different entity types have different keys
    assert_ne!(
        entity_key::<SimpleSettings>(None),
        entity_key::<ProfileData>(Some(0))
    );

    // Ensure instanced keys don't overlap
    let profile_keys: Vec<u16> = (0..4).map(|i| entity_key::<ProfileData>(Some(i))).collect();

    assert_eq!(profile_keys, vec![100, 101, 102, 103]);
}

// Integration test combining multiple components
#[test]
fn test_entity_lifecycle() {
    // Validate instances
    assert!(validate_instance::<SimpleSettings>(None).is_ok());
    assert!(validate_instance::<ProfileData>(Some(2)).is_ok());

    // Get storage keys
    let settings_key = entity_key::<SimpleSettings>(None);
    let profile_key = entity_key::<ProfileData>(Some(2));

    assert_eq!(settings_key, 1);
    assert_eq!(profile_key, 102);

    // Keys should be unique
    assert_ne!(settings_key, profile_key);
}

#[test]
fn test_entity_type_safety() {
    // Ensure the type system prevents mixing entity types
    // These should have different type IDs
    assert_ne!(
        core::any::TypeId::of::<SimpleSettings>(),
        core::any::TypeId::of::<ProfileData>()
    );
}
