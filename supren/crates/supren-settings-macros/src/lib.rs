/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Proc macro infrastructure for settings definition.
//!
//! The single `define_settings!` macro generates struct definitions,
//! `const_default()`, `validate()`, `set_<field>()` setters,
//! `ProtocolSettings` impls, `StorageEntity` impls, `AppCache`, and
//! protocol dispatch functions — all from one declarative block.

use proc_macro::TokenStream;

mod define_settings;

/// `define_settings!` — unified settings/protocol/storage definition macro.
///
/// Defines one or more settings structs and a registry in a single invocation.
/// Automatically generates: struct definitions, `const_default()`, `validate()`,
/// `set_<field>()` setters, `ProtocolSettings` impls with correct descriptors,
/// `StorageEntity` impls, `AppCache` struct, and protocol dispatch functions.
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
///         io_config: RadioIOConfig,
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
