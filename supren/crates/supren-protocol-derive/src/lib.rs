/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use proc_macro::TokenStream;
use quote::quote;
use syn::{Attribute, DeriveInput};

#[proc_macro_derive(Protocol, attributes(protocol))]
pub fn derive_protocol(input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as DeriveInput);

    match &input.data {
        syn::Data::Struct(data) => derive_protocol_struct(&input, data),
        syn::Data::Enum(data) => derive_protocol_enum(&input, data),
        syn::Data::Union(_) => {
            syn::Error::new_spanned(&input.ident, "Protocol cannot be derived for unions")
                .to_compile_error()
                .into()
        }
    }
}

struct ProtocolAttrs {
    kind: Option<String>,
}

impl ProtocolAttrs {
    fn parse(attrs: &[Attribute]) -> Self {
        let mut kind = None;

        for attr in attrs {
            if !attr.path().is_ident("protocol") {
                continue;
            }

            let _ = attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("kind") {
                    let value: syn::LitStr = meta.value()?.parse()?;
                    kind = Some(value.value());
                }
                Ok(())
            });
        }

        Self { kind }
    }
}

fn derive_protocol_struct(input: &DeriveInput, _data: &syn::DataStruct) -> TokenStream {
    let name = &input.ident;
    let attrs = ProtocolAttrs::parse(&input.attrs);

    // Structs defined via `define_settings!` get real descriptors from that macro.
    // Sub-structs that use #[derive(Protocol)] directly just get a stub impl so the
    // trait bound is satisfied; their descriptors aren't exposed to the protocol layer.
    let kind_str = attrs.kind.as_deref().unwrap_or("setting");
    if kind_str != "setting" {
        return syn::Error::new_spanned(
            name,
            "Only kind = \"setting\" is supported for Protocol derive on structs",
        )
        .to_compile_error()
        .into();
    }

    quote! {
        impl supren_protocol::ProtocolSettings for #name {
            const DESCRIPTOR_COUNT: usize = 0;
            fn settings() -> &'static [supren_protocol::entity::SettingDescriptor] { &[] }
            fn groups() -> &'static [supren_protocol::entity::GroupInfo] { &[] }
        }
    }
    .into()
}

fn derive_protocol_enum(input: &DeriveInput, data: &syn::DataEnum) -> TokenStream {
    let name = &input.ident;

    let has_repr = input.attrs.iter().any(|attr| attr.path().is_ident("repr"));
    if !has_repr {
        return syn::Error::new_spanned(
            name,
            "Protocol enums must have #[repr(u8)] or similar integer representation",
        )
        .to_compile_error()
        .into();
    }

    let mut variants = Vec::new();
    let mut next_discriminant = 0u8;

    for variant in &data.variants {
        let variant_name = &variant.ident;
        let variant_name_str = variant_name.to_string();

        let mut hidden = false;
        for attr in &variant.attrs {
            if attr.path().is_ident("protocol") {
                let _ = attr.parse_nested_meta(|meta| {
                    if meta.path.is_ident("hidden") {
                        hidden = true;
                    }
                    Ok(())
                });
            }
        }

        if hidden {
            continue;
        }

        let discriminant = if let Some((_, expr)) = &variant.discriminant {
            if let syn::Expr::Lit(expr_lit) = expr {
                if let syn::Lit::Int(lit_int) = &expr_lit.lit {
                    lit_int.base10_parse::<u8>().unwrap_or(next_discriminant)
                } else {
                    next_discriminant
                }
            } else {
                next_discriminant
            }
        } else {
            next_discriminant
        };

        variants.push((discriminant, variant_name_str));
        next_discriminant = discriminant.wrapping_add(1);
    }

    let variant_count = variants.len();
    let variant_values: Vec<_> = variants.iter().map(|(val, _)| val).collect();
    let variant_names: Vec<_> = variants.iter().map(|(_, name)| name).collect();

    quote! {
        impl #name {
            pub const PROTOCOL_VARIANTS: [supren_protocol::EnumVariant; #variant_count] = [
                #(
                    supren_protocol::EnumVariant {
                        value: #variant_values,
                        name: #variant_names,
                    }
                ),*
            ];
        }

        impl supren_protocol::ProtocolEnum for #name {
            fn variants() -> &'static [supren_protocol::EnumVariant] {
                &Self::PROTOCOL_VARIANTS
            }
        }
    }
    .into()
}
