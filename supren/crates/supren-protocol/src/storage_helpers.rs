/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Helper utilities for integrating protocol with storage systems
//!
//! These helpers make it easy to implement ProtocolType for cached settings

use crate::protocol_type::ProtocolType;
use core::sync::atomic::{AtomicUsize, Ordering};

/// Helper for accessing double-buffered cached settings
///
/// # Safety
/// The pointer must be properly initialized and point to valid data
/// The atomic must use Acquire/Release ordering for writes
pub unsafe fn get_cached_from_atomic<T>(cache_ptr: &AtomicUsize) -> &'static T {
    let ptr = cache_ptr.load(Ordering::Acquire);
    unsafe { &*(ptr as *const T) }
}

/// Macro to implement ProtocolType for a cached settings type
///
/// # Example
/// ```ignore
/// impl_protocol_type_cached!(
///     GlobalSettings,
///     get_cached_app_cache().global_settings,
///     update_global_settings
/// );
/// ```
#[macro_export]
macro_rules! impl_protocol_type_cached {
    ($type:ty, $getter:expr, $updater:expr) => {
        impl $crate::protocol_type::ProtocolType for $type {
            fn protocol_ref() -> &'static Self {
                &$getter
            }

            fn protocol_update<F>(f: F) -> Result<(), ()>
            where
                F: FnOnce(&mut Self),
            {
                let mut value = Self::protocol_ref().clone();
                f(&mut value);

                // Call the async updater function (should spawn task)
                $updater(value);
                Ok(())
            }
        }
    };
}

/// Macro to implement ProtocolType for active profile only
///
/// This avoids the complexity of loading all profiles from flash
/// by only exposing the currently active profile via protocol.
///
/// # Example
/// ```ignore
/// impl_protocol_type_active_profile!(
///     Profile,
///     get_cached_app_cache().active_profile,
///     update_active_profile
/// );
/// ```
#[macro_export]
macro_rules! impl_protocol_type_active_profile {
    ($type:ty, $getter:expr, $updater:expr) => {
        impl $crate::protocol_type::ProtocolType for $type {
            fn protocol_ref() -> &'static Self {
                &$getter
            }

            fn protocol_update<F>(f: F) -> Result<(), ()>
            where
                F: FnOnce(&mut Self),
            {
                let mut profile = Self::protocol_ref().clone();
                f(&mut profile);

                // Call the async updater function (should spawn task)
                $updater(profile);
                Ok(())
            }
        }
    };
}

/// Helper trait for types that can spawn async storage tasks
///
/// Implement this in your application crate to bridge sync protocol
/// operations with async storage operations.
pub trait StorageTaskSpawner {
    /// Spawn an async task to store the value
    /// Should not block the caller
    fn spawn_store_task<F>(&self, task: F)
    where
        F: core::future::Future<Output = ()> + 'static;
}

/// Validation helper for settings updates
///
/// # Example
/// ```ignore
/// fn protocol_update<F>(f: F) -> Result<(), ()>
/// where
///     F: FnOnce(&mut Self)
/// {
///     validate_and_update(
///         Self::protocol_ref(),
///         f,
///         |s| s.validate(),
///         |s| spawn_store_task(s)
///     )
/// }
/// ```
pub fn validate_and_update<T, F, V, S>(
    current: &T,
    updater: F,
    validator: V,
    storer: S,
) -> Result<(), ()>
where
    T: Clone,
    F: FnOnce(&mut T),
    V: FnOnce(T) -> T,
    S: FnOnce(T),
{
    let mut value = current.clone();
    updater(&mut value);
    let validated = validator(value);
    storer(validated);
    Ok(())
}
