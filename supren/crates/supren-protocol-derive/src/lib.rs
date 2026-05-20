/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use proc_macro::TokenStream;
use quote::{format_ident, quote};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use syn::{
    Attribute, Data, DeriveInput, Fields, Lit, Type, TypeArray, TypePath, parse_macro_input,
};

struct ProtocolAttrs {
    kind: Option<String>,
    replicate: Option<usize>,
    compact: bool,
}

impl ProtocolAttrs {
    fn parse(attrs: &[Attribute]) -> Self {
        let mut kind = None;
        let mut replicate = None;
        let mut compact = false;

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
                } else if meta.path.is_ident("compact") {
                    compact = true;
                }
                Ok(())
            });
        }

        Self { kind, replicate, compact }
    }
}

struct FieldAttrs {
    readonly: bool,
    range_min: Option<i64>,
    range_max: Option<i64>,
    enum_type: Option<String>,
    replicated: Option<usize>,
}

impl FieldAttrs {
    fn parse(attrs: &[Attribute]) -> Self {
        let mut readonly = false;
        let mut range_min = None;
        let mut range_max = None;
        let mut enum_type = None;
        let mut replicated = None;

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

#[derive(Clone)]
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
                    // Nested struct - add to entities for later expansion
                    // NOTE: Nested fields DON'T get their own ID - only their expanded descriptors do
                    accessor.push(field_name.clone());
                    
                    self.entities.push(EntityInfo {
                        id: self.current_id,  // This will be used as the starting ID for nested expansion
                        field_name: field_name.clone(),
                        field_type: kind,  // FieldKind::Nested(type_name)
                        group_path: group_path.clone(),
                        readonly: field_attrs.readonly,
                        range_min: None,
                        range_max: None,
                        accessor: accessor.clone(),
                        instance,
                    });
                    
                    // Don't increment current_id - nested field is not a descriptor itself
                    accessor.pop();
                }
            }
        }
    }
}

/// Compute schema hash for this type
///
/// Hash includes: struct name, protocol kind, entity IDs, names, types, and constraints.
/// This automatically changes whenever the schema changes.
fn compute_schema_hash(struct_name: &syn::Ident, kind: &str, entities: &[EntityInfo]) -> u32 {
    let mut hasher = DefaultHasher::new();

    // Hash struct name
    struct_name.to_string().hash(&mut hasher);

    // Hash protocol kind
    kind.hash(&mut hasher);

    // Hash entities in ID order for determinism
    let mut sorted_entities = entities.to_vec();
    sorted_entities.sort_by_key(|e| e.id);

    for entity in sorted_entities {
        // Hash entity ID
        entity.id.hash(&mut hasher);

        // Hash field name
        entity.field_name.hash(&mut hasher);

        // Hash field type discriminant
        match &entity.field_type {
            FieldKind::U8 => "U8".hash(&mut hasher),
            FieldKind::U16 => "U16".hash(&mut hasher),
            FieldKind::U32 => "U32".hash(&mut hasher),
            FieldKind::U64 => "U64".hash(&mut hasher),
            FieldKind::I8 => "I8".hash(&mut hasher),
            FieldKind::I16 => "I16".hash(&mut hasher),
            FieldKind::I32 => "I32".hash(&mut hasher),
            FieldKind::I64 => "I64".hash(&mut hasher),
            FieldKind::F32 => "F32".hash(&mut hasher),
            FieldKind::F64 => "F64".hash(&mut hasher),
            FieldKind::Bool => "Bool".hash(&mut hasher),
            FieldKind::Enum(name) => {
                "Enum".hash(&mut hasher);
                name.hash(&mut hasher);
            }
            FieldKind::Bytes(len) => {
                "Bytes".hash(&mut hasher);
                len.hash(&mut hasher);
            }
            FieldKind::Nested(name) => {
                "Nested".hash(&mut hasher);
                name.hash(&mut hasher);
            }
        }

        // Hash constraints
        entity.range_min.hash(&mut hasher);
        entity.range_max.hash(&mut hasher);

        // Hash instance number
        entity.instance.hash(&mut hasher);
    }

    // Return 32-bit hash
    (hasher.finish() & 0xFFFFFFFF) as u32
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

/// Generate getter function that reads from ProtocolType::protocol_ref()
/// For settings: takes Option<u16> instance parameter for replicated settings support
/// For telemetry: takes no arguments (read-only, no replication)
fn generate_getter(
    struct_name: &syn::Ident,
    field_ident: &proc_macro2::Ident,
    field_type: &FieldKind,
    is_telemetry: bool,
) -> proc_macro2::TokenStream {
    let access = quote! { supren_protocol::protocol_ref!(#struct_name).#field_ident };
    
    if is_telemetry {
        // Telemetry: fn() -> T (no instance parameter)
        return quote! { || { #access } };
    }
    
    // Settings: fn(Option<u16>) -> T (with instance parameter)
    match field_type {
        FieldKind::U8 => quote! {
            |_instance| { supren_protocol::protocol_ref!(#struct_name).#field_ident }
        },
        FieldKind::U16 => quote! {
            |_instance| { supren_protocol::protocol_ref!(#struct_name).#field_ident }
        },
        FieldKind::U32 => quote! {
            |_instance| { supren_protocol::protocol_ref!(#struct_name).#field_ident }
        },
        FieldKind::U64 => quote! {
            |_instance| { supren_protocol::protocol_ref!(#struct_name).#field_ident }
        },
        FieldKind::I8 => quote! {
            |_instance| { supren_protocol::protocol_ref!(#struct_name).#field_ident }
        },
        FieldKind::I16 => quote! {
            |_instance| { supren_protocol::protocol_ref!(#struct_name).#field_ident }
        },
        FieldKind::I32 => quote! {
            |_instance| { supren_protocol::protocol_ref!(#struct_name).#field_ident }
        },
        FieldKind::I64 => quote! {
            |_instance| { supren_protocol::protocol_ref!(#struct_name).#field_ident }
        },
        FieldKind::F32 => quote! {
            |_instance| { supren_protocol::protocol_ref!(#struct_name).#field_ident }
        },
        FieldKind::F64 => quote! {
            |_instance| { supren_protocol::protocol_ref!(#struct_name).#field_ident }
        },
        FieldKind::Bool => quote! {
            |_instance| { supren_protocol::protocol_ref!(#struct_name).#field_ident }
        },
        FieldKind::Enum(_) => quote! {
            |_instance| { supren_protocol::protocol_ref!(#struct_name).#field_ident as u8 }
        },
        _ => quote! { |_instance| { 0 } },
    }
}

/// Generate setter function that updates via ProtocolType::protocol_update()
/// Accepts Option<u16> instance parameter for replicated settings support
fn generate_setter(
    struct_name: &syn::Ident,
    field_ident: &proc_macro2::Ident,
    field_type: &FieldKind,
) -> proc_macro2::TokenStream {
    match field_type {
        FieldKind::U8
        | FieldKind::U16
        | FieldKind::U32
        | FieldKind::U64
        | FieldKind::I8
        | FieldKind::I16
        | FieldKind::I32
        | FieldKind::I64
        | FieldKind::F32
        | FieldKind::F64
        | FieldKind::Bool
        | FieldKind::Enum(_) => quote! {
            |_instance, value| {
                supren_protocol::protocol_update!(#struct_name, |settings| {
                    settings.#field_ident = value;
                })
            }
        },
        _ => quote! { |_instance, _value| { Ok(()) } },
    }
}

/// Generate descriptor for numeric/bool types
fn generate_numeric_descriptor(
    struct_name: &syn::Ident,
    field_ident: &proc_macro2::Ident,
    entity: &EntityInfo,
    info_tokens: &proc_macro2::TokenStream,
    instance_tokens: &proc_macro2::TokenStream,
    kind_str: &str,
    type_variant: &str,
    rust_type: &str,
) -> proc_macro2::TokenStream {
    let type_ident = format_ident!("{}", type_variant);
    let rust_type_ident = format_ident!("{}", rust_type);
    let min = entity
        .range_min
        .map(|v| {
            let lit = syn::LitInt::new(&format!("{}", v), proc_macro2::Span::call_site());
            quote! { Some(#lit as #rust_type_ident) }
        })
        .unwrap_or(quote! { None });
    let max = entity
        .range_max
        .map(|v| {
            let lit = syn::LitInt::new(&format!("{}", v), proc_macro2::Span::call_site());
            quote! { Some(#lit as #rust_type_ident) }
        })
        .unwrap_or(quote! { None });

    // Use explicit zero value instead of Default::default() for const context
    let default_value = quote! { 0 as #rust_type_ident };

    if kind_str == "telemetry" {
        let getter = generate_getter(struct_name, field_ident, &entity.field_type, true);
        quote! {
            supren_protocol::TelemetryDescriptor::#type_ident {
                info: #info_tokens,
                getter: #getter
            }
        }
    } else {
        let getter = generate_getter(struct_name, field_ident, &entity.field_type, false);
        let setter = generate_setter(struct_name, field_ident, &entity.field_type);
        quote! {
            supren_protocol::SettingDescriptor::#type_ident {
                info: #info_tokens,
                min: #min,
                max: #max,
                default: #default_value,
                getter: #getter,
                setter: #setter,
                instance: #instance_tokens,
            }
        }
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

    // Check if compact descriptors should be used
    if attrs.compact {
        // Use compact descriptor generation
        return generate_compact_descriptors_simple(name, data).into();
    }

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

    // Separate nested and non-nested entities for expansion
    let nested_entities: Vec<_> = all_entities
        .iter()
        .filter(|entity| matches!(entity.field_type, FieldKind::Nested(_)))
        .collect();
    
    let direct_entities: Vec<_> = all_entities
        .iter()
        .filter(|entity| !matches!(entity.field_type, FieldKind::Nested(_)))
        .collect();
    
    // Generate descriptors for direct (non-nested) fields
    let entity_descriptors: Vec<_> = direct_entities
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
            let field_ident = format_ident!("{}", &entity.field_name);

            match &entity.field_type {
                FieldKind::U8 => generate_numeric_descriptor(
                    name,
                    &field_ident,
                    entity,
                    &info,
                    &instance,
                    &kind_str,
                    "U8",
                    "u8",
                ),
                FieldKind::U16 => generate_numeric_descriptor(
                    name,
                    &field_ident,
                    entity,
                    &info,
                    &instance,
                    &kind_str,
                    "U16",
                    "u16",
                ),
                FieldKind::U32 => generate_numeric_descriptor(
                    name,
                    &field_ident,
                    entity,
                    &info,
                    &instance,
                    &kind_str,
                    "U32",
                    "u32",
                ),
                FieldKind::U64 => generate_numeric_descriptor(
                    name,
                    &field_ident,
                    entity,
                    &info,
                    &instance,
                    &kind_str,
                    "U64",
                    "u64",
                ),
                FieldKind::I8 => generate_numeric_descriptor(
                    name,
                    &field_ident,
                    entity,
                    &info,
                    &instance,
                    &kind_str,
                    "I8",
                    "i8",
                ),
                FieldKind::I16 => generate_numeric_descriptor(
                    name,
                    &field_ident,
                    entity,
                    &info,
                    &instance,
                    &kind_str,
                    "I16",
                    "i16",
                ),
                FieldKind::I32 => generate_numeric_descriptor(
                    name,
                    &field_ident,
                    entity,
                    &info,
                    &instance,
                    &kind_str,
                    "I32",
                    "i32",
                ),
                FieldKind::I64 => generate_numeric_descriptor(
                    name,
                    &field_ident,
                    entity,
                    &info,
                    &instance,
                    &kind_str,
                    "I64",
                    "i64",
                ),
                FieldKind::F32 => generate_numeric_descriptor(
                    name,
                    &field_ident,
                    entity,
                    &info,
                    &instance,
                    &kind_str,
                    "F32",
                    "f32",
                ),
                FieldKind::F64 => generate_numeric_descriptor(
                    name,
                    &field_ident,
                    entity,
                    &info,
                    &instance,
                    &kind_str,
                    "F64",
                    "f64",
                ),
                FieldKind::Bool => {
                    if kind_str == "telemetry" {
                        let getter = generate_getter(name, &field_ident, &entity.field_type, true);
                        quote! {
                            supren_protocol::TelemetryDescriptor::Bool {
                                info: #info,
                                getter: #getter
                            }
                        }
                    } else {
                        let getter = generate_getter(name, &field_ident, &entity.field_type, false);
                        let setter = generate_setter(name, &field_ident, &entity.field_type);
                        quote! {
                            supren_protocol::SettingDescriptor::Bool {
                                info: #info,
                                default: false,
                                getter: #getter,
                                setter: #setter,
                                instance: #instance,
                            }
                        }
                    }
                }
                FieldKind::Enum(enum_type) => {
                    let enum_ident = format_ident!("{}", enum_type);
                    if kind_str == "telemetry" {
                        let getter = generate_getter(name, &field_ident, &entity.field_type, true);
                        quote! {
                            supren_protocol::TelemetryDescriptor::U8 {
                                info: #info,
                                getter: #getter
                            }
                        }
                    } else {
                        let getter = generate_getter(name, &field_ident, &entity.field_type, false);
                        let setter = generate_setter(name, &field_ident, &entity.field_type);
                        let default_val = entity.range_min.unwrap_or(0) as u8;
                        quote! {
                            supren_protocol::SettingDescriptor::Enum {
                                info: #info,
                                variants: &#enum_ident::PROTOCOL_VARIANTS,
                                default: #default_val,
                                getter: #getter,
                                setter: #setter,
                                instance: #instance,
                            }
                        }
                    }
                }
                FieldKind::Bytes(len) => {
                    let len_lit = proc_macro2::Literal::usize_unsuffixed(*len);
                    if kind_str == "telemetry" {
                        // Telemetry: read-only byte array
                        quote! {
                            supren_protocol::TelemetryDescriptor::Bytes {
                                info: #info,
                                max_len: #len_lit,
                                getter: || {
                                    &supren_protocol::protocol_ref!(#name).#(#accessor_tokens).*[..]
                                }
                            }
                        }
                    } else {
                        // Setting: read-write byte array
                        quote! {
                            supren_protocol::SettingDescriptor::Bytes {
                                info: #info,
                                max_len: #len_lit,
                                getter: |_instance| {
                                    &supren_protocol::protocol_ref!(#name).#(#accessor_tokens).*[..]
                                },
                                setter: |_instance, value| {
                                    supren_protocol::protocol_update!(#name, |settings| {
                                        settings.#(#accessor_tokens).*.copy_from_slice(value);
                                    })
                                },
                                instance: #instance,
                            }
                        }
                    }
                }
                _ => {
                    quote! {}
                }
            }
        })
        .collect();

    let entity_count = direct_entities.len();

    // Compute schema hash
    let schema_hash = compute_schema_hash(name, &kind_str, &all_entities);
    let schema_hash_lit = proc_macro2::Literal::u32_suffixed(schema_hash);

    // Generate validated setter methods for settings (only for non-readonly fields)
    let validated_setters: Vec<_> = if kind_str == "setting" {
        direct_entities
            .iter()
            .enumerate()
            .filter(|(_, entity)| !entity.readonly)
            .map(|(idx, entity)| {
                let field_name = &entity.field_name;
                let method_name = format_ident!("set_{}_validated", field_name);
                let field_ident = format_ident!("{}", field_name);
                
                match &entity.field_type {
                    FieldKind::U8 | FieldKind::U16 | FieldKind::U32 | FieldKind::U64 |
                    FieldKind::I8 | FieldKind::I16 | FieldKind::I32 | FieldKind::I64 |
                    FieldKind::F32 | FieldKind::F64 => {
                        let rust_type = match &entity.field_type {
                            FieldKind::U8 => quote! { u8 },
                            FieldKind::U16 => quote! { u16 },
                            FieldKind::U32 => quote! { u32 },
                            FieldKind::U64 => quote! { u64 },
                            FieldKind::I8 => quote! { i8 },
                            FieldKind::I16 => quote! { i16 },
                            FieldKind::I32 => quote! { i32 },
                            FieldKind::I64 => quote! { i64 },
                            FieldKind::F32 => quote! { f32 },
                            FieldKind::F64 => quote! { f64 },
                            _ => quote! { () },
                        };
                        
                        let has_min = entity.range_min.is_some();
                        let has_max = entity.range_max.is_some();
                        
                        if has_min || has_max {
                            // Inline the actual constraint values for zero-overhead validation
                            let min_check = if let Some(min_val) = entity.range_min {
                                // Cast i64 to target type for comparison
                                let min_lit = proc_macro2::Literal::i64_unsuffixed(min_val);
                                quote! {
                                    if value < (#min_lit as #rust_type) {
                                        return Err("value below minimum");
                                    }
                                }
                            } else {
                                quote! {}
                            };
                            
                            let max_check = if let Some(max_val) = entity.range_max {
                                let max_lit = proc_macro2::Literal::i64_unsuffixed(max_val);
                                quote! {
                                    if value > (#max_lit as #rust_type) {
                                        return Err("value above maximum");
                                    }
                                }
                            } else {
                                quote! {}
                            };
                            
                            quote! {
                                /// Validated setter - checks protocol constraints before setting
                                /// Zero-overhead: constraints are inlined, no descriptor lookup
                                #[inline]
                                pub fn #method_name(&mut self, value: #rust_type) -> Result<(), &'static str> {
                                    #min_check
                                    #max_check
                                    self.#field_ident = value;
                                    Ok(())
                                }
                            }
                        } else {
                            // No constraints, direct assignment is fine
                            quote! {}
                        }
                    }
                    FieldKind::Bool => {
                        quote! {
                            /// Validated setter - updates field (bool has no constraints)
                            #[inline]
                            pub fn #method_name(&mut self, value: bool) {
                                self.#field_ident = value;
                            }
                        }
                    }
                    _ => quote! {}, // Skip enum, bytes, nested for now
                }
            })
            .collect()
    } else {
        vec![]
    };

    // Generate implementation based on whether we have nested structs
    let expanded = if nested_entities.is_empty() {
        // Simple case: no nested structs, use static array
        quote! {
            impl supren_protocol::#trait_name for #name {
                const DESCRIPTOR_COUNT: usize = #entity_count;
                
                fn #method_name() -> &'static [supren_protocol::#descriptor_type] {
                    // Maximum descriptors per struct
                    const MAX_DESCRIPTORS: usize = 32;
                    
                    // Compile-time check: ensure we don't exceed the limit
                    const _: () = {
                        if #entity_count > MAX_DESCRIPTORS {
                            panic!("Too many descriptors: struct has more than 32 fields");
                        }
                    };
                    
                    static DESCRIPTORS: [supren_protocol::#descriptor_type; #entity_count] = [
                        #(#entity_descriptors),*
                    ];
                    &DESCRIPTORS
                }
            }

            impl #name {
                /// Schema hash contribution for this type
                ///
                /// This hash automatically changes whenever:
                /// - Fields are added/removed
                /// - Field names change
                /// - Field types change
                /// - Constraints (min/max) change
                /// - Field IDs change
                ///
                /// Use this to detect schema changes between device and client.
                pub const SCHEMA_HASH_CONTRIBUTION: u32 = #schema_hash_lit;
                
                // Validated setters for internal use (zero protocol overhead)
                #(#validated_setters)*
            }
        }
    } else {
        // Complex case: has nested structs - need runtime composition
        
        // Calculate exact storage size using nested types' DESCRIPTOR_COUNT
        let storage_size_calculation = {
            let mut parts = vec![quote! { #entity_count }]; // Direct field count
            
            for entity in &nested_entities {
                if let FieldKind::Nested(nested_type_name) = &entity.field_type {
                    let nested_type = format_ident!("{}", nested_type_name);
                    parts.push(quote! { #nested_type::DESCRIPTOR_COUNT });
                }
            }
            
            quote! { #(#parts)+* }
        };
        
        // Generate code to expand nested descriptors
        let nested_expansion_code: Vec<_> = nested_entities
            .iter()
            .map(|entity| {
                if let FieldKind::Nested(nested_type_name) = &entity.field_type {
                    let nested_type = format_ident!("{}", nested_type_name);
                    let group_prefix = &entity.field_name;
                    
                    quote! {
                        // Expand nested descriptors from #nested_type
                        for nested_desc in #nested_type::#method_name() {
                            let mut new_desc = nested_desc.clone();
                            
                            // Update info with new group prefix and sequential ID
                            match &mut new_desc {
                                supren_protocol::#descriptor_type::U8 { info, .. } |
                                supren_protocol::#descriptor_type::U16 { info, .. } |
                                supren_protocol::#descriptor_type::U32 { info, .. } |
                                supren_protocol::#descriptor_type::U64 { info, .. } |
                                supren_protocol::#descriptor_type::I8 { info, .. } |
                                supren_protocol::#descriptor_type::I16 { info, .. } |
                                supren_protocol::#descriptor_type::I32 { info, .. } |
                                supren_protocol::#descriptor_type::I64 { info, .. } |
                                supren_protocol::#descriptor_type::F32 { info, .. } |
                                supren_protocol::#descriptor_type::F64 { info, .. } |
                                supren_protocol::#descriptor_type::Bool { info, .. } |
                                supren_protocol::#descriptor_type::Enum { info, .. } |
                                supren_protocol::#descriptor_type::Bytes { info, .. } => {
                                    // Prepend group prefix
                                    let new_group = if info.group.is_empty() {
                                        #group_prefix
                                    } else {
                                        // TODO: Concatenate groups - need alloc
                                        info.group
                                    };
                                    
                                    *info = supren_protocol::entity::EntityInfo {
                                        id: next_id,
                                        name: info.name,
                                        group: new_group,
                                    };
                                    next_id += 1;
                                }
                            }
                            
                            if *count >= STORAGE_SIZE {
                                panic!("Descriptor storage exceeded during nested expansion");
                            }
                            descriptors[*count] = MaybeUninit::new(new_desc);
                            *count += 1;
                        }
                    }
                } else {
                    quote! {}
                }
            })
            .collect();
        
        quote! {
            impl supren_protocol::#trait_name for #name {
                // Exact descriptor count (direct + all nested expansions)
                const DESCRIPTOR_COUNT: usize = #storage_size_calculation;
                
                fn #method_name() -> &'static [supren_protocol::#descriptor_type] {
                    use core::sync::atomic::{AtomicBool, Ordering};
                    use core::cell::UnsafeCell;
                    use core::mem::MaybeUninit;
                    
                    // Use EXACT storage size - no waste!
                    const STORAGE_SIZE: usize = #name::DESCRIPTOR_COUNT;
                    
                    // Compile-time check: ensure we don't exceed the limit
                    const _: () = {
                        if STORAGE_SIZE > 32 {
                            panic!("Too many descriptors: count exceeds 32 (including nested expansion)");
                        }
                    };
                    
                    // Helper to create uninit array without requiring Copy
                    const fn uninit_array<T, const N: usize>() -> [MaybeUninit<T>; N] {
                        // SAFETY: An array of MaybeUninit does not need initialization
                        unsafe { MaybeUninit::<[MaybeUninit<T>; N]>::uninit().assume_init() }
                    }
                    
                    struct DescriptorStorage {
                        descriptors: UnsafeCell<[MaybeUninit<supren_protocol::#descriptor_type>; STORAGE_SIZE]>,
                        count: UnsafeCell<usize>,
                        initialized: AtomicBool,
                    }
                    
                    unsafe impl Sync for DescriptorStorage {}
                    
                    static STORAGE: DescriptorStorage = DescriptorStorage {
                        descriptors: UnsafeCell::new(uninit_array::<supren_protocol::#descriptor_type, STORAGE_SIZE>()),
                        count: UnsafeCell::new(0),
                        initialized: AtomicBool::new(false),
                    };
                    
                    if !STORAGE.initialized.load(Ordering::Acquire) {
                        unsafe {
                            let descriptors = &mut *STORAGE.descriptors.get();
                            let count = &mut *STORAGE.count.get();
                            let mut next_id: u16 = 1;  // Track next available ID
                            
                            // Add direct (non-nested) descriptors with sequential IDs
                            let direct_descs = [
                                #(#entity_descriptors),*
                            ];
                            
                            for mut desc in direct_descs.into_iter() {
                                // Reassign ID to ensure sequential numbering
                                match &mut desc {
                                    supren_protocol::#descriptor_type::U8 { info, .. } |
                                    supren_protocol::#descriptor_type::U16 { info, .. } |
                                    supren_protocol::#descriptor_type::U32 { info, .. } |
                                    supren_protocol::#descriptor_type::U64 { info, .. } |
                                    supren_protocol::#descriptor_type::I8 { info, .. } |
                                    supren_protocol::#descriptor_type::I16 { info, .. } |
                                    supren_protocol::#descriptor_type::I32 { info, .. } |
                                    supren_protocol::#descriptor_type::I64 { info, .. } |
                                    supren_protocol::#descriptor_type::F32 { info, .. } |
                                    supren_protocol::#descriptor_type::F64 { info, .. } |
                                    supren_protocol::#descriptor_type::Bool { info, .. } |
                                    supren_protocol::#descriptor_type::Enum { info, .. } |
                                    supren_protocol::#descriptor_type::Bytes { info, .. } => {
                                        *info = supren_protocol::entity::EntityInfo {
                                            id: next_id,
                                            name: info.name,
                                            group: info.group,
                                        };
                                        next_id += 1;
                                    }
                                }
                                if *count >= STORAGE_SIZE {
                                    panic!("Descriptor storage exceeded - increase STORAGE_SIZE");
                                }
                                descriptors[*count] = MaybeUninit::new(desc);
                                *count += 1;
                            }
                            
                            // Expand nested descriptors with sequential IDs
                            #(#nested_expansion_code)*
                            
                            STORAGE.initialized.store(true, Ordering::Release);
                        }
                    }
                    
                    unsafe {
                        let descriptors = &*STORAGE.descriptors.get();
                        let count = *STORAGE.count.get();
                        core::slice::from_raw_parts(
                            descriptors.as_ptr() as *const supren_protocol::#descriptor_type,
                            count
                        )
                    }
                }
            }

            impl #name {
                /// Schema hash contribution for this type
                ///
                /// This hash automatically changes whenever:
                /// - Fields are added/removed
                /// - Field names change
                /// - Field types change
                /// - Constraints (min/max) change
                /// - Field IDs change
                ///
                /// Use this to detect schema changes between device and client.
                pub const SCHEMA_HASH_CONTRIBUTION: u32 = #schema_hash_lit;
                
                // Validated setters for internal use (zero protocol overhead)
                #(#validated_setters)*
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
                    
                    descriptor_defs.push(quote! {
                        supren_protocol::entity::CompactSettingDescriptor {
                            name: #name,
                            group_id: 0,
                            flags: #flags,
                            validator_id: 0,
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
                
                // Get nested struct type
                if let Type::Path(type_path) = &field.ty {
                    let nested_type = &type_path.path.segments.last().unwrap().ident;
                    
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
                    
                    // TODO: Recursively process nested struct fields
                    // For now, we'll need the nested type definition
                }
            } else if let Some(mut field_kind) = parse_field_type_simple(&field.ty) {
                // Check if enum_type attribute is present (override U8 -> Enum)
                if field_attrs.enum_type.is_some() {
                    if matches!(field_kind, FieldKind::U8) {
                        field_kind = FieldKind::Enum(field_attrs.enum_type.clone().unwrap());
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
                    FieldKind::Enum(_) => 11,
                    FieldKind::Bytes(_) => 12,
                    _ => 0,
                };
                
                // Calculate flag bits (lower 4 bits)
                let has_min = if field_attrs.range_min.is_some() { 0b00000100u8 } else { 0 };
                let has_max = if field_attrs.range_max.is_some() { 0b00001000u8 } else { 0 };
                let readonly = if field_attrs.readonly { 0b00000010u8 } else { 0 };
                
                let flags = (type_bits << 4) | has_max | has_min | readonly;
                
                // Generate constraints array
                let constraints = generate_constraints_array(&field_kind, field_attrs.range_min, field_attrs.range_max);
                
                descriptor_defs.push(quote! {
                    supren_protocol::entity::CompactSettingDescriptor {
                        name: #name,
                        group_id: 0,  // Root group
                        flags: #flags,
                        validator_id: 0,
                        field_offset: memoffset::offset_of!(#struct_name, #field_name) as u8,
                        constraints: #constraints,
                    }
                });
            }
        }
    }
    
    let descriptor_count = descriptor_defs.len();
    let group_count = group_defs.len();
    
    quote! {
        impl supren_protocol::ProtocolSettings for #struct_name {
            const DESCRIPTOR_COUNT: usize = #descriptor_count;
            
            fn settings() -> &'static [supren_protocol::entity::SettingDescriptor] {
                // Stub: return empty for now
                static DESCRIPTORS: [supren_protocol::entity::SettingDescriptor; 0] = [];
                &DESCRIPTORS
            }
            
            fn compact_settings() -> &'static [supren_protocol::entity::CompactSettingDescriptor] {
                static DESCRIPTORS: [supren_protocol::entity::CompactSettingDescriptor; #descriptor_count] = [
                    #(#descriptor_defs),*
                ];
                &DESCRIPTORS
            }
            
            fn compact_groups() -> &'static [supren_protocol::entity::GroupInfo] {
                static GROUPS: [supren_protocol::entity::GroupInfo; #group_count] = [
                    #(#group_defs),*
                ];
                &GROUPS
            }
            
            fn settings_in_group(group: &str) -> impl Iterator<Item = &'static supren_protocol::entity::SettingDescriptor> {
                [].iter()
            }
            
            fn setting_by_id(id: u16) -> Option<&'static supren_protocol::entity::SettingDescriptor> {
                None
            }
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
        FieldKind::Enum(_) => {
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
