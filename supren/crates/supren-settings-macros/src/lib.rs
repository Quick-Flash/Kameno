/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! # Supren Settings Macros
//!
//! Proc macro infrastructure for settings definition with automatic:
//! - Type-safe constraint validation
//! - Auto-generated validated setter methods
//! - Protocol metadata integration (constraints → protocol descriptors)
//! - Storage key management
//! - Cache generation
//! - Default value initialization
//!
//! ## Key Feature: Single Source of Truth
//!
//! Define constraints **once**, and they automatically propagate to:
//! 1. Runtime validation (via `validate()`)
//! 2. Setter validation (via `set_<field>()`)
//! 3. Protocol descriptors (via auto-generated `#[protocol(min = X, max = Y)]`)
//!
//! ## Proc Macros
//!
//! ### `protocol_defaults!` - Settings Definition with Inline Constraints
//!
//! Defines settings structs with inline constraint syntax. Automatically generates:
//! - Struct with `#[protocol(min = X, max = Y)]` attributes for Protocol derive
//! - `const_default()` - Const constructor with default values
//! - `validate()` - Clamps all fields to their constraint ranges
//! - `set_<field>()` - Validated setters for each constraint field
//! - `Default` trait implementation
//!
//! ### `#[protocol_settings]` - Storage Integration
//!
//! Auto-assigns storage keys and generates `StorageEntity` implementations.
//!
//! ## Declarative Constraint Macros
//!
//! The actual constraint macros (constraint!, readOnly!, etc.) are provided by
//! the `supren-settings` crate since proc-macro crates cannot export macro_rules!

use proc_macro::TokenStream;
use quote::quote;
use syn::{DeriveInput, parse_macro_input};

mod codegen;
mod protocol_defaults_v2;
mod validation;

/// Helper to parse keywords that we use as identifiers in macro arguments.
/// Rust keywords like 'type' need special handling.
fn parse_keyword_as_ident(input: syn::parse::ParseStream, expected: &str) -> syn::Result<()> {
    let lookahead = input.lookahead1();

    // Try parsing as identifier first
    if lookahead.peek(syn::Ident) {
        let ident: syn::Ident = input.parse()?;
        if ident == expected {
            return Ok(());
        }
        return Err(syn::Error::new(
            ident.span(),
            format!("expected `{}`", expected),
        ));
    }

    // Check if it's the 'type' keyword
    if expected == "type" && lookahead.peek(syn::Token![type]) {
        input.parse::<syn::Token![type]>()?;
        return Ok(());
    }

    Err(lookahead.error())
}

/// `protocol_defaults!` function-like macro for defining settings with inline constraints.
///
/// # What It Generates
///
/// For every struct, automatically generates:
/// - Struct definition with all necessary derives (Serialize, Deserialize, Protocol, etc.)
/// - `const_default()` - Const constructor with default values
/// - `validate()` - Method that clamps all constraint fields to their ranges
/// - `set_<field>()` - Validated setter for each constraint field  
/// - `Default` trait implementation
///
/// # Syntax
///
/// ```rust,ignore
/// protocol_defaults! {
///     pub struct Settings {
///         // Numeric constraints with automatic validation
///         volume: constraint!(type = u8, default = 50, min = 0, max = 100),
///         
///         // Read-only fields (no setter generated)
///         version: readOnly!(type = u16, value = VERSION),
///         
///         // Enum defaults
///         mode: enumDefault!(type = Mode, default = Mode::Normal),
///         
///         // Text fields
///         name: textDefault!(type = [u8; 16], text = "Default"),
///         
///         // Nested struct initialization
///         input: InputConfig {
///             pin: constraint!(type = u8, default = 5, min = 0, max = 31),
///         },
///     }
/// }
/// ```
///
/// # Generated API
///
/// ```rust,ignore
/// // Construction
/// let settings = Settings::const_default();
/// let settings = Settings::default();
///
/// // Validated setters (auto-generated for constraint fields)
/// settings.set_volume(200);  // Automatically clamped to 100
/// settings.set_volume(50);   // Accepted as-is
///
/// // Batch validation
/// let validated = settings.validate();  // Clamps all fields
/// ```
#[proc_macro]
pub fn protocol_defaults(input: TokenStream) -> TokenStream {
    protocol_defaults_v2::protocol_defaults_impl(input.into()).into()
}

/// `#[protocol_settings]` attribute macro.
///
/// Auto-assigns storage keys and generates storage integration code.
///
/// # Usage
/// ```ignore
/// #[protocol_settings]
/// struct Settings {
///     #[protocol(instances = 1)]
///     global: GlobalSettings,
///     
///     #[protocol(instances = 64)]
///     profiles: Profile,
/// }
/// ```
#[proc_macro_attribute]
pub fn protocol_settings(_attr: TokenStream, item: TokenStream) -> TokenStream {
    let input = parse_macro_input!(item as DeriveInput);

    let struct_name = &input.ident;

    // Parse fields with #[protocol(instances = N)]
    let fields = match &input.data {
        syn::Data::Struct(data) => &data.fields,
        _ => {
            return syn::Error::new_spanned(
                &input,
                "#[protocol_settings] can only be used on structs",
            )
            .to_compile_error()
            .into();
        }
    };

    let mut storage_key = 1u16;
    let mut storage_impls = Vec::new();
    let mut cache_fields = Vec::new();

    for field in fields {
        let field_name = field.ident.as_ref().expect("Named fields required");
        let field_type = &field.ty;

        // Parse #[protocol(instances = N)] attribute
        let instances = parse_protocol_attribute(field);

        match instances {
            Ok(Some(n)) if n == 1 => {
                // Non-instanced entity
                storage_impls.push(codegen::generate_storage_entity_impl(
                    field_type,
                    storage_key,
                    false,
                    0,
                ));

                // Add to cache
                cache_fields.push(quote! {
                    pub #field_name: #field_type
                });

                storage_key += 1;
            }
            Ok(Some(n)) if n > 1 => {
                // Instanced entity
                storage_impls.push(codegen::generate_storage_entity_impl(
                    field_type,
                    storage_key,
                    true,
                    n,
                ));

                // Cache only the "active" instance
                let active_name =
                    syn::Ident::new(&format!("active_{}", field_name), field_name.span());
                cache_fields.push(quote! {
                    pub #active_name: #field_type
                });

                storage_key += n as u16;
            }
            Ok(Some(0)) => {
                return syn::Error::new_spanned(field, "instances must be > 0")
                    .to_compile_error()
                    .into();
            }
            Ok(None) => {
                return syn::Error::new_spanned(
                    field,
                    "Missing #[protocol(instances = N)] attribute",
                )
                .to_compile_error()
                .into();
            }
            Err(e) => {
                return e.to_compile_error().into();
            }
            _ => unreachable!(),
        }
    }

    // Generate Default impl for AppCache
    let mut default_fields = Vec::new();
    for field in fields {
        let field_name = field.ident.as_ref().expect("Named fields required");
        let field_type = &field.ty;

        let instances = parse_protocol_attribute(field).unwrap_or(Some(1));

        if let Some(n) = instances {
            if n == 1 {
                // Non-instanced: use same field name
                default_fields.push(quote! {
                    #field_name: #field_type::const_default()
                });
            } else {
                // Instanced: use "active_" prefix
                let active_name =
                    syn::Ident::new(&format!("active_{}", field_name), field_name.span());
                default_fields.push(quote! {
                    #active_name: #field_type::const_default()
                });
            }
        }
    }

    // Generate output
    let output = quote! {
        // The container struct (mostly for type grouping)
        pub struct #struct_name;

        // StorageEntity implementations
        #(#storage_impls)*

        // Cache structure
        pub struct AppCache {
            #(#cache_fields),*
        }

        // Implementation for AppCache
        impl AppCache {
            /// Create a new AppCache with default values for all fields.
            pub fn const_default() -> Self {
                Self {
                    #(#default_fields),*
                }
            }
        }

        // Default implementation for AppCache
        impl Default for AppCache {
            fn default() -> Self {
                Self::const_default()
            }
        }
    };

    output.into()
}

/// Parse the #[protocol(instances = N)] attribute from a field.
fn parse_protocol_attribute(field: &syn::Field) -> syn::Result<Option<usize>> {
    for attr in &field.attrs {
        if attr.path().is_ident("protocol") {
            // Parse the attribute content
            return attr.parse_args_with(|input: syn::parse::ParseStream| {
                parse_keyword_as_ident(input, "instances")?;
                input.parse::<syn::Token![=]>()?;
                let lit: syn::LitInt = input.parse()?;
                Ok(Some(lit.base10_parse()?))
            });
        }
    }
    Ok(None)
}
