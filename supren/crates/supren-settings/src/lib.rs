/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![no_std]

//! # Supren Settings
//!
//! Declarative macros for constraint syntax in settings definitions.
//!
//! These macros provide the user-facing syntax for defining constraints on
//! settings fields. At runtime, they simply expand to the default value.
//! The `supren-settings-macros` proc macros parse these invocations to
//! extract constraint metadata.
//!
//! ## Constraint Macros
//! - `constraint!()` - Numeric fields with min/max constraints
//! - `read_only!()` - Immutable fields
//! - `enum_default!()` - Enum fields
//! - `text_default!()` - Text/byte array fields
//! - `array_default!()` - Primitive arrays with uniform constraints
//! - `nested!()` - Nested struct composition
//! - `array_nested!()` - Arrays of nested structs
//!
//! ## Example
//!
//! ```rust
//! use supren_settings::*;
//!
//! const VERSION: u16 = 1;
//!
//! // Verbose key=value syntax (PREFERRED - explicit and self-documenting)
//! let volume = constraint!(type = u8, default = 25, min = 0, max = 100);
//! let version = read_only!(type = u16, value = VERSION);
//! ```

// ============================================================================
// VERBOSE KEY=VALUE SYNTAX (PREFERRED)
// ============================================================================

/// constraint!(type = T, default = D, min = M, max = X) - Verbose explicit syntax (PREFERRED)
#[macro_export]
macro_rules! constraint {
    // Verbose key=value syntax (PREFERRED)
    (type = $ty:ty, default = $default:expr, min = $min:expr, max = $max:expr) => {
        $default as $ty
    };
    // Short syntax for backward compatibility (deprecated)
    ($ty:ty, $default:expr, $min:expr, $max:expr) => {
        $default as $ty
    };
}

/// readOnly!(type = T, value = V) - Read-only fields (verbose syntax preferred)
#[macro_export]
macro_rules! readOnly {
    // Verbose key=value syntax (PREFERRED)
    (type = $ty:ty, value = $value:expr) => {
        $value as $ty
    };
    // Short syntax for backward compatibility
    ($ty:ty, $value:expr) => {
        $value as $ty
    };
}

/// enumDefault!(type = T, default = D) - Enum fields (verbose syntax preferred)
#[macro_export]
macro_rules! enumDefault {
    // Verbose key=value syntax (PREFERRED)
    (type = $ty:ty, default = $default:expr) => {
        $default
    };
    // Short syntax for backward compatibility
    ($ty:ty, $default:expr) => {
        $default
    };
}

/// textDefault!(type = [u8; N], text = "...") - Text fields (verbose syntax preferred)
#[macro_export]
macro_rules! textDefault {
    // Verbose key=value syntax (PREFERRED)
    (type = $ty:ty, text = $text:expr) => {{
        let mut arr = [0u8; {
            let tmp: $ty = [0u8; 0];
            tmp.len()
        }];
        let bytes = $text.as_bytes();
        let len = bytes.len().min(arr.len());
        arr[..len].copy_from_slice(&bytes[..len]);
        arr
    }};
    // Short syntax for backward compatibility
    ($ty:ty, $text:expr) => {{
        let mut arr = [0u8; {
            let tmp: $ty = [0u8; 0];
            tmp.len()
        }];
        let bytes = $text.as_bytes();
        let len = bytes.len().min(arr.len());
        arr[..len].copy_from_slice(&bytes[..len]);
        arr
    }};
}

/// arrayConstraint!(type = T, count = N, default = D, min = M, max = X) - Array fields (verbose syntax preferred)
#[macro_export]
macro_rules! arrayConstraint {
    // Verbose key=value syntax (PREFERRED)
    (type = $ty:ty, count = $count:expr, default = $default:expr, min = $min:expr, max = $max:expr) => {
        [$default as $ty; $count]
    };
    // Short syntax for backward compatibility
    ($ty:ty, $count:expr, $default:expr, $min:expr, $max:expr) => {
        [$default as $ty; $count]
    };
}

// ============================================================================
// OLD KEY=VALUE SYNTAX (for backward compatibility)
// ============================================================================

/// Defines a numeric field with range constraints.
///
/// # Syntax
/// ```rust
/// # use supren_settings::*;
/// let field = constraint!(type = u8, default = 50, min = 0, max = 100);
/// # assert_eq!(field, 50);
/// ```
///
/// # Arguments
/// - `type` - The Rust type (u8, u16, u32, u64, i8, i16, i32, i64, f32, f64)
/// - `default` - Default value (can be const expression)
/// - `min` - Minimum value (inclusive)
/// - `max` - Maximum value (inclusive)
///
/// # Expansion
/// At runtime, expands to just the default value cast to the type.
/// (Macro definition above with both old and new syntax)

/// Defines a read-only (immutable) field.
///
/// # Syntax
/// ```rust
/// # use supren_settings::*;
/// const VERSION: u16 = 1;
/// let field = read_only!(type = u16, value = VERSION);
/// # assert_eq!(field, 1);
/// ```
///
/// # Arguments
/// - `type` - The Rust type
/// - `value` - The fixed value (can be const expression)
///
/// # Expansion
/// At runtime, expands to the value cast to the type.
#[macro_export]
macro_rules! read_only {
    (type = $ty:ty, value = $value:expr) => {
        $value as $ty
    };
}

/// Defines an enum field with a default variant.
///
/// # Syntax
/// ```rust
/// # use supren_settings::*;
/// # enum Active { High, Low }
/// let field = enum_default!(type = Active, default = Active::Low);
/// # assert!(matches!(field, Active::Low));
/// ```
///
/// # Arguments
/// - `type` - The enum type
/// - `default` - The default variant
///
/// # Expansion
/// At runtime, expands to the default variant.
#[macro_export]
macro_rules! enum_default {
    (type = $ty:ty, default = $default:expr) => {
        $default
    };
}

/// Defines a text field as a byte array with UTF-8 initialization.
///
/// # Syntax
/// ```rust
/// # use supren_settings::*;
/// let field = text_default!(type = [u8; 16], text = "Hello");
/// # assert_eq!(&field[..5], b"Hello");
/// # assert_eq!(&field[5..], &[0u8; 11]);
/// ```
///
/// # Arguments
/// - `type` - Byte array type `[u8; N]`
/// - `text` - UTF-8 string literal (truncated or padded to fit)
///
/// # Expansion
/// At runtime, expands to a const expression that creates the byte array.
#[macro_export]
macro_rules! text_default {
    (type = [$ty:ty; $len:expr], text = $text:expr) => {{
        let mut arr = [0 as $ty; $len];
        let bytes = $text.as_bytes();
        let len = bytes.len().min($len);
        arr[..len].copy_from_slice(&bytes[..len]);
        arr
    }};
}

/// Defines a primitive array with uniform default and constraints.
///
/// # Syntax
/// ```rust
/// # use supren_settings::*;
/// let field = array_default!(type = f32, count = 8, default = 0.0, min = -1.0, max = 1.0);
/// # assert_eq!(field.len(), 8);
/// # assert!(field.iter().all(|&x| x == 0.0));
/// ```
///
/// # Arguments
/// - `type` - Element type (primitive only)
/// - `count` - Array length
/// - `default` - Default value for all elements
/// - `min` - Minimum value for all elements
/// - `max` - Maximum value for all elements
///
/// # Expansion
/// At runtime, expands to an array filled with the default value.
#[macro_export]
macro_rules! array_default {
    (type = $ty:ty, count = $count:expr, default = $default:expr, min = $min:expr, max = $max:expr) => {
        [$default as $ty; $count]
    };
}

/// Defines a nested struct field using the nested type's defaults.
///
/// # Syntax
/// ```rust,ignore
/// let field = nested!(RadioIOConfig);
/// ```
///
/// # Arguments
/// - Type name (must have `const_default()` method)
///
/// # Expansion
/// At runtime, expands to `Type::const_default()`.
#[macro_export]
macro_rules! nested {
    ($ty:ty) => {
        <$ty>::const_default()
    };
}

/// Defines an array of nested structs.
///
/// # Syntax
/// ```rust,ignore
/// let field = array_nested!(type = TwoPosSwitchConfig, count = 4);
/// ```
///
/// # Arguments
/// - `type` - Element type (must have `const_default()` method)
/// - `count` - Array length
///
/// # Expansion
/// At runtime, expands to an array filled with `Type::const_default()`.
#[macro_export]
macro_rules! array_nested {
    (type = $ty:ty, count = $count:expr) => {
        [<$ty>::const_default(); $count]
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constraint_u8() {
        let value = constraint!(type = u8, default = 50, min = 0, max = 100);
        assert_eq!(value, 50u8);
    }

    #[test]
    fn test_constraint_u16() {
        let value = constraint!(type = u16, default = 1000, min = 0, max = 5000);
        assert_eq!(value, 1000u16);
    }

    #[test]
    fn test_constraint_u32() {
        let value = constraint!(type = u32, default = 100000, min = 0, max = 1000000);
        assert_eq!(value, 100000u32);
    }

    #[test]
    fn test_constraint_i8() {
        let value = constraint!(type = i8, default = -10, min = -50, max = 50);
        assert_eq!(value, -10i8);
    }

    #[test]
    fn test_constraint_f32() {
        let value = constraint!(type = f32, default = 2.5, min = 0.0, max = 10.0);
        assert_eq!(value, 2.5f32);
    }

    #[test]
    fn test_constraint_f64() {
        let value = constraint!(type = f64, default = 3.14159, min = 0.0, max = 10.0);
        assert_eq!(value, 3.14159f64);
    }

    #[test]
    fn test_constraint_const_expr() {
        const MAX: u8 = 100;
        const DEFAULT: u8 = 25;
        let value = constraint!(type = u8, default = DEFAULT, min = 0, max = MAX);
        assert_eq!(value, 25u8);
    }

    #[test]
    fn test_constraint_arithmetic_expr() {
        const NUM_PROFILES: u8 = 64;
        let value = constraint!(type = u8, default = 0, min = 0, max = NUM_PROFILES - 1);
        assert_eq!(value, 0u8);
    }

    #[test]
    fn test_read_only_const() {
        const VERSION: u16 = 1;
        let value = read_only!(type = u16, value = VERSION);
        assert_eq!(value, 1u16);
    }

    #[test]
    fn test_read_only_literal() {
        let value = read_only!(type = u16, value = 42);
        assert_eq!(value, 42u16);
    }

    #[test]
    fn test_read_only_expr() {
        let value = read_only!(type = u32, value = 100 * 1024);
        assert_eq!(value, 102400u32);
    }

    #[test]
    fn test_enum_default() {
        #[derive(Debug, PartialEq)]
        enum Active {
            High,
            Low,
        }
        let value = enum_default!(type = Active, default = Active::Low);
        assert_eq!(value, Active::Low);
    }

    #[test]
    fn test_text_default_empty() {
        let name = text_default!(type = [u8; 16], text = "");
        assert_eq!(name, [0u8; 16]);
    }

    #[test]
    fn test_text_default_hello() {
        let name = text_default!(type = [u8; 8], text = "Hello");
        assert_eq!(&name[..5], b"Hello");
        assert_eq!(&name[5..], &[0u8; 3]);
    }

    #[test]
    fn test_text_default_exact_fit() {
        let name = text_default!(type = [u8; 5], text = "Hello");
        assert_eq!(&name, b"Hello");
    }

    #[test]
    fn test_text_default_truncate() {
        let name = text_default!(type = [u8; 4], text = "LongText");
        assert_eq!(&name, b"Long");
    }

    #[test]
    fn test_text_default_unicode() {
        let name = text_default!(type = [u8; 8], text = "Hi👋");
        // "Hi" = 2 bytes, 👋 = 4 bytes in UTF-8
        assert_eq!(&name[..6], "Hi👋".as_bytes());
        assert_eq!(&name[6..], &[0u8; 2]);
    }

    #[test]
    fn test_array_default_f32() {
        let coeffs = array_default!(type = f32, count = 8, default = 0.0, min = -1.0, max = 1.0);
        assert_eq!(coeffs.len(), 8);
        assert!(coeffs.iter().all(|&x| x == 0.0));
    }

    #[test]
    fn test_array_default_u8() {
        let values = array_default!(type = u8, count = 4, default = 255, min = 0, max = 255);
        assert_eq!(values, [255u8; 4]);
    }

    #[test]
    fn test_array_default_i32() {
        let values = array_default!(type = i32, count = 3, default = -100, min = -1000, max = 1000);
        assert_eq!(values, [-100i32; 3]);
    }

    #[test]
    fn test_array_default_const_expr() {
        const DEFAULT_COEFF: f32 = 1.0;
        let values =
            array_default!(type = f32, count = 5, default = DEFAULT_COEFF, min = 0.0, max = 10.0);
        assert!(values.iter().all(|&x| x == 1.0));
    }

    #[test]
    fn test_nested_with_simple_struct() {
        struct SimpleConfig {
            value: u8,
        }

        impl SimpleConfig {
            const fn const_default() -> Self {
                Self { value: 42 }
            }
        }

        let config = nested!(SimpleConfig);
        assert_eq!(config.value, 42);
    }

    #[test]
    fn test_array_nested_with_simple_struct() {
        #[derive(Debug, PartialEq, Copy, Clone)]
        struct SimpleConfig {
            value: u8,
        }

        impl SimpleConfig {
            const fn const_default() -> Self {
                Self { value: 10 }
            }
        }

        let configs = array_nested!(type = SimpleConfig, count = 3);
        assert_eq!(configs.len(), 3);
        assert!(configs.iter().all(|c| c.value == 10));
    }

    #[test]
    fn test_multiple_macros_together() {
        const VERSION: u16 = 1;
        const NUM_PROFILES: u8 = 64;

        let version = read_only!(type = u16, value = VERSION);
        let active_profile = constraint!(type = u8, default = 0, min = 0, max = NUM_PROFILES - 1);
        let volume = constraint!(type = u8, default = 25, min = 0, max = 100);
        let name = text_default!(type = [u8; 16], text = "Default");

        assert_eq!(version, 1);
        assert_eq!(active_profile, 0);
        assert_eq!(volume, 25);
        assert_eq!(&name[..7], b"Default");
    }
}
