/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::{
    Attribute, Data, DeriveInput, Expr, ExprLit, Fields, Lit, Meta, Type, TypeArray, TypePath,
    parse_macro_input,
};

struct ProtocolAttrs {
    kind: Option<String>,
    replicate: Option<usize>,
}

impl ProtocolAttrs {
    fn parse(attrs: &[Attribute]) -> Self {
        let mut kind = None;
        let mut replicate = None;

        for attr in attrs {
            if !attr.path().is_ident("protocol") {
                continue;
            }

            let _ = attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("kind") {
                    let value: syn::LitStr = meta.value()?.parse()?;
                    kind = Some(value.value());
                } else if meta.path.is_ident("replicate") {
                    let value: syn::LitInt = meta.value()?.parse()?;
                    replicate = value.base10_parse().ok();
                }
                Ok(())
            });
        }

        Self { kind, replicate }
    }
}

struct FieldAttrs {
    readonly: bool,
    range_min: Option<i64>,
    range_max: Option<i64>,
    enum_type: Option<String>,
}

impl FieldAttrs {
    fn parse(attrs: &[Attribute]) -> Self {
        let mut readonly = false;
        let mut range_min = None;
        let mut range_max = None;
        let mut enum_type = None;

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
                }
                Ok(())
            });
        }

        Self {
            readonly,
            range_min,
            range_max,
            enum_type,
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
    Enum(String), // Type name of the enum
    Bytes(usize),
    Nested(String),
}

struct EntityInfo {
    id: u16,
    field_name: String,
    field_type: FieldKind,
    group_path: Vec<String>,
    readonly: bool,
    range_min: Option<i64>,
    range_max: Option<i64>,
    accessor: Vec<String>,
    instance: Option<u16>,
}

struct EntityBuilder {
    current_id: u16,
    entities: Vec<EntityInfo>,
}

impl EntityBuilder {
    fn new(base_id: u16) -> Self {
        Self {
            current_id: base_id,
            entities: Vec::new(),
        }
    }

    fn classify_type(ty: &Type) -> Option<FieldKind> {
        match ty {
            Type::Path(TypePath { path, .. }) => {
                let segment = path.segments.last()?;
                let ident = segment.ident.to_string();

                match ident.as_str() {
                    "u8" => Some(FieldKind::U8),
                    "u16" => Some(FieldKind::U16),
                    "u32" => Some(FieldKind::U32),
                    "u64" => Some(FieldKind::U64),
                    "i8" => Some(FieldKind::I8),
                    "i16" => Some(FieldKind::I16),
                    "i32" => Some(FieldKind::I32),
                    "i64" => Some(FieldKind::I64),
                    "f32" => Some(FieldKind::F32),
                    "f64" => Some(FieldKind::F64),
                    "bool" => Some(FieldKind::Bool),
                    _ => Some(FieldKind::Nested(ident)),
                }
            }
            Type::Array(TypeArray { elem, len, .. }) => {
                if let Type::Path(TypePath { path, .. }) = &**elem {
                    if path.segments.last()?.ident == "u8" {
                        if let syn::Expr::Lit(expr_lit) = len {
                            if let Lit::Int(lit_int) = &expr_lit.lit {
                                if let Ok(len) = lit_int.base10_parse::<usize>() {
                                    return Some(FieldKind::Bytes(len));
                                }
                            }
                        }
                    }
                }
                None
            }
            _ => None,
        }
    }

    fn is_primitive(kind: &FieldKind) -> bool {
        !matches!(kind, FieldKind::Nested(_))
    }

    fn traverse_fields(
        &mut self,
        fields: &Fields,
        group_path: &mut Vec<String>,
        accessor: &mut Vec<String>,
        instance: Option<u16>,
    ) {
        let named_fields = match fields {
            Fields::Named(fields) => &fields.named,
            _ => return,
        };

        for field in named_fields {
            let field_name = field.ident.as_ref().unwrap().to_string();
            let field_attrs = FieldAttrs::parse(&field.attrs);

            // Check if field is explicitly marked as an enum
            let kind = if let Some(enum_name) = &field_attrs.enum_type {
                Some(FieldKind::Enum(enum_name.clone()))
            } else {
                Self::classify_type(&field.ty)
            };

            if let Some(kind) = kind {
                if Self::is_primitive(&kind) {
                    accessor.push(field_name.clone());

                    self.entities.push(EntityInfo {
                        id: self.current_id,
                        field_name: field_name.clone(),
                        field_type: kind,
                        group_path: group_path.clone(),
                        readonly: field_attrs.readonly,
                        range_min: field_attrs.range_min,
                        range_max: field_attrs.range_max,
                        accessor: accessor.clone(),
                        instance,
                    });

                    self.current_id += 1;
                    accessor.pop();
                } else {
                    // Nested struct - traverse recursively
                    group_path.push(field_name.clone());
                    accessor.push(field_name.clone());

                    // Note: In a real implementation, we'd need type resolution
                    // For now, we mark it as nested and expect manual handling

                    accessor.pop();
                    group_path.pop();
                }
            }
        }
    }
}

fn generate_datatype_token(kind: &FieldKind) -> proc_macro2::TokenStream {
    match kind {
        FieldKind::U8 => quote! { supren_protocol::entity::DataType::U8 },
        FieldKind::U16 => quote! { supren_protocol::entity::DataType::U16 },
        FieldKind::U32 => quote! { supren_protocol::entity::DataType::U32 },
        FieldKind::U64 => quote! { supren_protocol::entity::DataType::U64 },
        FieldKind::I8 => quote! { supren_protocol::entity::DataType::I8 },
        FieldKind::I16 => quote! { supren_protocol::entity::DataType::I16 },
        FieldKind::I32 => quote! { supren_protocol::entity::DataType::I32 },
        FieldKind::I64 => quote! { supren_protocol::entity::DataType::I64 },
        FieldKind::F32 => quote! { supren_protocol::entity::DataType::F32 },
        FieldKind::F64 => quote! { supren_protocol::entity::DataType::F64 },
        FieldKind::Bool => quote! { supren_protocol::entity::DataType::Bool },
        FieldKind::Enum(_) => quote! { supren_protocol::entity::DataType::Enum },
        FieldKind::Bytes(_) => quote! { supren_protocol::entity::DataType::Bytes },
        FieldKind::Nested(_) => quote! { supren_protocol::entity::DataType::U8 },
    }
}

fn generate_entity_value(
    kind: &FieldKind,
    value_expr: proc_macro2::TokenStream,
) -> proc_macro2::TokenStream {
    match kind {
        FieldKind::U8 => quote! { supren_protocol::entity::EntityValue::U8(#value_expr) },
        FieldKind::U16 => quote! { supren_protocol::entity::EntityValue::U16(#value_expr) },
        FieldKind::U32 => quote! { supren_protocol::entity::EntityValue::U32(#value_expr) },
        FieldKind::U64 => quote! { supren_protocol::entity::EntityValue::U64(#value_expr) },
        FieldKind::I8 => quote! { supren_protocol::entity::EntityValue::I8(#value_expr) },
        FieldKind::I16 => quote! { supren_protocol::entity::EntityValue::I16(#value_expr) },
        FieldKind::I32 => quote! { supren_protocol::entity::EntityValue::I32(#value_expr) },
        FieldKind::I64 => quote! { supren_protocol::entity::EntityValue::I64(#value_expr) },
        FieldKind::F32 => quote! { supren_protocol::entity::EntityValue::F32(#value_expr) },
        FieldKind::F64 => quote! { supren_protocol::entity::EntityValue::F64(#value_expr) },
        FieldKind::Bool => quote! { supren_protocol::entity::EntityValue::Bool(#value_expr) },
        FieldKind::Enum(_) => quote! { supren_protocol::entity::EntityValue::Enum(#value_expr) },
        FieldKind::Bytes(_) => quote! { supren_protocol::entity::EntityValue::Bytes(#value_expr) },
        FieldKind::Nested(_) => quote! { supren_protocol::entity::EntityValue::U8(0) },
    }
}

#[proc_macro_derive(Protocol, attributes(protocol))]
pub fn derive_protocol(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);

    match &input.data {
        Data::Struct(data) => derive_protocol_struct(&input, data),
        Data::Enum(data) => derive_protocol_enum(&input, data),
        _ => TokenStream::new(),
    }
}

fn derive_protocol_struct(input: &DeriveInput, data: &syn::DataStruct) -> TokenStream {
    let name = &input.ident;
    let attrs = ProtocolAttrs::parse(&input.attrs);

    // Start IDs at 1 (sequential across all fields)
    let base_id = 1u16;

    let replicate = attrs.replicate.unwrap_or(1);
    let kind_str = attrs.kind.unwrap_or_else(|| "setting".to_string());

    let entity_kind = match kind_str.as_str() {
        "telemetry" => quote! { supren_protocol::entity::EntityKind::Telemetry },
        "input" => quote! { supren_protocol::entity::EntityKind::Input },
        _ => quote! { supren_protocol::entity::EntityKind::Setting },
    };

    let mut all_entities = Vec::new();

    for instance in 0..replicate {
        let mut builder = EntityBuilder::new(base_id + (instance as u16 * 1000));
        let mut group_path = Vec::new();
        let mut accessor = Vec::new();

        let instance_opt = if replicate > 1 {
            Some(instance as u16)
        } else {
            None
        };

        builder.traverse_fields(&data.fields, &mut group_path, &mut accessor, instance_opt);
        all_entities.extend(builder.entities);
    }

    // Generate type-specific descriptors based on entity kind
    let trait_name = match kind_str.as_str() {
        "telemetry" => format_ident!("ProtocolTelemetry"),
        "input" => format_ident!("ProtocolCommands"),
        _ => format_ident!("ProtocolSettings"),
    };

    let method_name = match kind_str.as_str() {
        "telemetry" => format_ident!("telemetry"),
        "input" => format_ident!("commands"),
        _ => format_ident!("settings"),
    };

    let descriptor_type = match kind_str.as_str() {
        "telemetry" => format_ident!("TelemetryDescriptor"),
        "input" => format_ident!("CommandDescriptor"),
        _ => format_ident!("SettingDescriptor"),
    };

    let entity_descriptors: Vec<_> = all_entities
        .iter()
        .map(|entity| {
            let id = entity.id;
            let field_name = &entity.field_name;
            let group = entity.group_path.join(".");
            let instance = entity
                .instance
                .map(|v| quote! { Some(#v) })
                .unwrap_or(quote! { None });

            // Build accessor path
            let accessor_tokens: Vec<_> = entity
                .accessor
                .iter()
                .map(|s| format_ident!("{}", s))
                .collect();

            let info = quote! {
                supren_protocol::entity::EntityInfo {
                    id: #id,
                    name: #field_name,
                    group: #group,
                }
            };

            // Generate type-specific descriptor
            match &entity.field_type {
                FieldKind::U8 => {
                    let min = entity
                        .range_min
                        .map(|v| quote! { Some(#v as u8) })
                        .unwrap_or(quote! { None });
                    let max = entity
                        .range_max
                        .map(|v| quote! { Some(#v as u8) })
                        .unwrap_or(quote! { None });
                    if kind_str == "telemetry" {
                        quote! {
                            supren_protocol::TelemetryDescriptor::U8 {
                                info: #info,
                                getter: || { 0 } // TODO: Generate actual getter
                            }
                        }
                    } else {
                        quote! {
                            supren_protocol::SettingDescriptor::U8 {
                                info: #info,
                                min: #min,
                                max: #max,
                                default: 0, // TODO: Get from struct
                                getter: || { 0 }, // TODO: Generate actual getter
                                setter: |_v| { Ok(()) }, // TODO: Generate actual setter
                                instance: #instance,
                            }
                        }
                    }
                }
                FieldKind::U16 => {
                    let min = entity
                        .range_min
                        .map(|v| quote! { Some(#v as u16) })
                        .unwrap_or(quote! { None });
                    let max = entity
                        .range_max
                        .map(|v| quote! { Some(#v as u16) })
                        .unwrap_or(quote! { None });
                    if kind_str == "telemetry" {
                        quote! {
                            supren_protocol::TelemetryDescriptor::U16 {
                                info: #info,
                                getter: || { 0 }
                            }
                        }
                    } else {
                        quote! {
                            supren_protocol::SettingDescriptor::U16 {
                                info: #info,
                                min: #min,
                                max: #max,
                                default: 0,
                                getter: || { 0 },
                                setter: |_v| { Ok(()) },
                                instance: #instance,
                            }
                        }
                    }
                }
                FieldKind::U32 => {
                    let min = entity
                        .range_min
                        .map(|v| quote! { Some(#v as u32) })
                        .unwrap_or(quote! { None });
                    let max = entity
                        .range_max
                        .map(|v| quote! { Some(#v as u32) })
                        .unwrap_or(quote! { None });
                    if kind_str == "telemetry" {
                        quote! {
                            supren_protocol::TelemetryDescriptor::U32 {
                                info: #info,
                                getter: || { 0 }
                            }
                        }
                    } else {
                        quote! {
                            supren_protocol::SettingDescriptor::U32 {
                                info: #info,
                                min: #min,
                                max: #max,
                                default: 0,
                                getter: || { 0 },
                                setter: |_v| { Ok(()) },
                                instance: #instance,
                            }
                        }
                    }
                }
                FieldKind::U64 => {
                    let min = entity
                        .range_min
                        .map(|v| quote! { Some(#v as u64) })
                        .unwrap_or(quote! { None });
                    let max = entity
                        .range_max
                        .map(|v| quote! { Some(#v as u64) })
                        .unwrap_or(quote! { None });
                    if kind_str == "telemetry" {
                        quote! {
                            supren_protocol::TelemetryDescriptor::U64 {
                                info: #info,
                                getter: || { 0 }
                            }
                        }
                    } else {
                        quote! {
                            supren_protocol::SettingDescriptor::U64 {
                                info: #info,
                                min: #min,
                                max: #max,
                                default: 0,
                                getter: || { 0 },
                                setter: |_v| { Ok(()) },
                                instance: #instance,
                            }
                        }
                    }
                }
                FieldKind::F32 => {
                    if kind_str == "telemetry" {
                        quote! {
                            supren_protocol::TelemetryDescriptor::F32 {
                                info: #info,
                                getter: || { 0.0 }
                            }
                        }
                    } else {
                        let min = entity
                            .range_min
                            .map(|v| quote! { Some(#v as f32) })
                            .unwrap_or(quote! { None });
                        let max = entity
                            .range_max
                            .map(|v| quote! { Some(#v as f32) })
                            .unwrap_or(quote! { None });
                        quote! {
                            supren_protocol::SettingDescriptor::F32 {
                                info: #info,
                                min: #min,
                                max: #max,
                                default: 0.0,
                                getter: || { 0.0 },
                                setter: |_v| { Ok(()) },
                                instance: #instance,
                            }
                        }
                    }
                }
                FieldKind::Bool => {
                    if kind_str == "telemetry" {
                        quote! {
                            supren_protocol::TelemetryDescriptor::Bool {
                                info: #info,
                                getter: || { false }
                            }
                        }
                    } else {
                        quote! {
                            supren_protocol::SettingDescriptor::Bool {
                                info: #info,
                                default: false,
                                getter: || { false },
                                setter: |_v| { Ok(()) },
                                instance: #instance,
                            }
                        }
                    }
                }
                FieldKind::Enum(enum_type) => {
                    let enum_ident = format_ident!("{}", enum_type);
                    if kind_str == "telemetry" {
                        // Telemetry can't be enum (read-only u8 instead)
                        quote! {
                            supren_protocol::TelemetryDescriptor::U8 {
                                info: #info,
                                getter: || { 0 }
                            }
                        }
                    } else {
                        let default_val = entity.range_min.unwrap_or(0) as u8;
                        quote! {
                            supren_protocol::SettingDescriptor::Enum {
                                info: #info,
                                variants: &#enum_ident::PROTOCOL_VARIANTS,
                                default: #default_val,
                                getter: || { 0 },
                                setter: |_v| { Ok(()) },
                                instance: #instance,
                            }
                        }
                    }
                }
                // TODO: Add I8, I16, I32, I64, F64, Bytes
                _ => {
                    // Unsupported type - generate a placeholder comment
                    quote! {}
                }
            }
        })
        .collect();

    let entity_count = all_entities.len();

    let expanded = quote! {
        impl supren_protocol::#trait_name for #name {
            fn #method_name() -> &'static [supren_protocol::#descriptor_type] {
                static DESCRIPTORS: [supren_protocol::#descriptor_type; #entity_count] = [
                    #(#entity_descriptors),*
                ];
                &DESCRIPTORS
            }
        }
    };

    TokenStream::from(expanded)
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
