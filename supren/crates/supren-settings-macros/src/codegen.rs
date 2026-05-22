/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Code generation helpers for proc macros.

use proc_macro2::TokenStream;
use quote::quote;

/// Generates common derives for settings structs.
///
/// All settings structs need these derives for serialization, protocol, etc.
/// Currently unused by v2 (generates derives inline) but kept for reference.
#[allow(dead_code)]
pub fn generate_common_derives() -> TokenStream {
    quote! {
        #[derive(
            serde::Serialize,
            serde::Deserialize,
            Debug,
            Clone,
            postcard::experimental::max_size::MaxSize,
            supren_protocol::Protocol
        )]
        #[repr(C)]
    }
}

/// Generates a storage entity implementation.
///
/// # Arguments
/// - `type_name` - The type implementing StorageEntity
/// - `storage_key` - The base storage key
/// - `is_instanced` - Whether this is an instanced type
/// - `instance_count` - Number of instances (0 if not instanced)
pub fn generate_storage_entity_impl(
    type_name: &syn::Type,
    storage_key: u16,
    is_instanced: bool,
    instance_count: usize,
) -> TokenStream {
    if is_instanced {
        quote! {
            impl supren_protocol::storage::StorageEntity for #type_name {
                const STORAGE_KEY: u16 = #storage_key;
                const IS_INSTANCED: bool = true;
                const INSTANCE_COUNT: usize = #instance_count;
            }
        }
    } else {
        quote! {
            impl supren_protocol::storage::StorageEntity for #type_name {
                const STORAGE_KEY: u16 = #storage_key;
                const IS_INSTANCED: bool = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quote::quote;
    use syn::parse_quote;

    #[test]
    fn test_generate_storage_entity_non_instanced() {
        let type_name: syn::Type = parse_quote!(GlobalSettings);
        let tokens = generate_storage_entity_impl(&type_name, 1, false, 0);

        let output = tokens.to_string();

        // Check that all required parts are present
        assert!(
            output.contains("impl supren_protocol :: storage :: StorageEntity for GlobalSettings")
        );
        assert!(output.contains("const STORAGE_KEY : u16 = 1"));
        assert!(output.contains("const IS_INSTANCED : bool = false"));
    }

    #[test]
    fn test_generate_storage_entity_instanced() {
        let type_name: syn::Type = parse_quote!(Profile);
        let tokens = generate_storage_entity_impl(&type_name, 2, true, 64);

        let output = tokens.to_string();

        // Check that all required parts are present
        assert!(output.contains("impl supren_protocol :: storage :: StorageEntity for Profile"));
        assert!(output.contains("const STORAGE_KEY : u16 = 2"));
        assert!(output.contains("const IS_INSTANCED : bool = true"));
        assert!(output.contains("const INSTANCE_COUNT : usize = 64"));
    }
}
