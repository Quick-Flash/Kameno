/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use proc_macro2::TokenStream;
use quote::quote;
use syn::DeriveInput;

pub fn derive_protocol_impl(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let input = syn::parse_macro_input!(input as DeriveInput);

    match &input.data {
        syn::Data::Enum(data) => derive_protocol_enum(&input, data),
        syn::Data::Struct(_) | syn::Data::Union(_) => syn::Error::new_spanned(
            &input.ident,
            "#[derive(Protocol)] is only for enums (generates ProtocolEnum). \
             For struct settings, use define_settings! instead.",
        )
        .to_compile_error()
        .into(),
    }
}

fn derive_protocol_enum(input: &DeriveInput, data: &syn::DataEnum) -> proc_macro::TokenStream {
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

    let mut variants: Vec<(u8, String)> = Vec::new();
    let mut next_discriminant = 0u8;

    for variant in &data.variants {
        let variant_name_str = variant.ident.to_string();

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
    let variant_values: Vec<u8> = variants.iter().map(|(val, _)| *val).collect();
    let variant_names: Vec<&str> = variants.iter().map(|(_, n)| n.as_str()).collect();

    let ts: TokenStream = quote! {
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
    };
    ts.into()
}
