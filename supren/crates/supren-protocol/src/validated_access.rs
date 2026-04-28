/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Validated access to settings for internal code
//!
//! This allows your application code to use the SAME validation logic
//! as the protocol, ensuring consistency between protocol updates and
//! internal updates.

use crate::entity::{ProtocolSettings, SettingDescriptor};

/// Query constraints from protocol descriptors
///
/// This properly handles all numeric types including floats and unsigned types
/// that don't fit in i64.
#[derive(Debug, Clone, Copy)]
pub enum SettingConstraints {
    U8 { min: Option<u8>, max: Option<u8> },
    U16 { min: Option<u16>, max: Option<u16> },
    U32 { min: Option<u32>, max: Option<u32> },
    U64 { min: Option<u64>, max: Option<u64> },
    I8 { min: Option<i8>, max: Option<i8> },
    I16 { min: Option<i16>, max: Option<i16> },
    I32 { min: Option<i32>, max: Option<i32> },
    I64 { min: Option<i64>, max: Option<i64> },
    F32 { min: Option<f32>, max: Option<f32> },
    F64 { min: Option<f64>, max: Option<f64> },
    Bool,
    Enum { variant_count: u8 },
    Bytes { max_len: usize },
}

impl SettingConstraints {
    /// Validate a u8 value against these constraints
    pub fn validate_u8(&self, value: u8) -> Result<u8, ValidationError> {
        match self {
            Self::U8 { min, max } => {
                if let Some(min) = min {
                    if value < *min {
                        return Err(ValidationError::BelowMinimum { min: *min as i64 });
                    }
                }
                if let Some(max) = max {
                    if value > *max {
                        return Err(ValidationError::AboveMaximum { max: *max as i64 });
                    }
                }
                Ok(value)
            }
            _ => Ok(value), // Wrong type, but let it through
        }
    }

    /// Validate a u16 value against these constraints
    pub fn validate_u16(&self, value: u16) -> Result<u16, ValidationError> {
        match self {
            Self::U16 { min, max } => {
                if let Some(min) = min {
                    if value < *min {
                        return Err(ValidationError::BelowMinimum { min: *min as i64 });
                    }
                }
                if let Some(max) = max {
                    if value > *max {
                        return Err(ValidationError::AboveMaximum { max: *max as i64 });
                    }
                }
                Ok(value)
            }
            _ => Ok(value),
        }
    }

    /// Validate a u32 value against these constraints
    pub fn validate_u32(&self, value: u32) -> Result<u32, ValidationError> {
        match self {
            Self::U32 { min, max } => {
                if let Some(min) = min {
                    if value < *min {
                        return Err(ValidationError::BelowMinimum { min: *min as i64 });
                    }
                }
                if let Some(max) = max {
                    if value > *max {
                        return Err(ValidationError::AboveMaximum { max: *max as i64 });
                    }
                }
                Ok(value)
            }
            _ => Ok(value),
        }
    }

    /// Validate a u64 value against these constraints
    pub fn validate_u64(&self, value: u64) -> Result<u64, ValidationError> {
        match self {
            Self::U64 { min, max } => {
                if let Some(min) = min {
                    if value < *min {
                        return Err(ValidationError::BelowMinimum { min: *min as i64 });
                    }
                }
                if let Some(max) = max {
                    if value > *max {
                        return Err(ValidationError::AboveMaximum { max: *max as i64 });
                    }
                }
                Ok(value)
            }
            _ => Ok(value),
        }
    }

    /// Validate an f32 value against these constraints
    pub fn validate_f32(&self, value: f32) -> Result<f32, ValidationError> {
        match self {
            Self::F32 { min, max } => {
                if let Some(min) = min {
                    if value < *min {
                        return Err(ValidationError::BelowMinimum { min: *min as i64 });
                    }
                }
                if let Some(max) = max {
                    if value > *max {
                        return Err(ValidationError::AboveMaximum { max: *max as i64 });
                    }
                }
                Ok(value)
            }
            _ => Ok(value),
        }
    }

    /// Clamp a u8 value to valid range
    pub fn clamp_u8(&self, value: u8) -> u8 {
        match self {
            Self::U8 { min, max } => {
                let mut result = value;
                if let Some(min) = min {
                    result = result.max(*min);
                }
                if let Some(max) = max {
                    result = result.min(*max);
                }
                result
            }
            _ => value,
        }
    }

    /// Clamp a u16 value to valid range
    pub fn clamp_u16(&self, value: u16) -> u16 {
        match self {
            Self::U16 { min, max } => {
                let mut result = value;
                if let Some(min) = min {
                    result = result.max(*min);
                }
                if let Some(max) = max {
                    result = result.min(*max);
                }
                result
            }
            _ => value,
        }
    }

    /// Clamp an f32 value to valid range
    pub fn clamp_f32(&self, value: f32) -> f32 {
        match self {
            Self::F32 { min, max } => {
                let mut result = value;
                if let Some(min) = min {
                    result = result.max(*min);
                }
                if let Some(max) = max {
                    result = result.min(*max);
                }
                result
            }
            _ => value,
        }
    }
}

/// Trait for types that expose their protocol constraints
///
/// This allows internal code to query min/max/variants and validate
/// updates using the same rules as the protocol.
pub trait ValidatedSettings: ProtocolSettings {
    /// Get constraints for a field by name
    fn get_constraints(field_name: &str) -> Option<SettingConstraints> {
        Self::settings()
            .iter()
            .find(|desc| desc.info().name == field_name)
            .map(|desc| extract_constraints(desc))
    }

    /// Get all field names with their constraints
    fn list_fields() -> impl Iterator<Item = (&'static str, SettingConstraints)> {
        Self::settings()
            .iter()
            .map(|desc| (desc.info().name, extract_constraints(desc)))
    }

    /// Validate a value against constraints
    fn validate_u8(field_name: &str, value: u8) -> Result<u8, ValidationError> {
        let constraints = Self::get_constraints(field_name).ok_or(ValidationError::UnknownField)?;

        constraints.validate_u8(value)
    }

    /// Validate and clamp a value to valid range
    fn clamp_u8(field_name: &str, value: u8) -> u8 {
        let Some(constraints) = Self::get_constraints(field_name) else {
            return value;
        };

        constraints.clamp_u8(value)
    }
}

/// Validation error types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationError {
    UnknownField,
    BelowMinimum { min: i64 },
    AboveMaximum { max: i64 },
    InvalidEnumVariant,
}

/// Extract constraints from a descriptor
fn extract_constraints(desc: &SettingDescriptor) -> SettingConstraints {
    match desc {
        SettingDescriptor::U8 { min, max, .. } => SettingConstraints::U8 {
            min: *min,
            max: *max,
        },
        SettingDescriptor::U16 { min, max, .. } => SettingConstraints::U16 {
            min: *min,
            max: *max,
        },
        SettingDescriptor::U32 { min, max, .. } => SettingConstraints::U32 {
            min: *min,
            max: *max,
        },
        SettingDescriptor::U64 { min, max, .. } => SettingConstraints::U64 {
            min: *min,
            max: *max,
        },
        SettingDescriptor::I8 { min, max, .. } => SettingConstraints::I8 {
            min: *min,
            max: *max,
        },
        SettingDescriptor::I16 { min, max, .. } => SettingConstraints::I16 {
            min: *min,
            max: *max,
        },
        SettingDescriptor::I32 { min, max, .. } => SettingConstraints::I32 {
            min: *min,
            max: *max,
        },
        SettingDescriptor::I64 { min, max, .. } => SettingConstraints::I64 {
            min: *min,
            max: *max,
        },
        SettingDescriptor::F32 { min, max, .. } => SettingConstraints::F32 {
            min: *min,
            max: *max,
        },
        SettingDescriptor::F64 { min, max, .. } => SettingConstraints::F64 {
            min: *min,
            max: *max,
        },
        SettingDescriptor::Bool { .. } => SettingConstraints::Bool,
        SettingDescriptor::Enum { variants, .. } => SettingConstraints::Enum {
            variant_count: variants.len() as u8,
        },
        SettingDescriptor::Bytes { max_len, .. } => SettingConstraints::Bytes { max_len: *max_len },
    }
}

/// Helper macro for validated updates
///
/// # Example
/// ```ignore
/// validated_update!(GlobalSettings, target_fps, 120)?;
/// ```
#[macro_export]
macro_rules! validated_update {
    ($type:ty, $field:ident, $value:expr) => {{
        use $crate::validated_access::ValidatedSettings;

        // Validate the value
        let validated = <$type as ValidatedSettings>::validate_u8(stringify!($field), $value)?;

        // Update via ProtocolType
        <$type as $crate::protocol_type::ProtocolType>::protocol_update(|settings| {
            settings.$field = validated;
        })
    }};
}

/// Helper macro for clamped updates (never fails)
///
/// # Example
/// ```ignore
/// clamped_update!(GlobalSettings, target_fps, user_input);
/// ```
#[macro_export]
macro_rules! clamped_update {
    ($type:ty, $field:ident, $value:expr) => {{
        use $crate::validated_access::ValidatedSettings;

        // Clamp the value to valid range
        let clamped = <$type as ValidatedSettings>::clamp_u8(stringify!($field), $value);

        // Update via ProtocolType
        <$type as $crate::protocol_type::ProtocolType>::protocol_update(|settings| {
            settings.$field = clamped;
        })
    }};
}

// Auto-implement ValidatedSettings for all ProtocolSettings types
impl<T: ProtocolSettings> ValidatedSettings for T {}
