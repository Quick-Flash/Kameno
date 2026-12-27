/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Storage backend abstraction.
//!
//! This module defines the `StorageBackend` trait that abstracts over different
//! storage implementations (flash, RAM, file system, etc.). This allows the
//! storage system to be tested without requiring actual flash hardware.

#[cfg(test)]
use super::StorageError;
use super::StorageResult;
use kameno_no_panic::no_panic;

/// Trait for storage backend implementations.
///
/// This abstraction allows different storage implementations:
/// - `FlashBackend`: Sequential storage on embedded flash
/// - `RamBackend`: In-memory HashMap for testing
/// - `FileBackend`: File system storage for desktop testing
///
/// # Thread Safety
/// Implementations must be thread-safe or used with appropriate synchronization.
pub trait StorageBackend {
    /// Store a value at the given key.
    ///
    /// # Arguments
    /// - `key`: Storage key (typically from `entity_key()`)
    /// - `data`: Serialized data bytes
    ///
    /// # Errors
    /// Returns `StorageError::StorageFailed` if the write fails.
    fn store(&mut self, key: u16, data: &[u8]) -> StorageResult<()>;

    /// Load a value for the given key.
    ///
    /// # Arguments
    /// - `key`: Storage key to load
    /// - `buffer`: Buffer to write the data into
    ///
    /// # Returns
    /// - `Ok(Some(len))`: Data was found and written to buffer (returns length)
    /// - `Ok(None)`: Key not found
    /// - `Err(_)`: Storage operation failed
    ///
    /// # Errors
    /// Returns `StorageError::StorageFailed` if the read fails.
    fn load(&mut self, key: u16, buffer: &mut [u8]) -> StorageResult<Option<usize>>;

    /// Clear all stored data (optional, for testing).
    #[no_panic]
    fn clear(&mut self) -> StorageResult<()> {
        Ok(())
    }
}

/// In-memory storage backend for testing.
///
/// Uses a simple vector-based map (key-value pairs).
/// Not optimized for performance, but sufficient for unit tests.
#[cfg(test)]
pub struct RamBackend {
    storage: alloc::vec::Vec<(u16, alloc::vec::Vec<u8>)>,
}

#[cfg(test)]
impl RamBackend {
    pub fn new() -> Self {
        Self {
            storage: alloc::vec::Vec::new(),
        }
    }
}

#[cfg(test)]
impl Default for RamBackend {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
impl StorageBackend for RamBackend {
    fn store(&mut self, key: u16, data: &[u8]) -> StorageResult<()> {
        // Remove existing entry if present
        self.storage.retain(|(k, _)| *k != key);

        // Add new entry
        self.storage.push((key, data.to_vec()));
        Ok(())
    }

    fn load(&mut self, key: u16, buffer: &mut [u8]) -> StorageResult<Option<usize>> {
        if let Some((_, data)) = self.storage.iter().find(|(k, _)| *k == key) {
            if data.len() > buffer.len() {
                return Err(StorageError::StorageFailed);
            }
            buffer[..data.len()].copy_from_slice(data);
            Ok(Some(data.len()))
        } else {
            Ok(None)
        }
    }

    fn clear(&mut self) -> StorageResult<()> {
        self.storage.clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    extern crate alloc;

    #[test]
    fn test_ram_backend_store_and_load() {
        let mut backend = RamBackend::new();
        let data = b"test data";

        backend.store(1, data).unwrap();

        let mut buffer = [0u8; 32];
        let len = backend.load(1, &mut buffer).unwrap().unwrap();

        assert_eq!(len, data.len());
        assert_eq!(&buffer[..len], data);
    }

    #[test]
    fn test_ram_backend_not_found() {
        let mut backend = RamBackend::new();
        let mut buffer = [0u8; 32];

        let result = backend.load(1, &mut buffer).unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn test_ram_backend_overwrite() {
        let mut backend = RamBackend::new();

        backend.store(1, b"first").unwrap();
        backend.store(1, b"second").unwrap();

        let mut buffer = [0u8; 32];
        let len = backend.load(1, &mut buffer).unwrap().unwrap();

        assert_eq!(&buffer[..len], b"second");
    }

    #[test]
    fn test_ram_backend_clear() {
        let mut backend = RamBackend::new();

        backend.store(1, b"test").unwrap();
        backend.clear().unwrap();

        let mut buffer = [0u8; 32];
        let result = backend.load(1, &mut buffer).unwrap();
        assert!(result.is_none());
    }
}
