/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/// Trait for types that can be used in protocol communication
/// This provides the bridge between protocol descriptors and actual data types
pub trait ProtocolType: Sized {
    /// Get a reference to static protocol data for this type
    /// For settings, this should be stored in a global cache
    /// For telemetry, this should be the live data structure
    fn protocol_ref() -> &'static Self;

    /// Update protocol data (only for settings)
    /// Returns error if update fails or type is read-only
    fn protocol_update<F>(f: F) -> Result<(), ()>
    where
        F: FnOnce(&mut Self);
}

/// Marker trait for types that can generate default values at compile time
/// This enables automatic Default implementation from protocol attributes
pub trait ProtocolDefault {
    /// Create a default instance based on protocol field defaults
    fn protocol_default() -> Self;
}

/// Helper macro for accessing protocol references in getter/setter functions
/// Usage in generated code:
/// ```ignore
/// getter: || {
///     let instance = protocol_ref!(MySettings);
///     instance.field_name
/// }
/// ```
#[macro_export]
macro_rules! protocol_ref {
    ($ty:ty) => {
        <$ty as $crate::protocol_type::ProtocolType>::protocol_ref()
    };
}

/// Helper macro for updating protocol data in setter functions
/// Usage in generated code:
/// ```ignore
/// setter: |value| {
///     protocol_update!(MySettings, |settings| {
///         settings.field_name = value;
///     })
/// }
/// ```
#[macro_export]
macro_rules! protocol_update {
    ($ty:ty, $f:expr) => {
        <$ty as $crate::protocol_type::ProtocolType>::protocol_update($f)
    };
}
