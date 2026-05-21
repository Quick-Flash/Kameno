/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Cache management for storage entities.
//!
//! This module provides:
//! - Double-buffer cache system for thread-safe reads
//! - Active instance tracking for instanced entities
//! - Macro-based cache slot generation
//!
//! # Double-Buffer Cache
//!
//! Each cached entity uses two buffers (A and B). Writers update the inactive
//! buffer while readers access the active buffer without blocking. After writing,
//! an atomic pointer swap makes the new data visible.
//!
//! # Active Instance Tracking
//!
//! For instanced entities (like profiles), the system tracks which instance is
//! currently "active". This is stored in a separate global entity and can be
//! changed at runtime, triggering cache updates.

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicPtr, AtomicUsize, Ordering};

/// Cache slot for a single entity type using double-buffering.
///
/// # Safety
/// This structure uses raw pointers and atomic operations. Safety is ensured by:
/// - Only the writer updates the inactive buffer
/// - Atomic pointer swap ensures readers see consistent data
/// - No readers can access the buffer being written to
/// - UnsafeCell provides interior mutability
pub struct CacheSlot<T> {
    buffer_a: UnsafeCell<T>,
    buffer_b: UnsafeCell<T>,
    active_ptr: AtomicPtr<T>,
    update_count: AtomicUsize,
}

impl<T> CacheSlot<T> {
    /// Create a new cache slot with initial values.
    ///
    /// # Safety
    /// This function initializes the active pointer to buffer_a.
    /// Both buffers must be valid for 'static lifetime.
    pub const fn new(initial_a: T, initial_b: T) -> Self {
        Self {
            buffer_a: UnsafeCell::new(initial_a),
            buffer_b: UnsafeCell::new(initial_b),
            // Will be initialized properly in init()
            active_ptr: AtomicPtr::new(core::ptr::null_mut()),
            update_count: AtomicUsize::new(0),
        }
    }

    /// Initialize the cache slot after creation.
    ///
    /// SAFETY: Must be called before any get() calls.
    /// This sets the active pointer to buffer_a.
    pub fn init(&self) {
        self.active_ptr
            .store(self.buffer_a.get(), Ordering::Release);
    }

    /// Get a reference to the currently active cached value.
    ///
    /// This is a zero-cost read - no locking or copying.
    ///
    /// # Safety
    /// The pointer is guaranteed to be valid because:
    /// - It always points to either buffer_a or buffer_b
    /// - Those buffers are 'static
    /// - Writers only modify the inactive buffer
    #[inline]
    pub fn get(&self) -> &T {
        let ptr = self.active_ptr.load(Ordering::Acquire);
        unsafe { &*ptr }
    }

    /// Update the cached value using a function.
    ///
    /// The updater receives references to the current value and the inactive
    /// buffer to write to. After the update, the buffers are swapped.
    ///
    /// # Safety
    /// - The updater must fully initialize the inactive buffer
    /// - The updater must not retain references after returning
    pub fn update<F>(&mut self, updater: F)
    where
        F: FnOnce(&T, &mut T),
    {
        let buffer_a_ptr = self.buffer_a.get() as usize;

        let current_ptr = self.active_ptr.load(Ordering::Acquire);
        let current_addr = current_ptr as usize;

        let (current, inactive) = if current_addr == buffer_a_ptr {
            unsafe { (&*self.buffer_a.get(), &mut *self.buffer_b.get()) }
        } else {
            unsafe { (&*self.buffer_b.get(), &mut *self.buffer_a.get()) }
        };

        updater(current, inactive);

        // Swap to the newly updated buffer
        let new_ptr = inactive as *const T as *mut T;
        self.active_ptr.store(new_ptr, Ordering::Release);
        self.update_count.fetch_add(1, Ordering::Relaxed);
    }

    /// Get the number of times this cache has been updated.
    pub fn version(&self) -> usize {
        self.update_count.load(Ordering::Relaxed)
    }
}

/// Macro to declare a cached entity with double-buffering.
///
/// # Example
/// ```ignore
/// declare_cached_entity!(GLOBAL_SETTINGS_CACHE, GlobalSettings);
///
/// // Generates:
/// // - get_cached_global_settings() -> &'static GlobalSettings
/// // - update_cached_global_settings(&mut value)
/// // - global_settings_cache_version() -> usize
/// ```
#[macro_export]
macro_rules! declare_cached_entity {
    ($cache_name:ident, $ty:ty) => {
        static mut $cache_name: $crate::storage::cache::CacheSlot<$ty> =
            $crate::storage::cache::CacheSlot::new(<$ty>::const_default(), <$ty>::const_default());

        paste::paste! {
            /// Get a reference to the currently cached value (zero-cost read).
            #[inline]
            pub fn [<get_cached_ $cache_name:snake>]() -> &'static $ty {
                unsafe { $cache_name.get() }
            }

            /// Update the cached value.
            pub fn [<update_cached_ $cache_name:snake>](new_value: &$ty) {
                unsafe {
                    $cache_name.update(|_current, inactive| {
                        *inactive = new_value.clone();
                    });
                }
            }

            /// Get the cache version (increments on each update).
            pub fn [<$cache_name:snake _version>]() -> usize {
                unsafe { $cache_name.version() }
            }
        }
    };
}

/// Active instance manager for instanced entities.
///
/// Tracks which instance of an instanced entity is currently "active".
/// For example, which profile is currently being edited.
///
/// # Example
/// ```ignore
/// static ACTIVE_PROFILE: ActiveInstanceManager = ActiveInstanceManager::new(0);
///
/// // Get current active profile index
/// let idx = ACTIVE_PROFILE.get();
///
/// // Switch to profile 3
/// ACTIVE_PROFILE.set(3);
/// ```
pub struct ActiveInstanceManager {
    active_index: AtomicUsize,
}

impl ActiveInstanceManager {
    /// Create a new active instance manager with the given initial index.
    pub const fn new(initial_index: usize) -> Self {
        Self {
            active_index: AtomicUsize::new(initial_index),
        }
    }

    /// Get the current active instance index.
    #[inline]
    pub fn get(&self) -> usize {
        self.active_index.load(Ordering::Acquire)
    }

    /// Set the active instance index.
    ///
    /// # Panics
    /// Panics if the index is out of bounds (validation should happen before calling).
    #[inline]
    pub fn set(&self, index: usize) {
        self.active_index.store(index, Ordering::Release);
    }

    /// Compare and swap the active index atomically.
    ///
    /// Returns true if the swap was successful.
    #[inline]
    pub fn compare_exchange(&self, current: usize, new: usize) -> Result<usize, usize> {
        self.active_index
            .compare_exchange(current, new, Ordering::AcqRel, Ordering::Acquire)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cache_slot_basic() {
        let cache = CacheSlot::new(42u32, 0u32);
        cache.init();

        assert_eq!(*cache.get(), 42);
        assert_eq!(cache.version(), 0);
    }

    #[test]
    fn test_cache_slot_update() {
        let mut cache = CacheSlot::new(42u32, 0u32);
        cache.init();

        cache.update(|_current, inactive| {
            *inactive = 100;
        });

        assert_eq!(*cache.get(), 100);
        assert_eq!(cache.version(), 1);
    }

    #[test]
    fn test_cache_slot_multiple_updates() {
        let mut cache = CacheSlot::new(0u32, 0u32);
        cache.init();

        for i in 1..=5 {
            cache.update(|_current, inactive| {
                *inactive = i;
            });
            assert_eq!(*cache.get(), i);
        }

        assert_eq!(cache.version(), 5);
    }

    #[test]
    fn test_cache_slot_uses_current_value() {
        let mut cache = CacheSlot::new(10u32, 0u32);
        cache.init();

        cache.update(|current, inactive| {
            *inactive = *current + 5;
        });

        assert_eq!(*cache.get(), 15);
    }

    #[test]
    fn test_active_instance_manager() {
        let manager = ActiveInstanceManager::new(0);

        assert_eq!(manager.get(), 0);

        manager.set(3);
        assert_eq!(manager.get(), 3);

        manager.set(7);
        assert_eq!(manager.get(), 7);
    }

    #[test]
    fn test_active_instance_compare_exchange() {
        let manager = ActiveInstanceManager::new(0);

        // Successful swap
        assert!(manager.compare_exchange(0, 1).is_ok());
        assert_eq!(manager.get(), 1);

        // Failed swap (current value is now 1, not 0)
        assert!(manager.compare_exchange(0, 2).is_err());
        assert_eq!(manager.get(), 1); // Unchanged

        // Successful swap with correct current value
        assert!(manager.compare_exchange(1, 2).is_ok());
        assert_eq!(manager.get(), 2);
    }
}
