/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::{
    Attribute, DeriveInput, Type,
};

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

struct FieldAttrs {
    readonly: bool,
    range_min: Option<i64>,
    range_max: Option<i64>,
    enum_type: Option<String>,
    replicated: Option<usize>,
    validator: Option<String>,
}

impl FieldAttrs {
    fn parse(attrs: &[Attribute]) -> Self {
        let mut readonly = false;
        let mut range_min = None;
        let mut range_max = None;
        let mut enum_type = None;
        let mut replicated = None;
        let mut validator = None;

        for attr in attrs {
            if !attr.path().is_ident("protocol") {
                continue;
            }

            let _ = attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("readonly") {
                    readonly = true;
                } else if meta.path.is_ident("min") {
                    let value: syn::LitInt = meta.value()?.parse()?;
                    range_min = value.base10_parse().ok();
                } else if meta.path.is_ident("max") {
                    let value: syn::LitInt = meta.value()?.parse()?;
                    range_max = value.base10_parse().ok();
                } else if meta.path.is_ident("enum_type") {
                    let value: syn::LitStr = meta.value()?.parse()?;
                    enum_type = Some(value.value());
                } else if meta.path.is_ident("replicated") {
                    let value: syn::LitInt = meta.value()?.parse()?;
                    replicated = value.base10_parse().ok();
                } else if meta.path.is_ident("validator") {
                    let value: syn::LitStr = meta.value()?.parse()?;
                    validator = Some(value.value());
                }
                Ok(())
            });
        }

        Self {
            readonly,
            range_min,
            range_max,
            enum_type,
            replicated,
            validator,
        }
    }
}

#[derive(Debug, Clone)]
enum FieldKind {
    U8,
    U16,
    U32,
    U64,
    I8,
    I16,
    I32,
    I64,
    F32,
    F64,
    Bool,
    Enum, // Enum type (name stored in field attributes)
    Bytes(usize),
}

fn derive_protocol_struct(input: &DeriveInput, data: &syn::DataStruct) -> TokenStream {
    let name = &input.ident;
    let attrs = ProtocolAttrs::parse(&input.attrs);

    // Use compact descriptors for settings, legacy for telemetry/other types
    let kind_str = attrs.kind.as_deref().unwrap_or("setting");
    
    if kind_str == "setting" {
        // Always use compact descriptor generation for settings
        return generate_compact_descriptors_simple(name, data).into();
    }
    
    // Fall back to legacy for telemetry and other types
    // Note: This will cause a compile error since legacy code was removed
    // For now, only settings are supported with compact descriptors
    syn::Error::new_spanned(
        name,
        "Only settings are supported. Use #[protocol(kind = \"setting\")] or omit kind (defaults to setting)",
    )
    .to_compile_error()
    .into()
}

fn derive_protocol_enum(input: &DeriveInput, data: &syn::DataEnum) -> TokenStream {
    let name = &input.ident;

    // Check if enum has #[repr(u8)] or similar
    let has_repr = input.attrs.iter().any(|attr| attr.path().is_ident("repr"));

    if !has_repr {
        return syn::Error::new_spanned(
            name,
            "Protocol enums must have #[repr(u8)] or similar integer representation",
        )
        .to_compile_error()
        .into();
    }

    // Extract variants with their discriminant values
    let mut variants = Vec::new();
    let mut next_discriminant = 0u8;

    for variant in &data.variants {
        let variant_name = &variant.ident;
        let variant_name_str = variant_name.to_string();

        // Check if this variant should be hidden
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

        // Get the discriminant value
        let discriminant = if let Some((_, expr)) = &variant.discriminant {
            // Explicit discriminant like `Foo = 5`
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

    let expanded = quote! {
        impl #name {
            /// Protocol enum variants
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

    TokenStream::from(expanded)
}

// ============================================================================
// Compact Descriptor Generation
// ============================================================================

/// Check if a type is a nested struct (not a primitive)
fn is_nested_struct(ty: &Type) -> bool {
    if let Type::Path(type_path) = ty {
        let last_segment = type_path.path.segments.last().unwrap();
        let ident = &last_segment.ident;
        let name = ident.to_string();
        
        // Not a primitive type
        !matches!(name.as_str(), 
            "u8" | "u16" | "u32" | "u64" | 
            "i8" | "i16" | "i32" | "i64" | 
            "f32" | "f64" | "bool")
    } else {
        false
    }
}

/// Parse field type into FieldKind
fn parse_field_type_simple(ty: &Type) -> Option<FieldKind> {
    // Check for array types [T; N]
    if let Type::Array(arr) = ty {
        // Check if it's [u8; N] (byte array)
        if let Type::Path(elem_type_path) = &*arr.elem {
            if let Some(segment) = elem_type_path.path.segments.last() {
                if segment.ident == "u8" {
                    // Extract array length
                    if let syn::Expr::Lit(expr_lit) = &arr.len {
                        if let syn::Lit::Int(lit_int) = &expr_lit.lit {
                            if let Ok(len) = lit_int.base10_parse::<usize>() {
                                return Some(FieldKind::Bytes(len));
                            }
                        }
                    }
                }
            }
        }
        return None;
    }
    
    if let Type::Path(type_path) = ty {
        let last_segment = type_path.path.segments.last()?;
        let ident = &last_segment.ident;
        
        Some(match ident.to_string().as_str() {
            "u8" => FieldKind::U8,
            "u16" => FieldKind::U16,
            "u32" => FieldKind::U32,
            "u64" => FieldKind::U64,
            "i8" => FieldKind::I8,
            "i16" => FieldKind::I16,
            "i32" => FieldKind::I32,
            "i64" => FieldKind::I64,
            "f32" => FieldKind::F32,
            "f64" => FieldKind::F64,
            "bool" => FieldKind::Bool,
            _ => return None,
        })
    } else {
        None
    }
}

/// Generate compact descriptors with nested struct support
fn generate_compact_descriptors_simple(
    struct_name: &syn::Ident,
    data: &syn::DataStruct,
) -> proc_macro2::TokenStream {
    let mut descriptor_defs = Vec::new();
    let mut group_defs = Vec::new();
    let mut next_group_id = 0u8;
    
    // Collect all unique validators and assign IDs
    let mut validators = std::collections::HashMap::new();
    let mut next_validator_id = 1u8; // 0 = no validator
    
    if let syn::Fields::Named(fields) = &data.fields {
        for field in &fields.named {
            let field_attrs = FieldAttrs::parse(&field.attrs);
            if let Some(ref validator_name) = field_attrs.validator {
                if !validators.contains_key(validator_name) {
                    validators.insert(validator_name.clone(), next_validator_id);
                    next_validator_id += 1;
                }
            }
        }
    }
    
    // Root group (id 0)
    group_defs.push(quote! {
        supren_protocol::entity::GroupInfo {
            name: "",
            base_offset: 0,
            stride: 0,
            instance_count: 0,
            id: #next_group_id,
        }
    });
    next_group_id += 1;
    
    // Only handle named fields
    if let syn::Fields::Named(fields) = &data.fields {
        for field in &fields.named {
            let field_name = field.ident.as_ref().unwrap();
            let field_attrs = FieldAttrs::parse(&field.attrs);
            
            // Check if this is an array (potentially instanced or byte array)
            if let Type::Array(arr) = &field.ty {
                if field_attrs.replicated.is_some() {
                    // Instanced array group
                    let group_name = field_name.to_string();
                    let group_id = next_group_id;
                    next_group_id += 1;
                    let instance_count = field_attrs.replicated.unwrap() as u8;
                    
                    // Get element type
                    if let Type::Path(elem_type_path) = &*arr.elem {
                        let elem_type = &elem_type_path.path.segments.last().unwrap().ident;
                        
                        // Add group for instanced array
                        group_defs.push(quote! {
                            supren_protocol::entity::GroupInfo {
                                name: #group_name,
                                base_offset: memoffset::offset_of!(#struct_name, #field_name) as u16,
                                stride: core::mem::size_of::<#elem_type>() as u16,
                                instance_count: #instance_count,
                                id: #group_id,
                            }
                        });
                        
                        // TODO: Generate descriptors for element type fields
                    }
                } else if let Some(field_kind) = parse_field_type_simple(&field.ty) {
                    // Non-instanced byte array (e.g., [u8; 32])
                    // Generate descriptor for it
                    let name = field_name.to_string();
                    let type_bits: u8 = match &field_kind {
                        FieldKind::Bytes(_) => 12,
                        _ => 0,
                    };
                    
                    let readonly = if field_attrs.readonly { 0b00000010u8 } else { 0 };
                    let flags = (type_bits << 4) | readonly;
                    let constraints = generate_constraints_array(&field_kind, field_attrs.range_min, field_attrs.range_max);
                    
                    // Get validator ID
                    let validator_id = if let Some(ref validator_name) = field_attrs.validator {
                        *validators.get(validator_name).unwrap_or(&0)
                    } else {
                        0
                    };
                    
                    descriptor_defs.push(quote! {
                        supren_protocol::entity::SettingDescriptor {
                            name: #name,
                            group_id: 0,
                            flags: #flags,
                            validator_id: #validator_id,
                            field_offset: memoffset::offset_of!(#struct_name, #field_name) as u8,
                            constraints: #constraints,
                        }
                    });
                }
            }
            // Check if this is a nested struct
            else if is_nested_struct(&field.ty) {
                // Non-instanced nested group
                let group_name = field_name.to_string();
                let group_id = next_group_id;
                next_group_id += 1;
                
                // Add group for nested struct
                group_defs.push(quote! {
                        supren_protocol::entity::GroupInfo {
                            name: #group_name,
                            base_offset: memoffset::offset_of!(#struct_name, #field_name) as u16,
                            stride: 0,
                            instance_count: 0,
                            id: #group_id,
                        }
                    });
            } else if let Some(mut field_kind) = parse_field_type_simple(&field.ty) {
                // Check if enum_type attribute is present (override U8 -> Enum)
                if field_attrs.enum_type.is_some() {
                    if matches!(field_kind, FieldKind::U8) {
                        field_kind = FieldKind::Enum;
                    }
                }
                
                // Regular primitive field in root group
                let name = field_name.to_string();
                
                // Calculate type bits (upper 4 bits of flags)
                let type_bits: u8 = match &field_kind {
                    FieldKind::U8 => 0,
                    FieldKind::U16 => 1,
                    FieldKind::U32 => 2,
                    FieldKind::U64 => 3,
                    FieldKind::I8 => 4,
                    FieldKind::I16 => 5,
                    FieldKind::I32 => 6,
                    FieldKind::I64 => 7,
                    FieldKind::F32 => 8,
                    FieldKind::F64 => 9,
                    FieldKind::Bool => 10,
                    FieldKind::Enum => 11,
                    FieldKind::Bytes(_) => 12,
                };
                
                // Calculate flag bits (lower 4 bits)
                let has_min = if field_attrs.range_min.is_some() { 0b00000100u8 } else { 0 };
                let has_max = if field_attrs.range_max.is_some() { 0b00001000u8 } else { 0 };
                let readonly = if field_attrs.readonly { 0b00000010u8 } else { 0 };
                
                let flags = (type_bits << 4) | has_max | has_min | readonly;
                
                // Generate constraints array
                let constraints = generate_constraints_array(&field_kind, field_attrs.range_min, field_attrs.range_max);
                
                // Get validator ID
                let validator_id = if let Some(ref validator_name) = field_attrs.validator {
                    *validators.get(validator_name).unwrap_or(&0)
                } else {
                    0
                };
                
                descriptor_defs.push(quote! {
                    supren_protocol::entity::SettingDescriptor {
                        name: #name,
                        group_id: 0,  // Root group
                        flags: #flags,
                        validator_id: #validator_id,
                        field_offset: memoffset::offset_of!(#struct_name, #field_name) as u8,
                        constraints: #constraints,
                    }
                });
            }
        }
    }
    
    let descriptor_count = descriptor_defs.len();
    let group_count = group_defs.len();
    
    // Generate validator table
    // Sort validators by ID for consistent ordering
    let mut validator_vec: Vec<_> = validators.into_iter().collect();
    validator_vec.sort_by_key(|(_, id)| *id);
    
    let validator_count = validator_vec.len();
    let validator_fns: Vec<_> = validator_vec.iter().map(|(name, _)| {
        let fn_name = format_ident!("{}", name);
        quote! { #fn_name }
    }).collect();
    
    let validators_impl = if validator_count > 0 {
        quote! {
            fn validators() -> &'static [supren_protocol::entity::ValidatorFn] {
                static VALIDATORS: [supren_protocol::entity::ValidatorFn; #validator_count] = [
                    #(#validator_fns),*
                ];
                &VALIDATORS
            }
        }
    } else {
        quote! {
            fn validators() -> &'static [supren_protocol::entity::ValidatorFn] {
                &[]
            }
        }
    };
    
    quote! {
        impl supren_protocol::ProtocolSettings for #struct_name {
            const DESCRIPTOR_COUNT: usize = #descriptor_count;
            
            fn settings() -> &'static [supren_protocol::entity::SettingDescriptor] {
                static DESCRIPTORS: [supren_protocol::entity::SettingDescriptor; #descriptor_count] = [
                    #(#descriptor_defs),*
                ];
                &DESCRIPTORS
            }
            
            fn groups() -> &'static [supren_protocol::entity::GroupInfo] {
                static GROUPS: [supren_protocol::entity::GroupInfo; #group_count] = [
                    #(#group_defs),*
                ];
                &GROUPS
            }
            
            #validators_impl
        }
    }
}

/// Generate constraints array bytes for compact descriptor
fn generate_constraints_array(
    field_kind: &FieldKind,
    min: Option<i64>,
    max: Option<i64>,
) -> proc_macro2::TokenStream {
    let mut bytes = vec![0u8; 16];
    
    match field_kind {
        FieldKind::F32 => {
            if let Some(min_val) = min {
                let min_f32 = min_val as f32;
                let min_bytes = min_f32.to_le_bytes();
                bytes[0..4].copy_from_slice(&min_bytes);
            }
            if let Some(max_val) = max {
                let max_f32 = max_val as f32;
                let max_bytes = max_f32.to_le_bytes();
                bytes[4..8].copy_from_slice(&max_bytes);
            }
        }
        FieldKind::F64 => {
            if let Some(min_val) = min {
                let min_f64 = min_val as f64;
                let min_bytes = min_f64.to_le_bytes();
                bytes[0..8].copy_from_slice(&min_bytes);
            }
            if let Some(max_val) = max {
                let max_f64 = max_val as f64;
                let max_bytes = max_f64.to_le_bytes();
                bytes[8..16].copy_from_slice(&max_bytes);
            }
        }
        FieldKind::U8 | FieldKind::I8 => {
            if let Some(min_val) = min {
                bytes[0] = min_val as u8;
            }
            if let Some(max_val) = max {
                bytes[1] = max_val as u8;
            }
        }
        FieldKind::U16 | FieldKind::I16 => {
            if let Some(min_val) = min {
                let min_bytes = (min_val as u16).to_le_bytes();
                bytes[0..2].copy_from_slice(&min_bytes);
            }
            if let Some(max_val) = max {
                let max_bytes = (max_val as u16).to_le_bytes();
                bytes[2..4].copy_from_slice(&max_bytes);
            }
        }
        FieldKind::U32 | FieldKind::I32 => {
            if let Some(min_val) = min {
                let min_bytes = (min_val as u32).to_le_bytes();
                bytes[0..4].copy_from_slice(&min_bytes);
            }
            if let Some(max_val) = max {
                let max_bytes = (max_val as u32).to_le_bytes();
                bytes[4..8].copy_from_slice(&max_bytes);
            }
        }
        FieldKind::U64 | FieldKind::I64 => {
            if let Some(min_val) = min {
                let min_bytes = (min_val as u64).to_le_bytes();
                bytes[0..8].copy_from_slice(&min_bytes);
            }
            if let Some(max_val) = max {
                let max_bytes = (max_val as u64).to_le_bytes();
                bytes[8..16].copy_from_slice(&max_bytes);
            }
        }
        FieldKind::Enum => {
            // Enums are stored as u8, use same encoding
            if let Some(min_val) = min {
                bytes[0] = min_val as u8;
            }
            if let Some(max_val) = max {
                bytes[1] = max_val as u8;
            }
        }
        FieldKind::Bytes(len) => {
            // Store array length in first 2 bytes (little-endian)
            let len_bytes = (*len as u16).to_le_bytes();
            bytes[0..2].copy_from_slice(&len_bytes);
        }
        _ => {}
    }
    
    quote! { [#(#bytes),*] }
}
