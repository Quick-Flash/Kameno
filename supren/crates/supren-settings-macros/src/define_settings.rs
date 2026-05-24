/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{Expr, Ident, Path, Result, Token, Type, Visibility, parse::Parse, parse::ParseStream};

pub fn define_settings_impl(input: TokenStream) -> TokenStream {
    let parsed = match syn::parse2::<MacroInput>(input) {
        Ok(p) => p,
        Err(e) => return e.to_compile_error(),
    };
    match generate(parsed) {
        Ok(ts) => ts,
        Err(e) => e.to_compile_error(),
    }
}

// ============================================================================
// IR
// ============================================================================

struct MacroInput {
    structs: Vec<StructDef>,
    registry: RegistryDef,
}

struct StructDef {
    vis: Visibility,
    name: Ident,
    fields: Vec<FieldDef>,
}

struct FieldDef {
    readonly: bool,
    name: Ident,
    kind: FieldKind,
}

enum FieldKind {
    Primitive {
        prim: PrimType,
        default: Expr,
        min: Option<Expr>,
        max: Option<Expr>,
    },
    Enum {
        ty: Path,
        default: Expr,
    },
    Bytes {
        len: usize,
        default_text: String,
    },
    Opaque {
        ty: Type,
    },
}

#[derive(Clone, Copy, PartialEq)]
enum PrimType {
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
}

struct RegistryDef {
    name: Ident,
    entries: Vec<RegistryEntry>,
}

struct RegistryEntry {
    field_name: Ident,
    ty: Path,
    instances: usize,
}

// ============================================================================
// Parse
// ============================================================================

impl Parse for MacroInput {
    fn parse(input: ParseStream) -> Result<Self> {
        let mut structs = Vec::new();
        let mut registry_def: Option<RegistryDef> = None;

        while !input.is_empty() {
            // Peek ahead (skip visibility) to decide struct vs registry
            let fork = input.fork();
            let _ = fork.parse::<Visibility>();

            if fork.peek(Token![struct]) {
                structs.push(input.parse::<StructDef>()?);
            } else {
                registry_def = Some(input.parse::<RegistryDef>()?);
                break;
            }
        }

        let registry = registry_def.ok_or_else(|| input.error("expected `registry` block"))?;
        Ok(MacroInput { structs, registry })
    }
}

impl Parse for StructDef {
    fn parse(input: ParseStream) -> Result<Self> {
        let vis: Visibility = input.parse()?;
        input.parse::<Token![struct]>()?;
        let name: Ident = input.parse()?;

        let content;
        syn::braced!(content in input);

        let mut fields = Vec::new();
        while !content.is_empty() {
            fields.push(content.parse::<FieldDef>()?);
            if content.peek(Token![,]) {
                content.parse::<Token![,]>()?;
            }
        }

        Ok(StructDef { vis, name, fields })
    }
}

impl Parse for FieldDef {
    fn parse(input: ParseStream) -> Result<Self> {
        // Parse outer attrs: #[readonly] / #[opaque]
        let attrs = input.call(syn::Attribute::parse_outer)?;
        let mut readonly = false;
        let mut opaque = false;
        for attr in &attrs {
            if attr.path().is_ident("readonly") {
                readonly = true;
            } else if attr.path().is_ident("opaque") {
                opaque = true;
            }
        }

        // Field visibility (ignored — we always emit `pub`)
        let _vis: Visibility = input.parse()?;
        let name: Ident = input.parse()?;
        input.parse::<Token![:]>()?;

        let kind = if opaque {
            let ty: Type = input.parse()?;
            FieldKind::Opaque { ty }
        } else if input.peek(syn::token::Bracket) {
            // [u8; N] = "text"
            let bracket_content;
            syn::bracketed!(bracket_content in input);
            let elem_ty: Ident = bracket_content.parse()?;
            if elem_ty != "u8" {
                return Err(syn::Error::new(
                    elem_ty.span(),
                    "only [u8; N] byte arrays are supported",
                ));
            }
            bracket_content.parse::<Token![;]>()?;
            let len_expr: Expr = bracket_content.parse()?;
            let len: usize = match &len_expr {
                Expr::Lit(syn::ExprLit {
                    lit: syn::Lit::Int(n),
                    ..
                }) => n.base10_parse()?,
                _ => {
                    return Err(syn::Error::new_spanned(
                        len_expr,
                        "array length must be a literal integer",
                    ));
                }
            };
            input.parse::<Token![=]>()?;
            let text_lit: syn::LitStr = input.parse()?;
            FieldKind::Bytes {
                len,
                default_text: text_lit.value(),
            }
        } else {
            let ty: Type = input.parse()?;
            if let Some(prim) = primitive_type(&ty) {
                input.parse::<Token![=]>()?;
                let default: Expr = input.parse()?;
                let (min, max) = if input.peek(Token![in]) {
                    input.parse::<Token![in]>()?;
                    let range: Expr = input.parse()?;
                    decompose_range(range)?
                } else {
                    (None, None)
                };
                FieldKind::Primitive {
                    prim,
                    default,
                    min,
                    max,
                }
            } else {
                // Enum or other named type
                input.parse::<Token![=]>()?;
                let default: Expr = input.parse()?;
                let path = type_to_path(ty)?;
                FieldKind::Enum { ty: path, default }
            }
        };

        Ok(FieldDef {
            readonly,
            name,
            kind,
        })
    }
}

impl Parse for RegistryDef {
    fn parse(input: ParseStream) -> Result<Self> {
        let kw: Ident = input.parse()?;
        if kw != "registry" {
            return Err(syn::Error::new(kw.span(), "expected `registry`"));
        }
        let name: Ident = input.parse()?;

        let content;
        syn::braced!(content in input);

        let mut entries = Vec::new();
        while !content.is_empty() {
            entries.push(content.parse::<RegistryEntry>()?);
            if content.peek(Token![,]) {
                content.parse::<Token![,]>()?;
            }
        }

        Ok(RegistryDef { name, entries })
    }
}

impl Parse for RegistryEntry {
    fn parse(input: ParseStream) -> Result<Self> {
        let field_name: Ident = input.parse()?;
        input.parse::<Token![:]>()?;
        let ty: Path = input.parse()?;

        let instances = if input.peek(syn::token::Bracket) {
            let bracket_content;
            syn::bracketed!(bracket_content in input);
            let n: syn::LitInt = bracket_content.parse()?;
            n.base10_parse::<usize>()?
        } else {
            1
        };

        Ok(RegistryEntry {
            field_name,
            ty,
            instances,
        })
    }
}

// ============================================================================
// Helpers
// ============================================================================

fn primitive_type(ty: &Type) -> Option<PrimType> {
    if let Type::Path(tp) = ty {
        if tp.qself.is_none() && tp.path.segments.len() == 1 {
            return match tp.path.segments[0].ident.to_string().as_str() {
                "u8" => Some(PrimType::U8),
                "u16" => Some(PrimType::U16),
                "u32" => Some(PrimType::U32),
                "u64" => Some(PrimType::U64),
                "i8" => Some(PrimType::I8),
                "i16" => Some(PrimType::I16),
                "i32" => Some(PrimType::I32),
                "i64" => Some(PrimType::I64),
                "f32" => Some(PrimType::F32),
                "f64" => Some(PrimType::F64),
                "bool" => Some(PrimType::Bool),
                _ => None,
            };
        }
    }
    None
}

fn type_to_path(ty: Type) -> Result<Path> {
    match ty {
        Type::Path(tp) => Ok(tp.path),
        other => Err(syn::Error::new_spanned(
            other,
            "expected a type path for enum field",
        )),
    }
}

fn decompose_range(range: Expr) -> Result<(Option<Expr>, Option<Expr>)> {
    match range {
        Expr::Range(syn::ExprRange {
            start,
            end,
            limits: syn::RangeLimits::Closed(_),
            ..
        }) => Ok((start.map(|b| *b), end.map(|b| *b))),
        other => Err(syn::Error::new_spanned(
            other,
            "expected inclusive range `min..=max`",
        )),
    }
}

fn prim_type_bits(p: PrimType) -> u8 {
    match p {
        PrimType::U8 => 0,
        PrimType::U16 => 1,
        PrimType::U32 => 2,
        PrimType::U64 => 3,
        PrimType::I8 => 4,
        PrimType::I16 => 5,
        PrimType::I32 => 6,
        PrimType::I64 => 7,
        PrimType::F32 => 8,
        PrimType::F64 => 9,
        PrimType::Bool => 10,
    }
}

fn prim_type_tokens(p: PrimType) -> TokenStream {
    match p {
        PrimType::U8 => quote! { u8 },
        PrimType::U16 => quote! { u16 },
        PrimType::U32 => quote! { u32 },
        PrimType::U64 => quote! { u64 },
        PrimType::I8 => quote! { i8 },
        PrimType::I16 => quote! { i16 },
        PrimType::I32 => quote! { i32 },
        PrimType::I64 => quote! { i64 },
        PrimType::F32 => quote! { f32 },
        PrimType::F64 => quote! { f64 },
        PrimType::Bool => quote! { bool },
    }
}

fn eval_as_i128(expr: &Expr) -> Option<i128> {
    match expr {
        Expr::Lit(syn::ExprLit {
            lit: syn::Lit::Int(n),
            ..
        }) => n.base10_parse::<i128>().ok(),
        Expr::Unary(syn::ExprUnary {
            op: syn::UnOp::Neg(_),
            expr,
            ..
        }) => Some(-eval_as_i128(expr)?),
        _ => None,
    }
}

fn eval_as_f64(expr: &Expr) -> Option<f64> {
    match expr {
        Expr::Lit(syn::ExprLit {
            lit: syn::Lit::Float(f),
            ..
        }) => f.base10_parse::<f64>().ok(),
        Expr::Lit(syn::ExprLit {
            lit: syn::Lit::Int(n),
            ..
        }) => n.base10_parse::<i128>().ok().map(|v| v as f64),
        Expr::Unary(syn::ExprUnary {
            op: syn::UnOp::Neg(_),
            expr,
            ..
        }) => Some(-eval_as_f64(expr)?),
        _ => None,
    }
}

fn constraints_bytes(kind: &FieldKind) -> [u8; 16] {
    let mut bytes = [0u8; 16];
    if let FieldKind::Primitive { prim, min, max, .. } = kind {
        match prim {
            PrimType::F32 => {
                if let Some(v) = min.as_ref().and_then(eval_as_f64) {
                    bytes[0..4].copy_from_slice(&(v as f32).to_le_bytes());
                }
                if let Some(v) = max.as_ref().and_then(eval_as_f64) {
                    bytes[4..8].copy_from_slice(&(v as f32).to_le_bytes());
                }
            }
            PrimType::F64 => {
                if let Some(v) = min.as_ref().and_then(eval_as_f64) {
                    bytes[0..8].copy_from_slice(&v.to_le_bytes());
                }
                if let Some(v) = max.as_ref().and_then(eval_as_f64) {
                    bytes[8..16].copy_from_slice(&v.to_le_bytes());
                }
            }
            PrimType::U8 | PrimType::Bool => {
                if let Some(v) = min.as_ref().and_then(eval_as_i128) {
                    bytes[0] = v as u8;
                }
                if let Some(v) = max.as_ref().and_then(eval_as_i128) {
                    bytes[1] = v as u8;
                }
            }
            PrimType::I8 => {
                if let Some(v) = min.as_ref().and_then(eval_as_i128) {
                    bytes[0] = v as i8 as u8;
                }
                if let Some(v) = max.as_ref().and_then(eval_as_i128) {
                    bytes[1] = v as i8 as u8;
                }
            }
            PrimType::U16 => {
                if let Some(v) = min.as_ref().and_then(eval_as_i128) {
                    bytes[0..2].copy_from_slice(&(v as u16).to_le_bytes());
                }
                if let Some(v) = max.as_ref().and_then(eval_as_i128) {
                    bytes[2..4].copy_from_slice(&(v as u16).to_le_bytes());
                }
            }
            PrimType::I16 => {
                if let Some(v) = min.as_ref().and_then(eval_as_i128) {
                    bytes[0..2].copy_from_slice(&(v as i16).to_le_bytes());
                }
                if let Some(v) = max.as_ref().and_then(eval_as_i128) {
                    bytes[2..4].copy_from_slice(&(v as i16).to_le_bytes());
                }
            }
            PrimType::U32 => {
                if let Some(v) = min.as_ref().and_then(eval_as_i128) {
                    bytes[0..4].copy_from_slice(&(v as u32).to_le_bytes());
                }
                if let Some(v) = max.as_ref().and_then(eval_as_i128) {
                    bytes[4..8].copy_from_slice(&(v as u32).to_le_bytes());
                }
            }
            PrimType::I32 => {
                if let Some(v) = min.as_ref().and_then(eval_as_i128) {
                    bytes[0..4].copy_from_slice(&(v as i32).to_le_bytes());
                }
                if let Some(v) = max.as_ref().and_then(eval_as_i128) {
                    bytes[4..8].copy_from_slice(&(v as i32).to_le_bytes());
                }
            }
            PrimType::U64 => {
                if let Some(v) = min.as_ref().and_then(eval_as_i128) {
                    bytes[0..8].copy_from_slice(&(v as u64).to_le_bytes());
                }
                if let Some(v) = max.as_ref().and_then(eval_as_i128) {
                    bytes[8..16].copy_from_slice(&(v as u64).to_le_bytes());
                }
            }
            PrimType::I64 => {
                if let Some(v) = min.as_ref().and_then(eval_as_i128) {
                    bytes[0..8].copy_from_slice(&(v as i64).to_le_bytes());
                }
                if let Some(v) = max.as_ref().and_then(eval_as_i128) {
                    bytes[8..16].copy_from_slice(&(v as i64).to_le_bytes());
                }
            }
        }
    } else if let FieldKind::Bytes { len, .. } = kind {
        bytes[0..2].copy_from_slice(&(*len as u16).to_le_bytes());
    }
    bytes
}

fn flags_byte(field: &FieldDef) -> u8 {
    let type_bits: u8 = match &field.kind {
        FieldKind::Primitive { prim, .. } => prim_type_bits(*prim),
        FieldKind::Enum { .. } => 11,
        FieldKind::Bytes { .. } => 12,
        FieldKind::Opaque { .. } => return 0,
    };
    let has_min: u8 = match &field.kind {
        FieldKind::Primitive { min, .. } if min.is_some() => 0b0000_0100,
        _ => 0,
    };
    let has_max: u8 = match &field.kind {
        FieldKind::Primitive { max, .. } if max.is_some() => 0b0000_1000,
        _ => 0,
    };
    let readonly: u8 = if field.readonly { 0b0000_0010 } else { 0 };
    (type_bits << 4) | has_max | has_min | readonly
}

// ============================================================================
// Code generation
// ============================================================================

fn generate(input: MacroInput) -> Result<TokenStream> {
    // Validate: every registry entry must have a matching struct.
    for entry in &input.registry.entries {
        let ty_name = entry.ty.segments.last().unwrap().ident.to_string();
        if !input.structs.iter().any(|s| s.name == ty_name) {
            return Err(syn::Error::new_spanned(
                &entry.ty,
                format!("no struct `{}` found in define_settings!", ty_name),
            ));
        }
    }

    // (struct_name, entity_group, first_id, leaf_count, start_idx_in_global_array)
    type StructMeta = (String, u8, u16, usize, usize);
    let mut meta_list: Vec<StructMeta> = Vec::new();
    let mut next_id: u16 = 1;
    let mut cumulative: usize = 0;

    for (group_idx, entry) in input.registry.entries.iter().enumerate() {
        let ty_name = entry.ty.segments.last().unwrap().ident.to_string();
        let s = input.structs.iter().find(|s| s.name == ty_name).unwrap();
        let leaf_count = s
            .fields
            .iter()
            .filter(|f| !matches!(f.kind, FieldKind::Opaque { .. }))
            .count();
        meta_list.push((ty_name, group_idx as u8, next_id, leaf_count, cumulative));
        next_id += leaf_count as u16;
        cumulative += leaf_count;
    }

    let total_descriptor_count = cumulative;

    // Generate global descriptor static (ordered by registry / entity_group)
    let mut all_descriptor_tokens: Vec<TokenStream> = Vec::new();
    for (ty_name, entity_group, first_id, _, _) in &meta_list {
        let s = input.structs.iter().find(|s| s.name == ty_name).unwrap();
        let struct_ident = &s.name;
        let mut current_id = *first_id;

        for field in &s.fields {
            if matches!(field.kind, FieldKind::Opaque { .. }) {
                continue;
            }
            let field_name = &field.name;
            let name_str = field_name.to_string();
            let id = current_id;
            current_id += 1;
            let flags = flags_byte(field);
            let cbs = constraints_bytes(&field.kind);

            let enum_variants_expr: TokenStream = match &field.kind {
                FieldKind::Enum { ty, .. } => quote! {
                    Some(<#ty as supren_protocol::ProtocolEnum>::variants)
                },
                _ => quote! { None },
            };

            all_descriptor_tokens.push(quote! {
                supren_protocol::SettingDescriptor {
                    id: #id,
                    name: #name_str,
                    entity_group: #entity_group,
                    flags: #flags,
                    field_offset: core::mem::offset_of!(#struct_ident, #field_name) as u16,
                    constraints: [#(#cbs),*],
                    enum_variants: #enum_variants_expr,
                }
            });
        }
    }

    let all_descriptors_static = quote! {
        static ALL_SETTING_DESCRIPTORS: [supren_protocol::SettingDescriptor; #total_descriptor_count] = [
            #(#all_descriptor_tokens),*
        ];
    };

    // Generate struct definitions + impls
    let mut struct_tokens: Vec<TokenStream> = Vec::new();
    for s in &input.structs {
        struct_tokens.push(generate_struct(s)?);
    }

    // Generate ProtocolSettings impls (each struct slices the global static)
    let mut protocol_impls: Vec<TokenStream> = Vec::new();
    for (ty_name, _group, _first_id, leaf_count, start_idx) in &meta_list {
        let struct_ident = format_ident!("{}", ty_name);
        let start = *start_idx;
        let end = start + leaf_count;
        let count = *leaf_count;
        protocol_impls.push(quote! {
            impl supren_protocol::ProtocolSettings for #struct_ident {
                const DESCRIPTOR_COUNT: usize = #count;
                fn settings() -> &'static [supren_protocol::SettingDescriptor] {
                    &ALL_SETTING_DESCRIPTORS[#start..#end]
                }
                fn groups() -> &'static [supren_protocol::GroupInfo] { &[] }
            }
        });
    }

    // Generate StorageEntity impls and AppCache
    let mut storage_impls: Vec<TokenStream> = Vec::new();
    let mut cache_fields: Vec<TokenStream> = Vec::new();
    let mut cache_defaults: Vec<TokenStream> = Vec::new();
    let mut storage_key: u16 = 1;

    for entry in &input.registry.entries {
        let ty = &entry.ty;
        let field_name = &entry.field_name;
        let instances = entry.instances;

        if instances == 1 {
            storage_impls.push(quote! {
                impl supren_protocol::storage::StorageEntity for #ty {
                    const STORAGE_KEY: u16 = #storage_key;
                }
            });
            cache_fields.push(quote! { pub #field_name: #ty });
            cache_defaults.push(quote! { #field_name: #ty::const_default() });
            storage_key += 1;
        } else {
            storage_impls.push(quote! {
                impl supren_protocol::storage::StorageEntity for #ty {
                    const STORAGE_KEY: u16 = #storage_key;
                    const IS_INSTANCED: bool = true;
                    const INSTANCE_COUNT: usize = #instances;
                }
            });
            let active_name = format_ident!("active_{}", field_name);
            cache_fields.push(quote! { pub #active_name: #ty });
            cache_defaults.push(quote! { #active_name: #ty::const_default() });
            storage_key += instances as u16;
        }
    }

    let app_cache = quote! {
        pub struct AppCache {
            #(#cache_fields),*
        }

        impl AppCache {
            pub fn const_default() -> Self {
                Self { #(#cache_defaults),* }
            }
        }

        impl Default for AppCache {
            fn default() -> Self { Self::const_default() }
        }
    };

    // Generate dispatch functions
    let dispatch = generate_dispatch(&input.registry)?;

    let registry_name = &input.registry.name;
    let registry_struct = quote! { pub struct #registry_name; };

    Ok(quote! {
        #(#struct_tokens)*
        #all_descriptors_static
        #(#protocol_impls)*
        #(#storage_impls)*
        #app_cache
        #registry_struct
        #dispatch
    })
}

fn generate_struct(s: &StructDef) -> Result<TokenStream> {
    let vis = &s.vis;
    let name = &s.name;

    let mut field_defs: Vec<TokenStream> = Vec::new();
    let mut default_inits: Vec<TokenStream> = Vec::new();
    let mut validation_stmts: Vec<TokenStream> = Vec::new();
    let mut setters: Vec<TokenStream> = Vec::new();

    for field in &s.fields {
        let fname = &field.name;

        let (field_type_ts, default_init_ts) = match &field.kind {
            FieldKind::Primitive { prim, default, .. } => {
                let ty_ts = prim_type_tokens(*prim);
                (ty_ts, quote! { #default })
            }
            FieldKind::Enum { ty, default } => (quote! { #ty }, quote! { #default }),
            FieldKind::Bytes { len, default_text } => {
                let text_bytes: Vec<u8> = default_text.bytes().collect();
                let actual_len = text_bytes.len().min(*len);
                let init = if actual_len == 0 {
                    quote! { [0u8; #len] }
                } else {
                    let tb = &text_bytes[..actual_len];
                    quote! {{
                        let mut arr = [0u8; #len];
                        let src: &[u8] = &[#(#tb),*];
                        let mut i = 0usize;
                        while i < src.len() { arr[i] = src[i]; i += 1; }
                        arr
                    }}
                };
                (quote! { [u8; #len] }, init)
            }
            FieldKind::Opaque { ty } => (quote! { #ty }, quote! { <#ty as Default>::default() }),
        };

        field_defs.push(quote! { pub #fname: #field_type_ts });
        default_inits.push(quote! { #fname: #default_init_ts });

        // Constrained non-readonly primitives get validate + setter
        if let FieldKind::Primitive { min, max, .. } = &field.kind {
            if !field.readonly {
                if let Some(mn) = min {
                    validation_stmts.push(quote! {
                        if validated.#fname < #mn { validated.#fname = #mn; }
                    });
                }
                if let Some(mx) = max {
                    validation_stmts.push(quote! {
                        if validated.#fname > #mx { validated.#fname = #mx; }
                    });
                }
                if min.is_some() || max.is_some() {
                    let setter_name = format_ident!("set_{}", fname);
                    let min_clamp = min
                        .as_ref()
                        .map(|mn| {
                            quote! {
                                if value < #mn { self.#fname = #mn; return; }
                            }
                        })
                        .unwrap_or_default();
                    let max_clamp = max
                        .as_ref()
                        .map(|mx| {
                            quote! {
                                if value > #mx { self.#fname = #mx; return; }
                            }
                        })
                        .unwrap_or_default();
                    setters.push(quote! {
                        pub fn #setter_name(&mut self, value: #field_type_ts) {
                            #min_clamp
                            #max_clamp
                            self.#fname = value;
                        }
                    });
                }
            }
        }
    }

    Ok(quote! {
        #[derive(
            Copy,
            Clone,
            Debug,
            serde::Serialize,
            serde::Deserialize,
            postcard::experimental::max_size::MaxSize,
        )]
        #[repr(C)]
        #vis struct #name {
            #(#field_defs),*
        }

        impl #name {
            pub fn const_default() -> Self {
                Self { #(#default_inits),* }
            }

            pub fn validate(&self) -> Self {
                let mut validated = self.clone();
                #(#validation_stmts)*
                validated
            }

            #(#setters)*
        }

        impl Default for #name {
            fn default() -> Self { Self::const_default() }
        }
    })
}

fn generate_dispatch(registry: &RegistryDef) -> Result<TokenStream> {
    // meta_list items need entity_group and name — rebuild from registry
    let mut get_arms: Vec<TokenStream> = Vec::new();
    let mut apply_fns: Vec<TokenStream> = Vec::new();

    for (group_idx, entry) in registry.entries.iter().enumerate() {
        let ty = &entry.ty;
        let field_name = &entry.field_name;
        let group_idx = group_idx as u8;
        let instances = entry.instances;

        let cache_field = if instances == 1 {
            quote! { cache.#field_name }
        } else {
            let active_name = format_ident!("active_{}", field_name);
            quote! { cache.#active_name }
        };

        get_arms.push(quote! {
            #group_idx => {
                let offset = desc.field_offset as usize;
                let dt = desc.data_type();
                let size = dt.size().unwrap_or_else(|| desc.bytes_len() as usize);
                let base = &#cache_field as *const #ty as *const u8;
                let bytes = unsafe { core::slice::from_raw_parts(base.add(offset), size) };
                supren_protocol::EntityValue::from_bytes(dt, bytes)
            }
        });

        let apply_fn_name = format_ident!("apply_{}_setting", field_name);
        apply_fns.push(quote! {
            pub fn #apply_fn_name(id: u16, bytes: &[u8], target: &mut #ty) -> bool {
                let desc = match find_setting_descriptor(id) {
                    Some(d) if d.entity_group == #group_idx => d,
                    _ => return false,
                };
                let offset = desc.field_offset as usize;
                let dt = desc.data_type();
                let size = dt.size().unwrap_or_else(|| desc.bytes_len() as usize);
                let size = size.min(bytes.len());
                if size > 0 {
                    unsafe {
                        let dest = (target as *mut #ty as *mut u8).add(offset);
                        core::ptr::copy_nonoverlapping(bytes.as_ptr(), dest, size);
                    }
                }
                true
            }
        });
    }

    Ok(quote! {
        pub fn find_setting_descriptor(id: u16) -> Option<&'static supren_protocol::SettingDescriptor> {
            ALL_SETTING_DESCRIPTORS.iter().find(|d| d.id == id)
        }

        pub fn all_setting_descriptors() -> &'static [supren_protocol::SettingDescriptor] {
            &ALL_SETTING_DESCRIPTORS
        }

        pub fn dispatch_get<'a>(id: u16, cache: &'a AppCache) -> Option<supren_protocol::EntityValue<'a>> {
            let desc = find_setting_descriptor(id)?;
            match desc.entity_group {
                #(#get_arms)*
                _ => None,
            }
        }

        pub fn validate_setting(id: u16, bytes: &[u8]) -> Result<(), &'static str> {
            let desc = find_setting_descriptor(id).ok_or("unknown setting id")?;
            desc.validate_bytes(bytes)
        }

        #(#apply_fns)*
    })
}
