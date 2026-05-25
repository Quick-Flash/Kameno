/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Proc macro infrastructure for settings definition and protocol enums.
//!
//! `define_settings!` generates struct definitions, `const_default()`, `validate()`,
//! `set_<field>()` setters, `ProtocolSettings` impls, `StorageEntity` impls, `AppCache`,
//! and protocol dispatch functions — all from one declarative block.
//!
//! `#[derive(Protocol)]` generates `ProtocolEnum` for `#[repr(u8)]` enums used as
//! fields inside `define_settings!` structs.

use proc_macro::TokenStream;

mod define_settings;
mod protocol_derive;

/// `define_settings!` — unified settings/protocol/storage definition macro.
///
/// # Syntax
///
/// ```rust,ignore
/// define_settings! {
///     pub struct GlobalSettings {
///         #[readonly]
///         version: u16 = VERSION,
///         active_profile: u8 = 0 in 0..=63,
///         volume: u8 = 25 in 0..=100,
///         #[opaque]
///         io_config: RadioIOConfig = RadioIOConfig::default(),
///     }
///
///     pub struct Profile {
///         name: [u8; 16] = "",
///         gamma: f32 = 2.2 in 0.5..=5.0,
///     }
///
///     registry Settings {
///         global_settings: GlobalSettings,
///         profiles: Profile[64],
///     }
/// }
/// ```
#[proc_macro]
pub fn define_settings(input: TokenStream) -> TokenStream {
    define_settings::define_settings_impl(input.into()).into()
}

/// Derive `ProtocolEnum` for a `#[repr(u8)]` enum.
///
/// Use on enum types that appear as fields inside `define_settings!` structs.
/// Generates a `PROTOCOL_VARIANTS` const and a `ProtocolEnum` impl.
///
/// # Example
///
/// ```rust,ignore
/// #[derive(Copy, Clone, Debug, Serialize, Deserialize, MaxSize, Protocol)]
/// #[repr(u8)]
/// pub enum Mode { Off = 0, Low = 1, High = 2 }
/// ```
#[proc_macro_derive(Protocol, attributes(protocol))]
pub fn derive_protocol(input: TokenStream) -> TokenStream {
    protocol_derive::derive_protocol_impl(input)
}
