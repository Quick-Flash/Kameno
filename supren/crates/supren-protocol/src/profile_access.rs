/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Profile access trait for reading all profiles (not just active)
//!
//! This enables protocol operations to read any profile instance,
//! while still only allowing updates to the active profile.

use crate::protocol_type::ProtocolType;

/// Extended trait for types that support instance-based access
///
/// This is designed for replicated settings like profiles where:
/// - You want to READ any instance (even if slow)
/// - You only want to UPDATE the active instance (fast, cached)
pub trait ProfileAccess: ProtocolType {
    /// Get reference to a specific instance
    ///
    /// - `None` or `Some(active_index)` returns cached active profile (fast)
    /// - `Some(other_index)` may require async flash read (slow)
    ///
    /// Returns None if instance doesn't exist or can't be loaded
    fn get_instance(instance: Option<u16>) -> Option<&'static Self>;

    /// Get total number of instances
    fn instance_count() -> u16;

    /// Check if an instance is the currently active one
    fn is_active_instance(instance: Option<u16>) -> bool;
}

/// Helper for implementing ProfileAccess with async profile loading
///
/// This provides a pattern for loading non-active profiles on-demand.
///
/// # Example
///
/// ```ignore
/// impl ProfileAccess for Profile {
///     fn get_instance(instance: Option<u16>) -> Option<&'static Self> {
///         match instance {
///             None => Some(Self::protocol_ref()), // Active profile
///             Some(idx) if is_active_profile(idx) => Some(Self::protocol_ref()),
///             Some(idx) => {
///                 // Non-active profile - need to load from flash
///                 // This is a slow operation!
///                 load_profile_blocking(idx)
///             }
///         }
///     }
///     
///     fn instance_count() -> u16 { 64 }
///     
///     fn is_active_instance(instance: Option<u16>) -> bool {
///         match instance {
///             None => true,
///             Some(idx) => idx == get_active_profile_index() as u16
///         }
///     }
/// }
/// ```

// Helper for blocking profile loads (requires sync context)
// Application must implement this based on their storage system
pub trait ProfileLoader {
    type Profile;

    /// Load a profile synchronously
    ///
    /// WARNING: This may block! Only call when:
    /// - Not in critical path
    /// - Not holding locks
    /// - System can tolerate flash read latency
    fn load_profile_sync(instance: u16) -> Option<&'static Self::Profile>;
}

/// Async variant for non-blocking profile access
///
/// This is preferred when you have an async context available.
#[allow(async_fn_in_trait)]
pub trait ProfileAccessAsync: ProtocolType
where
    Self: 'static,
{
    /// Asynchronously get reference to a specific instance
    ///
    /// - Active instance returns immediately from cache
    /// - Non-active instances load from flash (slow but non-blocking)
    async fn get_instance_async(instance: Option<u16>) -> Option<&'static Self>;

    /// Get total number of instances
    fn instance_count() -> u16;
}

/// Strategy for handling non-active profile reads
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileReadStrategy {
    /// Only allow reading active profile
    /// Attempts to read non-active return None
    ActiveOnly,

    /// Allow reading any profile via blocking flash read
    /// WARNING: May block for several milliseconds!
    BlockingRead,

    /// Return cached value if available, None otherwise
    /// Useful with LRU cache of recently accessed profiles
    CachedOnly,
}

/// Configuration for profile access behavior
pub struct ProfileAccessConfig {
    pub read_strategy: ProfileReadStrategy,
    pub cache_size: usize,
}

impl Default for ProfileAccessConfig {
    fn default() -> Self {
        Self {
            read_strategy: ProfileReadStrategy::ActiveOnly,
            cache_size: 1, // Just active profile
        }
    }
}

/// Helper macro to implement ProfileAccess for active-only access
///
/// Use this for the simple case where you only expose the active profile.
#[macro_export]
macro_rules! impl_profile_access_active_only {
    ($type:ty, $count:expr) => {
        impl $crate::profile_access::ProfileAccess for $type {
            fn get_instance(instance: Option<u16>) -> Option<&'static Self> {
                match instance {
                    None => Some(Self::protocol_ref()),
                    Some(idx) if Self::is_active_instance(Some(idx)) => Some(Self::protocol_ref()),
                    Some(_) => None, // Non-active profiles not accessible
                }
            }

            fn instance_count() -> u16 {
                $count
            }

            fn is_active_instance(instance: Option<u16>) -> bool {
                // All non-specified instances are considered "active" context
                instance.is_none()
            }
        }
    };
}

/// Helper macro to implement ProfileAccess with blocking flash reads
///
/// Use this when you want to allow reading any profile, accepting the
/// performance cost of blocking flash reads.
#[macro_export]
macro_rules! impl_profile_access_blocking {
    ($type:ty, $count:expr, $active_fn:expr, $load_fn:expr) => {
        impl $crate::profile_access::ProfileAccess for $type {
            fn get_instance(instance: Option<u16>) -> Option<&'static Self> {
                match instance {
                    None => Some(Self::protocol_ref()),
                    Some(idx) if idx == $active_fn() => Some(Self::protocol_ref()),
                    Some(idx) if idx < $count => {
                        // WARNING: Blocking flash read!
                        $load_fn(idx)
                    }
                    Some(_) => None, // Out of range
                }
            }

            fn instance_count() -> u16 {
                $count
            }

            fn is_active_instance(instance: Option<u16>) -> bool {
                match instance {
                    None => true,
                    Some(idx) => idx == $active_fn(),
                }
            }
        }
    };
}
