/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Generic storage system for Protocol-derived entities.
//!
//! This module provides a flexible storage abstraction that works with any
//! struct that implements both `Protocol` and serialization traits. It handles:
//! - Type-safe entity registration via `StorageEntity` trait
//! - Generic load/store operations
//! - Automatic storage key management for instanced entities
//! - Cache management with active instance tracking
//!
//! The storage backend is abstracted via the `StorageBackend` trait, allowing
//! different implementations (flash, RAM, file system, etc.).

pub mod backend;
pub mod cache;

#[cfg(test)]
mod tests;

use crate::ProtocolSettings;

/// Error types for storage operations
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageError {
    /// Storage backend not initialized
    NotInitialized,
    /// Serialization failed
    SerializationFailed,
    /// Deserialization failed
    DeserializationFailed,
    /// Storage operation failed
    StorageFailed,
    /// Invalid instance index
    InvalidInstance,
    /// Entity not found
    NotFound,
}

pub type StorageResult<T> = Result<T, StorageError>;

/// Trait for entities that can be stored and accessed via protocol.
///
/// # Safety Requirements
/// - Must be `#[repr(C)]` for predictable memory layout
/// - Must implement `ProtocolSettings` for protocol access
/// - Must be serializable for persistence
///
/// # Example
/// ```ignore
/// use supren_protocol::{Protocol, storage::StorageEntity};
/// use serde::{Serialize, Deserialize};
///
/// #[derive(Protocol, Serialize, Deserialize, Clone)]
/// #[repr(C)]
/// #[protocol(kind = "setting")]
/// pub struct RadioSettings {
///     pub channel: u8,
///     pub power: u8,
/// }
///
/// impl StorageEntity for RadioSettings {
///     const STORAGE_KEY: u16 = 200;
/// }
/// ```
pub trait StorageEntity: ProtocolSettings + Clone + Sized + 'static {
    /// Base storage key for this entity type.
    /// For instanced entities, actual keys are computed as: BASE + instance_index
    const STORAGE_KEY: u16;

    /// Whether this entity has multiple instances (e.g., profiles).
    /// If true, load/store operations require an instance index.
    const IS_INSTANCED: bool = false;

    /// Number of instances (if instanced).
    /// Must be > 0 if IS_INSTANCED is true.
    const INSTANCE_COUNT: usize = 1;

    /// Optional: Provide a const default value for initialization.
    /// If not overridden, uses Clone of Default if available.
    fn const_default() -> Self
    where
        Self: Default,
    {
        Self::default()
    }
}

/// Calculate the storage key for a given entity and optional instance.
///
/// # Panics
/// Panics if instance index is out of bounds for instanced entities.
#[inline]
pub fn entity_key<T: StorageEntity>(instance: Option<usize>) -> u16 {
    if T::IS_INSTANCED {
        let idx = instance.expect("Instance index required for instanced entity");
        if idx >= T::INSTANCE_COUNT {
            panic!(
                "Instance index {} out of bounds for {} (max: {})",
                idx,
                core::any::type_name::<T>(),
                T::INSTANCE_COUNT
            );
        }
        T::STORAGE_KEY + idx as u16
    } else {
        if instance.is_some() {
            panic!(
                "Instance index provided for non-instanced entity {}",
                core::any::type_name::<T>()
            );
        }
        T::STORAGE_KEY
    }
}

/// Validate instance index for an entity.
#[inline]
pub fn validate_instance<T: StorageEntity>(instance: Option<usize>) -> StorageResult<()> {
    if T::IS_INSTANCED {
        let idx = instance.ok_or(StorageError::InvalidInstance)?;
        if idx >= T::INSTANCE_COUNT {
            return Err(StorageError::InvalidInstance);
        }
    } else if instance.is_some() {
        return Err(StorageError::InvalidInstance);
    }
    Ok(())
}

#[cfg(test)]
mod entity_tests {
    use super::*;

    // Test entity for unit tests
    #[derive(Clone, Default)]
    #[allow(dead_code)]
    struct TestEntity {
        value: u32,
    }

    impl ProtocolSettings for TestEntity {
        const DESCRIPTOR_COUNT: usize = 0;
        fn settings() -> &'static [crate::entity::SettingDescriptor] {
            &[]
        }
        fn groups() -> &'static [crate::entity::GroupInfo] {
            &[]
        }
        fn validators() -> &'static [crate::entity::ValidatorFn] {
            &[]
        }
    }

    impl StorageEntity for TestEntity {
        const STORAGE_KEY: u16 = 100;
    }

    #[derive(Clone, Default)]
    #[allow(dead_code)]
    struct TestInstancedEntity {
        id: u8,
    }

    impl ProtocolSettings for TestInstancedEntity {
        const DESCRIPTOR_COUNT: usize = 0;
        fn settings() -> &'static [crate::entity::SettingDescriptor] {
            &[]
        }
        fn groups() -> &'static [crate::entity::GroupInfo] {
            &[]
        }
        fn validators() -> &'static [crate::entity::ValidatorFn] {
            &[]
        }
    }

    impl StorageEntity for TestInstancedEntity {
        const STORAGE_KEY: u16 = 200;
        const IS_INSTANCED: bool = true;
        const INSTANCE_COUNT: usize = 4;
    }

    #[test]
    fn test_entity_key_non_instanced() {
        assert_eq!(entity_key::<TestEntity>(None), 100);
    }

    #[test]
    #[should_panic(expected = "Instance index provided for non-instanced entity")]
    fn test_entity_key_non_instanced_with_instance() {
        entity_key::<TestEntity>(Some(0));
    }

    #[test]
    fn test_entity_key_instanced() {
        assert_eq!(entity_key::<TestInstancedEntity>(Some(0)), 200);
        assert_eq!(entity_key::<TestInstancedEntity>(Some(1)), 201);
        assert_eq!(entity_key::<TestInstancedEntity>(Some(3)), 203);
    }

    #[test]
    #[should_panic(expected = "Instance index required")]
    fn test_entity_key_instanced_without_instance() {
        entity_key::<TestInstancedEntity>(None);
    }

    #[test]
    #[should_panic(expected = "out of bounds")]
    fn test_entity_key_instanced_out_of_bounds() {
        entity_key::<TestInstancedEntity>(Some(4));
    }

    #[test]
    fn test_validate_instance() {
        assert!(validate_instance::<TestEntity>(None).is_ok());
        assert!(validate_instance::<TestEntity>(Some(0)).is_err());

        assert!(validate_instance::<TestInstancedEntity>(None).is_err());
        assert!(validate_instance::<TestInstancedEntity>(Some(0)).is_ok());
        assert!(validate_instance::<TestInstancedEntity>(Some(3)).is_ok());
        assert!(validate_instance::<TestInstancedEntity>(Some(4)).is_err());
    }
}
