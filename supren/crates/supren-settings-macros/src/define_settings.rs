/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use proc_macro2::{TokenStream, TokenTree};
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

pub(crate) struct MacroInput {
    pub(crate) structs: Vec<StructDef>,
    pub(crate) extra_impls: Vec<TokenStream>,
    pub(crate) registry: RegistryDef,
}

pub(crate) struct StructDef {
    pub(crate) vis: Visibility,
    pub(crate) name: Ident,
    pub(crate) fields: Vec<FieldDef>,
}

pub(crate) struct FieldDef {
    pub(crate) readonly: bool,
    pub(crate) name: Ident,
    pub(crate) spec: FieldSpec,
}

#[allow(clippy::large_enum_variant)]
pub(crate) enum FieldSpec {
    Primitive {
        prim: PrimType,
        default: Expr,
        /// Per-element increment: element i gets `default + i * step`.
        /// None means all elements share the same default.
        step: Option<usize>,
        min: Option<Expr>,
        max: Option<Expr>,
        /// On-device editor increment (`by N`); u16 only.
        edit_step: Option<u16>,
    },
    Enum {
        ty: Path,
        default: Expr,
    },
    Bytes {
        len: usize,
        default_text: String,
    },
    /// Nested external struct — leaf fields described recursively for offsets/descriptors.
    Nested {
        ty: Path,
        fields: Vec<FieldDef>,
    },
    /// Fixed-size array of an external struct type.
    /// `count` is the literal value used for codegen iteration.
    /// `count_ts` is the token stream for the field type (may be a const name).
    Array {
        elem_ty: Path,
        count: usize,
        count_ts: TokenStream,
        fields: Vec<FieldDef>,
    },
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum PrimType {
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

pub(crate) struct RegistryDef {
    pub(crate) entries: Vec<RegistryEntry>,
}

pub(crate) struct RegistryEntry {
    pub(crate) field_name: Ident,
    pub(crate) ty: Path,
    /// Numeric instance count if known at macro-expansion time; 0 means const-only (unknown).
    /// Multi-instance entries (is_multi=true) use a separate auto-generated _SelectionState
    /// to track the active index, instead of a field in a user-defined struct.
    pub(crate) instances: usize,
    /// Token stream for the instance count expression (e.g. `64` or `NUM_PROFILES`).
    pub(crate) instances_ts: TokenStream,
}

// ============================================================================
// Leaf descriptor info — flattened view of all leaves in a struct
// ============================================================================

/// A path segment in a leaf's full path from the struct root.
#[derive(Clone)]
pub(crate) enum PathSegment {
    Field(Ident),
    ArrayElem {
        field: Ident,
        elem_ty: Path,
        index: usize,
    },
}

pub(crate) struct LeafInfo {
    pub(crate) path: Vec<PathSegment>,
    pub(crate) readonly: bool,
    pub(crate) spec: LeafSpec,
}

#[allow(clippy::large_enum_variant)]
pub(crate) enum LeafSpec {
    Primitive {
        prim: PrimType,
        min: Option<Expr>,
        max: Option<Expr>,
        edit_step: Option<u16>,
    },
    Enum {
        ty: Path,
    },
    Bytes {
        len: usize,
        is_utf8: bool,
    },
}

// ============================================================================
// Parse
// ============================================================================

impl Parse for MacroInput {
    fn parse(input: ParseStream) -> Result<Self> {
        let mut structs = Vec::new();
        let mut extra_impls = Vec::new();
        let mut registry_def: Option<RegistryDef> = None;

        while !input.is_empty() {
            if input.peek(Token![impl]) {
                extra_impls.push(parse_extra_impl(input)?);
                continue;
            }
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
        Ok(MacroInput {
            structs,
            extra_impls,
            registry,
        })
    }
}

fn parse_extra_impl(input: ParseStream) -> Result<TokenStream> {
    input.parse::<Token![impl]>()?;
    let mut before_brace = TokenStream::new();
    while !input.peek(syn::token::Brace) {
        if input.is_empty() {
            return Err(input.error("expected `{` in impl block"));
        }
        let tt: TokenTree = input.parse()?;
        before_brace.extend(core::iter::once(tt));
    }
    let body;
    syn::braced!(body in input);
    let body_tokens: TokenStream = body.parse()?;
    Ok(quote! { impl #before_brace { #body_tokens } })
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
            fields.push(parse_field_def(&content)?);
            if content.peek(Token![,]) {
                content.parse::<Token![,]>()?;
            }
        }

        Ok(StructDef { vis, name, fields })
    }
}

pub(crate) fn parse_field_def(input: ParseStream) -> Result<FieldDef> {
    let attrs = input.call(syn::Attribute::parse_outer)?;
    let mut readonly = false;
    for attr in &attrs {
        if attr.path().is_ident("readonly") {
            readonly = true;
        }
    }
    let _vis: Visibility = input.parse()?;
    let name: Ident = input.parse()?;
    input.parse::<Token![:]>()?;
    let spec = parse_field_spec(input)?;
    Ok(FieldDef {
        readonly,
        name,
        spec,
    })
}

fn parse_field_spec(input: ParseStream) -> Result<FieldSpec> {
    if input.peek(syn::token::Bracket) {
        let bracket_content;
        syn::bracketed!(bracket_content in input);
        let elem_ty_path: Path = bracket_content.parse()?;
        bracket_content.parse::<Token![;]>()?;
        // Count: either a literal `4`, or `MY_CONST = 4` (const name for the type, literal for codegen).
        let (len, count_ts): (usize, TokenStream) = if bracket_content.peek(syn::LitInt) {
            let n: syn::LitInt = bracket_content.parse()?;
            let v = n.base10_parse()?;
            (v, quote! { #n })
        } else {
            let const_path: syn::Path = bracket_content.parse()?;
            bracket_content.parse::<Token![=]>().map_err(|_| {
                syn::Error::new_spanned(
                    &const_path,
                    "non-literal count requires `CONST_NAME = literal_value`",
                )
            })?;
            let hint: syn::LitInt = bracket_content.parse()?;
            let v = hint.base10_parse()?;
            (v, quote! { #const_path })
        };

        if elem_ty_path.is_ident("u8") {
            // Bytes: [u8; N] = "default text"
            input.parse::<Token![=]>()?;
            let text_lit: syn::LitStr = input.parse()?;
            return Ok(FieldSpec::Bytes {
                len,
                default_text: text_lit.value(),
            });
        } else {
            // Array of external struct: [ElemTy; N] { template_fields... }
            let content;
            syn::braced!(content in input);
            let mut fields = Vec::new();
            while !content.is_empty() {
                fields.push(parse_field_def(&content)?);
                if content.peek(Token![,]) {
                    content.parse::<Token![,]>()?;
                }
            }
            return Ok(FieldSpec::Array {
                elem_ty: elem_ty_path,
                count: len,
                count_ts,
                fields,
            });
        }
    }

    let ty: Type = input.parse()?;

    // Nested struct: TypeName { fields... }
    if input.peek(syn::token::Brace) {
        let ty_path = type_to_path(ty)?;
        let content;
        syn::braced!(content in input);
        let mut fields = Vec::new();
        while !content.is_empty() {
            fields.push(parse_field_def(&content)?);
            if content.peek(Token![,]) {
                content.parse::<Token![,]>()?;
            }
        }
        return Ok(FieldSpec::Nested {
            ty: ty_path,
            fields,
        });
    }

    // Leaf: = default [step N] [in min..=max] [by N]
    if let Some(prim) = primitive_type(&ty) {
        input.parse::<Token![=]>()?;
        let default: Expr = input.parse()?;
        let step = if input.peek(syn::Ident) {
            let fork = input.fork();
            let id: syn::Ident = fork.parse()?;
            if id == "step" {
                input.parse::<syn::Ident>()?; // consume "step"
                let n: syn::LitInt = input.parse()?;
                Some(n.base10_parse::<usize>()?)
            } else {
                None
            }
        } else {
            None
        };
        let (min, max) = if input.peek(Token![in]) {
            input.parse::<Token![in]>()?;
            decompose_range(input.parse::<Expr>()?)?
        } else {
            (None, None)
        };
        let edit_step = if input.peek(syn::Ident) && input.fork().parse::<syn::Ident>()? == "by" {
            let by: syn::Ident = input.parse()?;
            if prim != PrimType::U16 {
                return Err(syn::Error::new(by.span(), "`by` is only supported on u16"));
            }
            Some(input.parse::<syn::LitInt>()?.base10_parse::<u16>()?)
        } else {
            None
        };
        return Ok(FieldSpec::Primitive {
            prim,
            default,
            step,
            min,
            max,
            edit_step,
        });
    }

    // Enum: TypePath = DefaultExpr
    let path = type_to_path(ty)?;
    input.parse::<Token![=]>()?;
    let default: Expr = input.parse()?;
    Ok(FieldSpec::Enum { ty: path, default })
}

impl Parse for RegistryDef {
    fn parse(input: ParseStream) -> Result<Self> {
        let kw: Ident = input.parse()?;
        if kw != "registry" {
            return Err(syn::Error::new(kw.span(), "expected `registry`"));
        }
        // Optional name — parsed and discarded; kept for syntax compatibility but unused.
        if !input.peek(syn::token::Brace) {
            let _: Ident = input.parse()?;
        }

        let content;
        syn::braced!(content in input);

        let mut entries = Vec::new();
        while !content.is_empty() {
            entries.push(content.parse::<RegistryEntry>()?);
            if content.peek(Token![,]) {
                content.parse::<Token![,]>()?;
            }
        }
        Ok(RegistryDef { entries })
    }
}

impl Parse for RegistryEntry {
    fn parse(input: ParseStream) -> Result<Self> {
        let field_name: Ident = input.parse()?;
        input.parse::<Token![:]>()?;
        let ty: Path = input.parse()?;
        let (instances, instances_ts) = if input.peek(syn::token::Bracket) {
            let bracket_content;
            syn::bracketed!(bracket_content in input);
            if bracket_content.peek(syn::LitInt) {
                // Plain literal: Profile[64]
                let n: syn::LitInt = bracket_content.parse()?;
                let v = n.base10_parse::<usize>()?;
                (v, quote! { #n })
            } else {
                // Const name only:  Profile[NUM_PROFILES]
                // or legacy hint:   Profile[NUM_PROFILES = 64]
                let const_path: syn::Path = bracket_content.parse()?;
                if bracket_content.peek(Token![=]) {
                    // Keep legacy hint form for backward compat during migration
                    bracket_content.parse::<Token![=]>()?;
                    let hint: syn::LitInt = bracket_content.parse()?;
                    let v = hint.base10_parse::<usize>()?;
                    (v, quote! { #const_path })
                } else {
                    // Pure const — count unknown at macro time; reserve 256 storage key slots
                    (0usize, quote! { #const_path })
                }
            }
        } else {
            (1usize, quote! { 1usize })
        };
        // Consume (and ignore) a trailing `indexed_by(...)` if present, for backward compat.
        if input.peek(syn::Ident) {
            let fork = input.fork();
            let kw: syn::Ident = fork.parse()?;
            if kw == "indexed_by" {
                input.parse::<syn::Ident>()?;
                let _drop;
                syn::parenthesized!(_drop in input);
                let _: TokenStream = _drop.parse()?;
            }
        }
        Ok(RegistryEntry {
            field_name,
            ty,
            instances,
            instances_ts,
        })
    }
}

// ============================================================================
// Helpers — type classification
// ============================================================================

pub(crate) fn primitive_type(ty: &Type) -> Option<PrimType> {
    if let Type::Path(tp) = ty
        && tp.qself.is_none()
        && tp.path.segments.len() == 1
    {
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
    None
}

pub(crate) fn type_to_path(ty: Type) -> Result<Path> {
    match ty {
        Type::Path(tp) => Ok(tp.path),
        other => Err(syn::Error::new_spanned(other, "expected a type path")),
    }
}

pub(crate) fn decompose_range(range: Expr) -> Result<(Option<Expr>, Option<Expr>)> {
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

pub(crate) fn prim_type_bits(p: PrimType) -> u8 {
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

pub(crate) fn prim_type_tokens(p: PrimType) -> TokenStream {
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

pub(crate) fn eval_as_i128(expr: &Expr) -> Option<i128> {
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

pub(crate) fn eval_as_f64(expr: &Expr) -> Option<f64> {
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

// ============================================================================
// Validation — macro-time checks on field specs
// ============================================================================

pub(crate) fn validate_struct_fields(fields: &[FieldDef]) -> Result<()> {
    for f in fields {
        validate_spec(&f.spec, None)?;
    }
    Ok(())
}

fn validate_spec(spec: &FieldSpec, array_count: Option<usize>) -> Result<()> {
    match spec {
        FieldSpec::Primitive {
            default, step, max, ..
        } => {
            if let (Some(count), Some(step)) = (array_count, step)
                && let (Some(base), Some(max_val)) =
                    (eval_as_i128(default), max.as_ref().and_then(eval_as_i128))
            {
                let last = base + (count as i128 - 1) * (*step as i128);
                if last > max_val {
                    return Err(syn::Error::new_spanned(
                        default,
                        format!(
                            "step {step} with {count} elements: last element default {last} exceeds max {max_val}"
                        ),
                    ));
                }
            }
            Ok(())
        }
        FieldSpec::Nested { fields, .. } => {
            for f in fields {
                validate_spec(&f.spec, array_count)?;
            }
            Ok(())
        }
        FieldSpec::Array { count, fields, .. } => {
            for f in fields {
                validate_spec(&f.spec, Some(*count))?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

// ============================================================================
// Leaf flattening
// ============================================================================

pub(crate) fn collect_leaves(field: &FieldDef) -> Vec<LeafInfo> {
    let path = vec![PathSegment::Field(field.name.clone())];
    collect_spec_leaves(path, field.readonly, &field.spec)
}

pub(crate) fn collect_spec_leaves(
    path: Vec<PathSegment>,
    readonly: bool,
    spec: &FieldSpec,
) -> Vec<LeafInfo> {
    match spec {
        FieldSpec::Primitive {
            prim,
            min,
            max,
            edit_step,
            ..
        } => vec![LeafInfo {
            path,
            readonly,
            spec: LeafSpec::Primitive {
                prim: *prim,
                min: min.clone(),
                max: max.clone(),
                edit_step: *edit_step,
            },
        }],
        FieldSpec::Enum { ty, .. } => vec![LeafInfo {
            path,
            readonly,
            spec: LeafSpec::Enum { ty: ty.clone() },
        }],
        FieldSpec::Bytes { len, .. } => vec![LeafInfo {
            path,
            readonly,
            // Fields declared with [u8; N] = "..." syntax are display strings — enforce UTF-8.
            spec: LeafSpec::Bytes {
                len: *len,
                is_utf8: true,
            },
        }],
        FieldSpec::Nested { fields, .. } => fields
            .iter()
            .flat_map(|child| {
                let mut child_path = path.clone();
                child_path.push(PathSegment::Field(child.name.clone()));
                collect_spec_leaves(child_path, child.readonly, &child.spec)
            })
            .collect(),
        FieldSpec::Array {
            elem_ty,
            count,
            fields,
            ..
        } => {
            // The last segment is Field(array_field_name); replace with ArrayElem per element.
            let array_field = match path.last() {
                Some(PathSegment::Field(id)) => id.clone(),
                _ => panic!("array field must follow plain field segments"),
            };
            let prefix = path[..path.len() - 1].to_vec();
            let mut result = Vec::new();

            for i in 0..*count {
                let mut elem_base = prefix.clone();
                elem_base.push(PathSegment::ArrayElem {
                    field: array_field.clone(),
                    elem_ty: elem_ty.clone(),
                    index: i,
                });
                for child in fields {
                    let mut child_path = elem_base.clone();
                    child_path.push(PathSegment::Field(child.name.clone()));
                    result.extend(collect_spec_leaves(child_path, child.readonly, &child.spec));
                }
            }
            result
        }
    }
}

// ============================================================================
// Descriptor helpers — work on LeafInfo
// ============================================================================

pub(crate) fn leaf_flags_byte(leaf: &LeafInfo) -> u8 {
    let type_bits: u8 = match &leaf.spec {
        LeafSpec::Primitive { prim, .. } => prim_type_bits(*prim),
        LeafSpec::Enum { .. } => 11,
        LeafSpec::Bytes { .. } => 12,
    };
    let has_min: u8 = if matches!(&leaf.spec, LeafSpec::Primitive { min, .. } if min.is_some()) {
        0b0000_0100
    } else {
        0
    };
    let has_max: u8 = if matches!(&leaf.spec, LeafSpec::Primitive { max, .. } if max.is_some()) {
        0b0000_1000
    } else {
        0
    };
    let readonly: u8 = if leaf.readonly { 0b0000_0010 } else { 0 };
    let utf8: u8 = if matches!(&leaf.spec, LeafSpec::Bytes { is_utf8: true, .. }) {
        0b0000_0001
    } else {
        0
    };
    (type_bits << 4) | has_max | has_min | readonly | utf8
}

pub(crate) fn leaf_constraints_bytes(leaf: &LeafInfo) -> [u8; 16] {
    let mut bytes = [0u8; 16];
    match &leaf.spec {
        LeafSpec::Primitive {
            prim,
            min,
            max,
            edit_step,
        } => match prim {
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
                if let Some(step) = edit_step {
                    bytes[4..6].copy_from_slice(&step.to_le_bytes());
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
        },
        LeafSpec::Bytes { len, .. } => {
            bytes[0..2].copy_from_slice(&(*len as u16).to_le_bytes());
        }
        LeafSpec::Enum { .. } => {}
    }
    bytes
}

// ============================================================================
// Path helpers — name strings, access tokens, offset expressions
// ============================================================================

pub(crate) fn leaf_name_str(path: &[PathSegment]) -> String {
    let mut parts: Vec<String> = Vec::new();
    for seg in path {
        match seg {
            PathSegment::Field(id) => parts.push(id.to_string()),
            PathSegment::ArrayElem { field, index, .. } => {
                parts.push(format!("{}[{}]", field, index));
            }
        }
    }
    parts.join(".")
}

/// Token stream for field access: `field_a.field_b.arr[0].field_c`
/// Prepend `self.` or `validated.` at call site.
pub(crate) fn path_access_ts(path: &[PathSegment]) -> TokenStream {
    if path.is_empty() {
        return quote! {};
    }
    let mut parts: Vec<TokenStream> = Vec::new();
    for seg in path {
        match seg {
            PathSegment::Field(id) => parts.push(quote! { #id }),
            PathSegment::ArrayElem { field, index, .. } => parts.push(quote! { #field[#index] }),
        }
    }
    let first = &parts[0];
    let rest = &parts[1..];
    quote! { #first #(.#rest)* }
}

/// Byte-offset expression for a leaf, as `u16`.
/// For arrays uses: `offset_of!(Struct, arr_path) + i * size_of::<ElemTy>() + offset_of!(ElemTy, inner_path)`
pub(crate) fn generate_leaf_offset(struct_ident: &Ident, path: &[PathSegment]) -> TokenStream {
    let array_pos = path
        .iter()
        .position(|s| matches!(s, PathSegment::ArrayElem { .. }));

    if let Some(arr_pos) = array_pos {
        let prefix_idents: Vec<Ident> = path[..arr_pos]
            .iter()
            .map(|s| match s {
                PathSegment::Field(id) => id.clone(),
                PathSegment::ArrayElem { .. } => panic!("nested arrays not supported"),
            })
            .collect();

        let (array_field, elem_ty, index) = match &path[arr_pos] {
            PathSegment::ArrayElem {
                field,
                elem_ty,
                index,
            } => (field, elem_ty, *index),
            _ => unreachable!(),
        };

        let suffix_idents: Vec<Ident> = path[arr_pos + 1..]
            .iter()
            .map(|s| match s {
                PathSegment::Field(id) => id.clone(),
                PathSegment::ArrayElem { .. } => panic!("nested arrays not supported"),
            })
            .collect();

        // offset_of!(Struct, prefix.arr_field)
        let arr_path_idents: Vec<Ident> = prefix_idents
            .iter()
            .chain(std::iter::once(array_field))
            .cloned()
            .collect();

        let base_offset = quote! {
            core::mem::offset_of!(#struct_ident, #(#arr_path_idents).*)
        };

        let elem_inner_offset = if suffix_idents.is_empty() {
            quote! { 0usize }
        } else {
            quote! { core::mem::offset_of!(#elem_ty, #(#suffix_idents).*) }
        };

        quote! {
            (#base_offset + #index * core::mem::size_of::<#elem_ty>() + #elem_inner_offset) as u16
        }
    } else {
        let path_idents: Vec<Ident> = path
            .iter()
            .map(|s| match s {
                PathSegment::Field(id) => id.clone(),
                PathSegment::ArrayElem { .. } => unreachable!(),
            })
            .collect();
        quote! {
            core::mem::offset_of!(#struct_ident, #(#path_idents).*) as u16
        }
    }
}

// ============================================================================
// Code generation — default expressions
// ============================================================================

/// Default expression for a field spec when generating element `elem_idx` of an array.
/// Primitives with `step` use `default + elem_idx * step`; without step, same default for all.
/// Pass `elem_idx = 0` for non-array contexts.
pub(crate) fn spec_default_for_elem(spec: &FieldSpec, elem_idx: usize) -> TokenStream {
    match spec {
        FieldSpec::Primitive { default, step, .. } => {
            let offset = elem_idx * step.unwrap_or(0);
            if offset == 0 {
                quote! { #default }
            } else {
                let offset_lit = proc_macro2::Literal::usize_unsuffixed(offset);
                quote! { #default + #offset_lit }
            }
        }
        FieldSpec::Enum { default, .. } => quote! { #default },
        FieldSpec::Bytes { len, default_text } => {
            let text_bytes: Vec<u8> = default_text.bytes().collect();
            let actual_len = text_bytes.len().min(*len);
            if actual_len == 0 {
                quote! { [0u8; #len] }
            } else {
                let tb = &text_bytes[..actual_len];
                quote! {{
                    let mut arr = [0u8; #len];
                    let src = [#(#tb),*];
                    let mut i = 0usize;
                    while i < src.len() { arr[i] = src[i]; i += 1; }
                    arr
                }}
            }
        }
        FieldSpec::Nested { ty, fields } => {
            let inits = fields.iter().map(|f| {
                let name = &f.name;
                let val = spec_default_for_elem(&f.spec, elem_idx);
                quote! { #name: #val }
            });
            // Use turbofish (::< >) when the path has generic args to avoid
            // expression-context ambiguity with `<` as comparison operator.
            let ty_expr = path_as_expr_turbofish(ty);
            quote! { #ty_expr { #(#inits),* } }
        }
        FieldSpec::Array {
            elem_ty,
            count,
            fields,
            ..
        } => {
            let elems = (0..*count).map(|i| {
                let inits = fields.iter().map(|f| {
                    let name = &f.name;
                    let val = spec_default_for_elem(&f.spec, i);
                    quote! { #name: #val }
                });
                quote! { #elem_ty { #(#inits),* } }
            });
            quote! { [#(#elems),*] }
        }
    }
}

pub(crate) fn spec_default_expr(spec: &FieldSpec) -> TokenStream {
    spec_default_for_elem(spec, 0)
}

/// Convert a path to turbofish form for use in expression (struct-init) context.
/// `Foo<A, B>` → `Foo::<A, B>` to avoid `<` being parsed as comparison.
/// Paths without generic args are returned unchanged.
pub(crate) fn path_as_expr_turbofish(path: &syn::Path) -> TokenStream {
    let mut p = path.clone();
    for seg in p.segments.iter_mut() {
        if let syn::PathArguments::AngleBracketed(ref mut ab) = seg.arguments {
            ab.colon2_token = Some(Default::default());
        }
    }
    quote! { #p }
}

pub(crate) fn spec_field_type(spec: &FieldSpec) -> TokenStream {
    match spec {
        FieldSpec::Primitive { prim, .. } => prim_type_tokens(*prim),
        FieldSpec::Enum { ty, .. } => quote! { #ty },
        FieldSpec::Bytes { len, .. } => quote! { [u8; #len] },
        FieldSpec::Nested { ty, .. } => quote! { #ty },
        FieldSpec::Array {
            elem_ty, count_ts, ..
        } => quote! { [#elem_ty; #count_ts] },
    }
}

// ============================================================================
// Code generation — main
// ============================================================================

/// Collect `const _: () = assert!(COUNT_TS == literal)` tokens for every Array spec
/// that used the `[T; CONST_NAME = literal]` form, so a mismatch is caught with a clear error.
pub(crate) fn collect_count_assertions(fields: &[FieldDef]) -> Vec<TokenStream> {
    let mut out = Vec::new();
    for f in fields {
        collect_spec_count_assertions(&f.spec, &mut out);
    }
    out
}

fn collect_spec_count_assertions(spec: &FieldSpec, out: &mut Vec<TokenStream>) {
    match spec {
        FieldSpec::Array {
            count,
            count_ts,
            fields,
            ..
        } => {
            let lit = proc_macro2::Literal::usize_unsuffixed(*count);
            out.push(quote! {
                const _: () = assert!(
                    #count_ts == #lit,
                    "array count hint in define_settings! does not match the constant value; update the literal"
                );
            });
            for f in fields {
                collect_spec_count_assertions(&f.spec, out);
            }
        }
        FieldSpec::Nested { fields, .. } => {
            for f in fields {
                collect_spec_count_assertions(&f.spec, out);
            }
        }
        _ => {}
    }
}

// ============================================================================
// Naming helpers and schema hash
// ============================================================================

pub(crate) fn to_screaming_snake(s: &str) -> String {
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('_');
        }
        for u in c.to_uppercase() {
            out.push(u);
        }
    }
    out
}

pub(crate) fn fnv1a_feed(hash: &mut u32, byte: u8) {
    *hash ^= byte as u32;
    *hash = hash.wrapping_mul(0x01000193);
}

/// FNV-1a hash of all descriptor data — IDs, entity groups, flags, constraints, names.
/// Computed at macro expansion time so the result is a compile-time constant.
fn compute_schema_hash(
    meta_list: &[(String, u8, u16, usize, usize)],
    structs: &[StructDef],
) -> u32 {
    let mut hash: u32 = 0x811c9dc5;
    for (ty_name, entity_group, first_id, ..) in meta_list {
        let s = structs.iter().find(|s| s.name == ty_name).unwrap();
        let mut current_id = *first_id;
        for field in &s.fields {
            for leaf in collect_leaves(field) {
                let id = current_id;
                current_id += 1;
                let flags = leaf_flags_byte(&leaf);
                let cbs = leaf_constraints_bytes(&leaf);
                let name_str = leaf_name_str(&leaf.path);
                fnv1a_feed(&mut hash, (id & 0xFF) as u8);
                fnv1a_feed(&mut hash, (id >> 8) as u8);
                fnv1a_feed(&mut hash, *entity_group);
                fnv1a_feed(&mut hash, flags);
                for &b in &cbs {
                    fnv1a_feed(&mut hash, b);
                }
                fnv1a_feed(&mut hash, name_str.len().min(255) as u8);
                for b in name_str.bytes() {
                    fnv1a_feed(&mut hash, b);
                }
            }
        }
    }
    hash
}

fn generate(input: MacroInput) -> Result<TokenStream> {
    // Macro-time validation: step overflow, etc.
    for s in &input.structs {
        validate_struct_fields(&s.fields)?;
    }

    for entry in &input.registry.entries {
        let ty_name = entry.ty.segments.last().unwrap().ident.to_string();
        if !input.structs.iter().any(|s| s.name == ty_name) {
            return Err(syn::Error::new_spanned(
                &entry.ty,
                format!("no struct `{}` found in define_settings!", ty_name),
            ));
        }
    }

    type StructMeta = (String, u8, u16, usize, usize);
    // Collect multi-instance entries — these get a field in _SelectionState
    let multi_entries: Vec<&RegistryEntry> = input
        .registry
        .entries
        .iter()
        .filter(|e| e.instances != 1)
        .collect();
    let selection_group_idx: u8 = input.registry.entries.len() as u8;

    let mut meta_list: Vec<StructMeta> = Vec::new();
    let mut next_id: u16 = 1;
    let mut cumulative: usize = 0;

    for (group_idx, entry) in input.registry.entries.iter().enumerate() {
        let ty_name = entry.ty.segments.last().unwrap().ident.to_string();
        let s = input.structs.iter().find(|s| s.name == ty_name).unwrap();
        let leaf_count: usize = s.fields.iter().map(|f| collect_leaves(f).len()).sum();
        meta_list.push((ty_name, group_idx as u8, next_id, leaf_count, cumulative));
        next_id += leaf_count as u16;
        cumulative += leaf_count;
    }

    // _SelectionState has one u8 field per multi-instance registry entry.
    let selection_leaf_count = multi_entries.len();
    let selection_first_id = next_id;
    let selection_cumulative = cumulative;
    next_id += selection_leaf_count as u16;
    cumulative += selection_leaf_count;

    // Pre-compute selection group constants used in ProtocolSettings impls and descriptor tokens.
    let selection_n_fields_lit = proc_macro2::Literal::usize_unsuffixed(selection_leaf_count);
    let _sel_group_idx = selection_group_idx; // used only in generate_dispatch
    let _sel_first_id = selection_first_id; // reserved for future schema hash extension
    let sel_cumul = selection_cumulative;
    let sel_end = sel_cumul + selection_leaf_count;

    let total_descriptor_count = cumulative;

    // Setting ID constants for single-leaf fields (usable by callers without string comparisons)
    let mut id_constants: Vec<TokenStream> = Vec::new();
    for (ty_name, _, first_id, _, _) in &meta_list {
        let s = input.structs.iter().find(|s| s.name == ty_name).unwrap();
        let struct_prefix = to_screaming_snake(ty_name);
        let mut current_id = *first_id;
        for field in &s.fields {
            let leaves = collect_leaves(field);
            if leaves.len() == 1 {
                let field_upper = field.name.to_string().to_uppercase();
                let const_ident =
                    format_ident!("{}_{}_{}", struct_prefix, field_upper, "SETTING_ID");
                id_constants.push(quote! { pub const #const_ident: u16 = #current_id; });
            }
            current_id += leaves.len() as u16;
        }
    }
    // ID constants for _SelectionState fields (one per multi-instance entry)
    for (id_offset, entry) in multi_entries.iter().enumerate() {
        let sel_id = selection_first_id + id_offset as u16;
        let fname_upper = entry.field_name.to_string().to_uppercase();
        let const_ident = format_ident!("SELECTION_STATE_{}_SETTING_ID", fname_upper);
        id_constants.push(quote! { pub const #const_ident: u16 = #sel_id; });
    }

    // Schema hash: FNV-1a over all descriptor data, computed at macro expansion time
    let schema_hash = compute_schema_hash(&meta_list, &input.structs);
    let schema_hash_const = quote! { pub const SCHEMA_HASH: u32 = #schema_hash; };

    // Global descriptor static — user entities + _SelectionState
    let mut all_descriptor_tokens: Vec<TokenStream> = Vec::new();
    for (ty_name, entity_group, first_id, _, _) in &meta_list {
        let s = input.structs.iter().find(|s| s.name == ty_name).unwrap();
        let struct_ident = &s.name;
        let mut current_id = *first_id;

        for field in &s.fields {
            for leaf in collect_leaves(field) {
                let id = current_id;
                current_id += 1;
                let flags = leaf_flags_byte(&leaf);
                let cbs = leaf_constraints_bytes(&leaf);
                let name_str = leaf_name_str(&leaf.path);
                let offset_ts = generate_leaf_offset(struct_ident, &leaf.path);

                let enum_variants_expr: TokenStream = match &leaf.spec {
                    LeafSpec::Enum { ty } => quote! {
                        Some(<#ty as supren_protocol::ProtocolEnum>::VARIANTS)
                    },
                    _ => quote! { None },
                };

                all_descriptor_tokens.push(quote! {
                    supren_protocol::SettingDescriptor {
                        id: #id,
                        name: #name_str,
                        entity_group: #entity_group,
                        flags: #flags,
                        field_offset: #offset_ts,
                        constraints: [#(#cbs),*],
                        enum_variants: #enum_variants_expr,
                    }
                });
            }
        }
    }
    // _SelectionState descriptors: one u8 field per multi-instance entry.
    // flags = 0x08 (has_max); constraint c[1] = count-1 (evaluated at Rust compile time).
    for (slot_idx, entry) in multi_entries.iter().enumerate() {
        {
            let sel_id = selection_first_id + slot_idx as u16;
            let name_str = entry.field_name.to_string();
            let slot_idx_lit = slot_idx as u16;
            let instances_ts = &entry.instances_ts;
            let ty = &entry.ty;
            all_descriptor_tokens.push(quote! {
                supren_protocol::SettingDescriptor {
                    id: #sel_id,
                    name: #name_str,
                    entity_group: #selection_group_idx,
                    flags: 0x08u8, // has_max
                    field_offset: #slot_idx_lit,
                    constraints: const {
                        let mut c = [0u8; 16];
                        // max = INSTANCE_COUNT - 1, evaluated by Rust compiler
                        c[1] = (<#ty as supren_protocol::storage::StorageEntity>::INSTANCE_COUNT as u8)
                            .wrapping_sub(1);
                        // Suppress unused warning when instances_ts is a literal
                        let _ = (#instances_ts as usize);
                        c
                    },
                    enum_variants: None,
                }
            });
        }
    }

    let all_descriptors_static = quote! {
        pub const ALL_SETTING_DESCRIPTORS: [supren_protocol::SettingDescriptor; #total_descriptor_count] = [
            #(#all_descriptor_tokens),*
        ];
        static _DESCRIPTORS_STATIC: [supren_protocol::SettingDescriptor; #total_descriptor_count] =
            ALL_SETTING_DESCRIPTORS;
    };

    // Struct definitions
    let mut struct_tokens: Vec<TokenStream> = Vec::new();
    for s in &input.structs {
        struct_tokens.push(generate_struct(s)?);
    }

    // ProtocolSettings impls for user entities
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
                    &_DESCRIPTORS_STATIC[#start..#end]
                }
                fn groups() -> &'static [supren_protocol::GroupInfo] { &[] }
            }
        });
    }
    // ProtocolSettings for _SelectionState (added after user descriptors)
    protocol_impls.push(quote! {
        impl supren_protocol::ProtocolSettings for _SelectionState {
            const DESCRIPTOR_COUNT: usize = #selection_n_fields_lit;
            fn settings() -> &'static [supren_protocol::SettingDescriptor] {
                &_DESCRIPTORS_STATIC[#sel_cumul..#sel_end]
            }
            fn groups() -> &'static [supren_protocol::GroupInfo] { &[] }
        }
    });

    // StorageEntity impls + AppCache + storage size constants
    let mut storage_impls: Vec<TokenStream> = Vec::new();
    let mut cache_fields: Vec<TokenStream> = Vec::new();
    let mut cache_defaults: Vec<TokenStream> = Vec::new();
    let mut max_size_stmts: Vec<TokenStream> = Vec::new();
    let mut usage_terms: Vec<TokenStream> = Vec::new();
    let mut init_info_entries: Vec<TokenStream> = Vec::new();
    let mut serialize_arms: Vec<TokenStream> = Vec::new();
    // STORAGE_KEY for each entity is generated as a chained const expression so that
    // Rust evaluates it correctly even when the count is a named constant (not a literal).
    //   Entry 0: STORAGE_KEY = 1
    //   Entry N: STORAGE_KEY = <PrevTy as StorageEntity>::STORAGE_KEY
    //                        + <PrevTy as StorageEntity>::INSTANCE_COUNT as u16
    // This means NUM_PROFILES=64 produces the correct key (not the 256 that a macro-time
    // reservation would give), because INSTANCE_COUNT is resolved by Rust's const eval.
    let mut prev_ty: Option<&syn::Path> = None;

    for (entry_idx, entry) in input.registry.entries.iter().enumerate() {
        let ty = &entry.ty;
        let field_name = &entry.field_name;
        let instances = entry.instances;
        let instances_ts = &entry.instances_ts;
        let is_multi = instances != 1;

        // STORAGE_KEY as a Rust const expression (no macro-time literal needed)
        let storage_key_expr: TokenStream = if let Some(prev) = prev_ty {
            quote! {
                <#prev as supren_protocol::storage::StorageEntity>::STORAGE_KEY
                    + <#prev as supren_protocol::storage::StorageEntity>::INSTANCE_COUNT as u16
            }
        } else {
            quote! { 1u16 }
        };

        // init_info_entries: use the const expression for the key
        init_info_entries.push(quote! { (#storage_key_expr, 1usize) });
        serialize_arms.push(quote! {
            #entry_idx => postcard::to_slice(&#ty::const_default(), __buf).map(|b| b.len()).unwrap_or(0)
        });

        if !is_multi {
            storage_impls.push(quote! {
                impl supren_protocol::storage::StorageEntity for #ty {
                    const STORAGE_KEY: u16 = #storage_key_expr;
                    fn decode_stored(bytes: &[u8]) -> Option<Self> {
                        Self::from_stored_bytes(bytes)
                    }
                }
            });
            cache_fields.push(quote! { pub #field_name: #ty });
            cache_defaults.push(quote! { #field_name: #ty::const_default() });
        } else {
            storage_impls.push(quote! {
                impl supren_protocol::storage::StorageEntity for #ty {
                    const STORAGE_KEY: u16 = #storage_key_expr;
                    fn decode_stored(bytes: &[u8]) -> Option<Self> {
                        Self::from_stored_bytes(bytes)
                    }
                    const IS_INSTANCED: bool = true;
                    const INSTANCE_COUNT: usize = #instances_ts;
                }
            });
            let active_name = format_ident!("active_{}", field_name);
            cache_fields.push(quote! { pub #active_name: #ty });
            cache_defaults.push(quote! { #active_name: #ty::const_default() });
        }

        max_size_stmts.push(quote! {
            { let s = <#ty as postcard::experimental::max_size::MaxSize>::POSTCARD_MAX_SIZE; if s > __max { __max = s; } }
        });
        usage_terms.push(quote! {
            + __aligned(<#ty as postcard::experimental::max_size::MaxSize>::POSTCARD_MAX_SIZE)
              * <#ty as supren_protocol::storage::StorageEntity>::INSTANCE_COUNT
        });

        prev_ty = Some(ty);
    }

    // _SelectionState storage key: chains from the last user entity, also using const eval.
    let selection_storage_key_expr: TokenStream = if let Some(prev) = prev_ty {
        quote! {
            <#prev as supren_protocol::storage::StorageEntity>::STORAGE_KEY
                + <#prev as supren_protocol::storage::StorageEntity>::INSTANCE_COUNT as u16
        }
    } else {
        quote! { 1u16 }
    };

    let n_entries = input.registry.entries.len() + 1; // +1 for _SelectionState
    // Add _SelectionState to storage/cache/init infrastructure.
    // (sel_group_idx, sel_cumul, sel_end, selection_n_fields_lit defined above at meta_list time)
    let sel_field_names: Vec<Ident> = multi_entries.iter().map(|e| e.field_name.clone()).collect();
    let sel_field_tys: Vec<TokenStream> = sel_field_names.iter().map(|_| quote! { u8 }).collect();
    let sel_defaults: Vec<TokenStream> =
        sel_field_names.iter().map(|n| quote! { #n: 0u8 }).collect();
    let sel_n_last = input.registry.entries.len(); // index in serialize_arms
    init_info_entries.push(quote! { (#selection_storage_key_expr, 1usize) });
    serialize_arms.push(quote! {
        #sel_n_last => postcard::to_slice(&_SelectionState::const_default(), __buf).map(|b| b.len()).unwrap_or(0)
    });
    max_size_stmts.push(quote! {
        { let s = <_SelectionState as postcard::experimental::max_size::MaxSize>::POSTCARD_MAX_SIZE; if s > __max { __max = s; } }
    });
    usage_terms.push(quote! {
        + __aligned(<_SelectionState as postcard::experimental::max_size::MaxSize>::POSTCARD_MAX_SIZE)
    });
    storage_impls.push(quote! {
        impl supren_protocol::storage::StorageEntity for _SelectionState {
            const STORAGE_KEY: u16 = #selection_storage_key_expr;
        }
    });
    cache_fields.push(quote! { pub _selection: _SelectionState });
    cache_defaults.push(quote! { _selection: _SelectionState::const_default() });

    let selection_state_def = quote! {
        #[derive(
            Copy, Clone, Debug,
            serde::Serialize, serde::Deserialize,
            postcard::experimental::max_size::MaxSize,
        )]
        #[repr(C)]
        pub struct _SelectionState {
            #( pub #sel_field_names: #sel_field_tys ),*
        }
        impl _SelectionState {
            pub const fn const_default() -> Self { Self { #(#sel_defaults),* } }
        }
        impl Default for _SelectionState { fn default() -> Self { Self::const_default() } }
        impl _SelectionState {
            pub fn validate(self) -> Self { self }
        }
    };

    let core_entity_init_support = quote! {
        pub const CORE_ENTITY_INIT_INFO: [(u16, usize); #n_entries] = [#(#init_info_entries),*];

        pub fn serialize_core_entity_default(entity_idx: usize, __buf: &mut [u8]) -> usize {
            match entity_idx {
                #(#serialize_arms,)*
                _ => 0,
            }
        }
    };

    let storage_size_consts = quote! {
        /// Maximum serialized size of any single storage entity. Used as the flash buffer size.
        pub const MAX_ENTITY_SIZE: usize = {
            let mut __max = 0usize;
            #(#max_size_stmts)*
            __max
        };

        /// Estimated total flash usage across all storage entities and their instances.
        pub const ESTIMATED_STORAGE_USAGE: usize = {
            const __OVERHEAD: usize = 8;
            const __ALIGN: usize = 4;
            const fn __aligned(n: usize) -> usize {
                (n + __OVERHEAD).div_ceil(__ALIGN) * __ALIGN
            }
            0usize #(#usage_terms)*
        };
    };

    let app_cache = quote! {
        #[derive(Copy, Clone)]
        pub struct AppCache {
            #(#cache_fields),*
        }
        impl AppCache {
            pub const fn const_default() -> Self {
                Self { #(#cache_defaults),* }
            }
        }
        impl Default for AppCache {
            fn default() -> Self { Self::const_default() }
        }
    };

    let dispatch = generate_dispatch(&input.registry, selection_group_idx)?;
    let extra_impls = &input.extra_impls;

    // +1 for _SelectionState group
    let entity_group_count = input.registry.entries.len() as u8 + 1u8;
    let entity_group_count_usize = entity_group_count as usize;
    let next_id_val = next_id;
    let meta_constants = quote! {
        /// Total number of setting descriptors defined in this invocation.
        pub const SETTINGS_DESCRIPTOR_COUNT: usize = #total_descriptor_count;
        /// First setting ID available for extension (next after all defined settings).
        pub const SETTINGS_NEXT_ID: u16 = #next_id_val;
        /// First storage key available for extension (next after all defined entities).
        pub const SETTINGS_NEXT_STORAGE_KEY: u16 =
            <_SelectionState as supren_protocol::storage::StorageEntity>::STORAGE_KEY + 1u16;
        /// Number of entity groups defined in this invocation.
        pub const SETTINGS_ENTITY_GROUP_COUNT: u8 = #entity_group_count;
    };

    // (name, entity_group) pairs for all core groups, including _SelectionState.
    // Names starting with '_' are internal and should not be shown in GUIs.
    let mut group_name_entries: Vec<TokenStream> = Vec::new();
    for (group_idx, entry) in input.registry.entries.iter().enumerate() {
        let name_str = entry.field_name.to_string();
        let group_u8 = group_idx as u8;
        group_name_entries.push(quote! { (#name_str, #group_u8) });
    }
    let sel_idx = selection_group_idx;
    group_name_entries.push(quote! { ("_selection", #sel_idx) });
    let entity_group_names_static = quote! {
        pub const ENTITY_GROUP_NAMES: [(&'static str, u8); #entity_group_count_usize] = [
            #(#group_name_entries),*
        ];
    };

    let count_assertions: Vec<TokenStream> = input
        .structs
        .iter()
        .flat_map(|s| collect_count_assertions(&s.fields))
        .collect();

    // ===== Bridge macros for extend_registry! =====
    // Generated from the registry; use $crate for settings types (resolves to supren_core at
    // invocation, since lib.rs has `pub use settings::*`).
    // Use bare `crate` for firmware paths (resolves at the call site: the supren binary).

    let mut bridge_accessor_items: Vec<TokenStream> = Vec::new();
    let mut bridge_queue_wrapper_items: Vec<TokenStream> = Vec::new();
    let mut bridge_load_stmts: Vec<TokenStream> = Vec::new();
    let mut bridge_dispatch_arms: Vec<TokenStream> = Vec::new();

    for entry in &input.registry.entries {
        let ty = &entry.ty;
        let field_name = &entry.field_name;
        let is_multi = entry.instances != 1;
        let ty_name = entry.ty.segments.last().unwrap().ident.to_string();
        let entity_group_const = format_ident!("{}_ENTITY_GROUP", to_screaming_snake(&ty_name));
        let update_fn = format_ident!("update_and_queue_{}", field_name);
        let apply_fn = format_ident!("apply_{}_setting", field_name);
        let dispatch_helper_fn = format_ident!("__supren_apply_single_{}", field_name);

        let cache_field: Ident = if !is_multi {
            field_name.clone()
        } else {
            format_ident!("active_{}", field_name)
        };

        let accessor_name = format_ident!("get_cached_{}", cache_field);
        bridge_accessor_items.push(quote! {
            pub fn #accessor_name() -> $crate::#ty {
                crate::tasks::storage::read_cached(|cache| cache.#cache_field)
            }
        });

        if !is_multi {
            bridge_queue_wrapper_items.push(quote! {
                pub async fn #update_fn<F>(updater: F)
                    -> crate::tasks::storage::StorageResult<()>
                where
                    F: FnOnce(&mut $crate::#ty),
                {
                    crate::tasks::storage::update_and_queue_entity(
                        |_| supren_protocol::storage::entity_key::<$crate::#ty>(None),
                        |cache| cache.#field_name,
                        |cache, val| { cache.#field_name = val; },
                        updater,
                    ).await
                }
            });
            bridge_load_stmts.push(quote! {
                let #field_name = crate::tasks::storage::load_value::<$crate::#ty>(
                    supren_protocol::storage::entity_key::<$crate::#ty>(None)
                ).await.unwrap_or_default().validate();
            });
            bridge_dispatch_arms.push(quote! {
                __eg if __eg == $crate::#entity_group_const => {
                    // Prevents `dispatch_apply_setting`'s `match` from inlining
                    // every registry entry's update-and-queue call into one
                    // shared frame — see docs/stack-budget.md.
                    #[inline(never)]
                    async fn #dispatch_helper_fn(
                        id: u16,
                        bytes: &[u8],
                    ) -> crate::tasks::storage::StorageResult<()> {
                        #update_fn(|__t| { $crate::#apply_fn(id, bytes, __t); }).await
                    }
                    #dispatch_helper_fn($id, $bytes).await
                }
            });
        } else {
            // Multi-instance: active index lives in _selection.field_name
            bridge_queue_wrapper_items.push(quote! {
                pub async fn #update_fn<F>(updater: F)
                    -> crate::tasks::storage::StorageResult<()>
                where
                    F: FnOnce(&mut $crate::#ty),
                {
                    crate::tasks::storage::update_and_queue_entity(
                        |cache| supren_protocol::storage::entity_key::<$crate::#ty>(Some(cache._selection.#field_name as usize)),
                        |cache| cache.#cache_field,
                        |cache, val| { cache.#cache_field = val; },
                        updater,
                    ).await
                }
            });
            bridge_load_stmts.push(quote! {
                let #cache_field = crate::tasks::storage::load_value::<$crate::#ty>(
                    supren_protocol::storage::entity_key::<$crate::#ty>(
                        Some(_selection.#field_name as usize)
                    )
                ).await.unwrap_or_default().validate();
            });
            bridge_dispatch_arms.push(quote! {
                __eg if __eg == $crate::#entity_group_const => {
                    // Prevents `dispatch_apply_setting`'s `match` from inlining
                    // every registry entry's update-and-queue call into one
                    // shared frame — see docs/stack-budget.md.
                    #[inline(never)]
                    async fn #dispatch_helper_fn(
                        id: u16,
                        bytes: &[u8],
                    ) -> crate::tasks::storage::StorageResult<()> {
                        #update_fn(|__t| { $crate::#apply_fn(id, bytes, __t); }).await
                    }
                    #dispatch_helper_fn($id, $bytes).await
                }
            });
        }
    }

    // Accessor and dispatch for _SelectionState.
    // Writing a _SelectionState field triggers set_active_<entry_name>.
    bridge_accessor_items.push(quote! {
        pub fn get_cached__selection() -> $crate::_SelectionState {
            crate::tasks::storage::read_cached(|cache| cache._selection)
        }
    });
    // _selection must be loaded FIRST — multi-instance entries use it to pick their active slot.
    bridge_load_stmts.insert(
        0,
        quote! {
            let _selection = crate::tasks::storage::load_value::<$crate::_SelectionState>(
                supren_protocol::storage::entity_key::<$crate::_SelectionState>(None)
            ).await.unwrap_or_default();
        },
    );

    // Core cache struct fields (for AppCache construction in macros)
    let bridge_core_cache_fields: Vec<Ident> = input
        .registry
        .entries
        .iter()
        .map(|e| {
            if e.instances == 1 {
                e.field_name.clone()
            } else {
                format_ident!("active_{}", e.field_name)
            }
        })
        .chain(std::iter::once(format_ident!("_selection")))
        .collect();

    // Flash-write statements for reset_all_to_defaults
    let mut bridge_reset_write_stmts: Vec<TokenStream> = Vec::new();
    // +1 for _SelectionState
    let reset_write_count = input.registry.entries.len() + 1;
    let reset_count_lit = proc_macro2::Literal::usize_unsuffixed(reset_write_count);

    for entry in &input.registry.entries {
        let ty = &entry.ty;
        let field_name = &entry.field_name;
        let is_multi = entry.instances != 1;
        let cache_field: Ident = if !is_multi {
            field_name.clone()
        } else {
            format_ident!("active_{}", field_name)
        };

        if !is_multi {
            bridge_reset_write_stmts.push(quote! {
                __batch.push(
                    supren_protocol::storage::entity_key::<$crate::#ty>(None),
                    &__default_core.#field_name,
                )?;
            });
        } else {
            // Reset the default selected instance so cache and persisted selection agree.
            bridge_reset_write_stmts.push(quote! {
                {
                    let __reset_idx = __default_core._selection.#field_name as usize;
                    __batch.push(
                        supren_protocol::storage::entity_key::<$crate::#ty>(Some(__reset_idx)),
                        &__default_core.#cache_field,
                    )?;
                }
            });
        }
    }
    // Also reset _SelectionState itself
    bridge_reset_write_stmts.push(quote! {
        __batch.push(
            supren_protocol::storage::entity_key::<$crate::_SelectionState>(None),
            &__default_core._selection,
        )?;
    });

    // set_active_<field_name> functions: called when a _SelectionState field is written.
    // Active index now lives in _selection; no more parent entity writes needed.
    let mut bridge_set_active_fns: Vec<TokenStream> = Vec::new();
    for entry in input.registry.entries.iter().filter(|e| e.instances != 1) {
        let ty = &entry.ty;
        let field_name = &entry.field_name;
        let cache_field = format_ident!("active_{}", field_name);
        let set_fn_name = format_ident!("set_active_{}", field_name);

        bridge_set_active_fns.push(quote! {
            pub async fn #set_fn_name(new_index: u8)
                -> crate::tasks::storage::StorageResult<()>
            {
                use crate::tasks::storage::StorageError;
                if new_index as usize
                    >= <$crate::#ty as supren_protocol::storage::StorageEntity>::INSTANCE_COUNT
                {
                    return Err(StorageError::InvalidProfileIndex);
                }
                let __mutation = crate::tasks::storage::StorageMutation::new().await;
                let mut __cache = crate::tasks::storage::get_cached_app_cache();
                if __cache._selection.#field_name == new_index { return Ok(()); }
                crate::tasks::storage::wait_for_flash_queue_empty().await?;
                let __new_val = crate::tasks::storage::load_value::<$crate::#ty>(
                    supren_protocol::storage::entity_key::<$crate::#ty>(Some(new_index as usize))
                ).await.unwrap_or_default().validate();
                __cache._selection.#field_name = new_index;
                __cache.#cache_field = __new_val;
                crate::tasks::storage::try_queue_flash_write(
                    supren_protocol::storage::entity_key::<$crate::_SelectionState>(None),
                    &__cache._selection,
                )?;
                __mutation.replace(__cache);
                Ok(())
            }
        });
    }
    // __supren_core_dispatch! arm for _SelectionState: routes writes to set_active_<field> fns.
    {
        let sel_eg = selection_group_idx;
        let mut sel_arms: Vec<TokenStream> = Vec::new();
        for entry in multi_entries.iter() {
            let fname = &entry.field_name;
            let fname_upper = fname.to_string().to_uppercase();
            let setting_id_const = format_ident!("SELECTION_STATE_{}_SETTING_ID", fname_upper);
            let set_fn_name = format_ident!("set_active_{}", fname);
            sel_arms.push(quote! {
                if $id == $crate::#setting_id_const && !$bytes.is_empty() {
                    return #set_fn_name($bytes[0]).await;
                }
            });
        }
        bridge_dispatch_arms.push(quote! {
            __eg if __eg == #sel_eg => {
                #(#sel_arms)*
                Err(crate::tasks::storage::StorageError::StorageFailed)
            }
        });
    }

    // __supren_batch_apply_core!($items, $count, $active, $success, $failed_mask, $failed_count)
    // Expands the per-entity batching passes for all core registry entries.
    // Called from extend_registry!-generated dispatch_set_multiple.
    let mut bridge_batch_indexed_arms: Vec<TokenStream> = Vec::new();
    let mut bridge_batch_entity_arms: Vec<TokenStream> = Vec::new();

    // _SelectionState writes → call set_active_<field>
    for entry in multi_entries.iter() {
        let fname = &entry.field_name;
        let fname_upper = fname.to_string().to_uppercase();
        let setting_id_const = format_ident!("SELECTION_STATE_{}_SETTING_ID", fname_upper);
        let set_fn_name = format_ident!("set_active_{}", fname);
        bridge_batch_indexed_arms.push(quote! {
            for __i in 0..$count {
                if !$active[__i] { continue; }
                let (__id, __len, __value) = $items[__i];
                if __id == $crate::#setting_id_const && __len > 0 {
                    $active[__i] = false;
                    match #set_fn_name(__value[0]).await {
                        Ok(()) => $success += 1,
                        Err(_) => { $failed_mask |= 1u16 << __i; $failed_count += 1; }
                    }
                }
            }
        });
    }

    for entry in &input.registry.entries {
        let field_name = &entry.field_name;
        let ty_name = entry.ty.segments.last().unwrap().ident.to_string();
        let entity_group_const = format_ident!("{}_ENTITY_GROUP", to_screaming_snake(&ty_name));
        let update_fn = format_ident!("update_and_queue_{}", field_name);
        let apply_fn = format_ident!("apply_{}_setting", field_name);
        let batch_helper_fn = format_ident!("__supren_apply_batch_{}", field_name);

        bridge_batch_entity_arms.push(quote! {
            {
                // `#[inline(never)]` plus a real function boundary (not just
                // an inner block): this call's own `.await` would otherwise
                // flatten straight into `dispatch_set_multiple`'s async
                // state, and with one such call generated per registered
                // entity group, their locals stack up (the compiler can't
                // prove enough about disjoint sequential await-spanning
                // locals to reuse one slot) instead of each being freed on
                // return — see docs/stack-budget.md.
                #[inline(never)]
                async fn #batch_helper_fn(
                    items: &[(u16, u8, [u8; 8]); 16],
                    count: usize,
                    active: &mut [bool; 16],
                    success: &mut u8,
                    failed_mask: &mut u16,
                    failed_count: &mut u8,
                ) {
                    let __ok = #update_fn(|__entity| {
                        for __i in 0..count {
                            if !active[__i] { continue; }
                            let (__id, __len, __value) = items[__i];
                            if find_setting_descriptor(__id)
                                .is_some_and(|__d| __d.entity_group == $crate::#entity_group_const)
                            {
                                $crate::#apply_fn(__id, &__value[..__len as usize], __entity);
                            }
                        }
                    }).await.is_ok();
                    for __i in 0..count {
                        if !active[__i] { continue; }
                        let (__id, _, _) = items[__i];
                        if find_setting_descriptor(__id)
                            .is_some_and(|__d| __d.entity_group == $crate::#entity_group_const)
                        {
                            active[__i] = false;
                            if __ok { *success += 1; } else { *failed_mask |= 1u16 << __i; *failed_count += 1; }
                        }
                    }
                }

                let __has = (0..$count).any(|__i| {
                    $active[__i] && find_setting_descriptor($items[__i].0)
                        .is_some_and(|__d| __d.entity_group == $crate::#entity_group_const)
                });
                if __has {
                    #batch_helper_fn(
                        &$items,
                        $count,
                        &mut $active,
                        &mut $success,
                        &mut $failed_mask,
                        &mut $failed_count,
                    ).await;
                }
            }
        });
    }

    let bridge_batch_apply_core_macro = quote! {
        #[allow(clippy::crate_in_macro_def)]
        #[macro_export]
        macro_rules! __supren_batch_apply_core {
            ($items:ident, $count:ident, $active:ident, $success:ident, $failed_mask:ident, $failed_count:ident) => {
                #(#bridge_batch_indexed_arms)*
                #(#bridge_batch_entity_arms)*
            };
        }
    };

    // __supren_core_fns!() — no ext-field dependency
    let bridge_core_fns_macro = quote! {
        #[allow(clippy::crate_in_macro_def)]
        #[macro_export]
        macro_rules! __supren_core_fns {
            () => {
                #(#bridge_accessor_items)*
                #(#bridge_queue_wrapper_items)*

                pub async fn check_storage_version() -> bool {
                    crate::tasks::storage::load_value::<$crate::GlobalSettings>(
                        supren_protocol::storage::entity_key::<$crate::GlobalSettings>(None)
                    ).await
                    .map(|__s| __s.version == $crate::VERSION)
                    .unwrap_or(false)
                }
            };
        }
    };

    // __supren_active_fns!({ ext_fields }) — needs ext fields for AppCache construction
    let bridge_active_fns_macro = quote! {
        #[allow(clippy::crate_in_macro_def)]
        #[macro_export]
        macro_rules! __supren_active_fns {
            ({ $($ext_fields_snapshot:tt)* }) => {
                #(#bridge_set_active_fns)*

                pub async fn reset_all_to_defaults()
                    -> crate::tasks::storage::StorageResult<()>
                {
                    use crate::tasks::storage::StorageError;
                    let __mutation = crate::tasks::storage::StorageMutation::new().await;
                    if crate::tasks::storage::flash_queue_len() + #reset_count_lit
                        > crate::tasks::storage::FLASH_QUEUE_CAPACITY
                    {
                        return Err(StorageError::QueueFull);
                    }
                    let __default_core = $crate::AppCache::default();
                    let mut __batch = crate::tasks::storage::FlashBatch::new();
                    #(#bridge_reset_write_stmts)*
                    __batch.commit()?;
                    __mutation.replace(AppCache {
                        core: __default_core,
                        $($ext_fields_snapshot)*
                    });
                    Ok(())
                }
            };
        }
    };

    // __supren_load_core!() — block expr returning CoreAppCache loaded from flash
    let bridge_load_core_macro = quote! {
        #[allow(clippy::crate_in_macro_def)]
        #[macro_export]
        macro_rules! __supren_load_core {
            () => {{
                #(#bridge_load_stmts)*
                $crate::AppCache { #(#bridge_core_cache_fields),* }
            }};
        }
    };

    // __supren_core_dispatch!($id, $bytes) — dispatch block for core entities
    let bridge_core_dispatch_macro = quote! {
        #[allow(clippy::crate_in_macro_def)]
        #[macro_export]
        macro_rules! __supren_core_dispatch {
            ($id:expr, $bytes:expr) => {{
                let __desc = find_setting_descriptor($id)
                    .ok_or(crate::tasks::storage::StorageError::StorageFailed)?;
                match __desc.entity_group {
                    #(#bridge_dispatch_arms,)*
                    _ => Err(crate::tasks::storage::StorageError::StorageFailed),
                }
            }};
        }
    };

    // __supren_set_instance!(group, instance_idx, id, bytes)
    // Write `bytes` to field `id` in instance `instance_idx` of entity group `group`.
    // One arm per multi-instance core registry entry.  Each arm:
    //   1. Bounds-checks instance_idx
    //   2. Loads the entity from flash
    //   3. Applies the field change in-place
    //   4. Queues a flash write back
    //   5. If this is the active slot, also updates the live cache
    // Falls through to Err(StorageFailed) when no arm matches (non-instanced entity_group).
    let mut set_instance_arms: Vec<TokenStream> = Vec::new();
    for entry in multi_entries.iter() {
        let field_name = &entry.field_name;
        let ty = &entry.ty;
        let ty_name = entry.ty.segments.last().unwrap().ident.to_string();
        let entity_group_const = format_ident!("{}_ENTITY_GROUP", to_screaming_snake(&ty_name));
        let apply_fn = format_ident!("apply_{}_setting", field_name);
        let cache_field = format_ident!("active_{}", field_name);

        set_instance_arms.push(quote! {
            if $group == $crate::#entity_group_const {
                let __idx = $instance_idx as usize;
                if __idx >= <$crate::#ty as supren_protocol::storage::StorageEntity>::INSTANCE_COUNT {
                    return Err(crate::tasks::storage::StorageError::InvalidProfileIndex);
                }
                let __mutation = crate::tasks::storage::StorageMutation::new().await;
                crate::tasks::storage::wait_for_flash_queue_empty().await?;
                let mut __cache = crate::tasks::storage::get_cached_app_cache();
                let __key = supren_protocol::storage::entity_key::<$crate::#ty>(Some(__idx));
                let __active = __idx == __cache._selection.#field_name as usize;
                let mut __entity = if __active { __cache.#cache_field } else {
                    crate::tasks::storage::load_value::<$crate::#ty>(__key).await.unwrap_or_default().validate()
                };
                $crate::#apply_fn($id, $bytes, &mut __entity);
                crate::tasks::storage::try_queue_flash_write(__key, &__entity)?;
                if __active {
                    __cache.#cache_field = __entity;
                    __mutation.replace(__cache);
                }
                return Ok(());
            }
        });
    }
    let bridge_set_instance_macro = quote! {
        #[allow(clippy::crate_in_macro_def)]
        #[macro_export]
        macro_rules! __supren_set_instance {
            ($group:expr, $instance_idx:expr, $id:expr, $bytes:expr) => {{
                #(#set_instance_arms)*
                Err(crate::tasks::storage::StorageError::StorageFailed)
            }};
        }
    };

    let bridge_macros = quote! {
        #bridge_core_fns_macro
        #bridge_active_fns_macro
        #bridge_load_core_macro
        #bridge_core_dispatch_macro
        #bridge_batch_apply_core_macro
        #bridge_set_instance_macro
    };

    Ok(quote! {
        #(#struct_tokens)*
        #selection_state_def
        #(#extra_impls)*
        #(#count_assertions)*
        #all_descriptors_static
        #(#protocol_impls)*
        #(#storage_impls)*
        #storage_size_consts
        #app_cache
        #(#id_constants)*
        #schema_hash_const
        #meta_constants
        #entity_group_names_static
        #core_entity_init_support
        #dispatch
        #bridge_macros
    })
}

pub(crate) fn generate_struct(s: &StructDef) -> Result<TokenStream> {
    let vis = &s.vis;
    let name = &s.name;

    let mut field_defs: Vec<TokenStream> = Vec::new();
    let mut stored_field_reads: Vec<TokenStream> = Vec::new();
    let mut default_inits: Vec<TokenStream> = Vec::new();
    let mut validation_stmts: Vec<TokenStream> = Vec::new();
    let mut setters: Vec<TokenStream> = Vec::new();
    let mut eq_comparisons: Vec<TokenStream> = Vec::new();

    for field in &s.fields {
        let fname = &field.name;
        let field_type_ts = spec_field_type(&field.spec);
        let default_init_ts = spec_default_expr(&field.spec);

        field_defs.push(quote! { pub #fname: #field_type_ts });
        stored_field_reads.push(quote! {
            if __rest.is_empty() {
                return Some(__value);
            }
            let (__field, __next) = postcard::take_from_bytes::<#field_type_ts>(__rest).ok()?;
            __value.#fname = __field;
            __rest = __next;
        });
        default_inits.push(quote! { #fname: #default_init_ts });
        // One comparison per field; external struct types must implement PartialEq.
        eq_comparisons.push(quote! { self.#fname == other.#fname });

        for leaf in collect_leaves(field) {
            let full_path = path_access_ts(&leaf.path);

            match &leaf.spec {
                LeafSpec::Primitive { prim, min, max, .. } if !leaf.readonly => {
                    match (min.as_ref(), max.as_ref()) {
                        (Some(mn), Some(mx)) => validation_stmts.push(quote! {
                            validated.#full_path = validated.#full_path.clamp(#mn, #mx);
                        }),
                        (Some(mn), None) => validation_stmts.push(quote! {
                            if validated.#full_path < #mn { validated.#full_path = #mn; }
                        }),
                        (None, Some(mx)) => validation_stmts.push(quote! {
                            if validated.#full_path > #mx { validated.#full_path = #mx; }
                        }),
                        (None, None) => {}
                    }
                    // Setters only for top-level single-field leaves with bounds
                    if leaf.path.len() == 1 && (min.is_some() || max.is_some()) {
                        let setter_name = format_ident!("set_{}", fname);
                        let ty_ts = prim_type_tokens(*prim);
                        let setter_body = match (min.as_ref(), max.as_ref()) {
                            (Some(mn), Some(mx)) => quote! {
                                self.#full_path = value.clamp(#mn, #mx);
                            },
                            (Some(mn), None) => quote! {
                                if value < #mn { self.#full_path = #mn; return; }
                                self.#full_path = value;
                            },
                            (None, Some(mx)) => quote! {
                                if value > #mx { self.#full_path = #mx; return; }
                                self.#full_path = value;
                            },
                            (None, None) => unreachable!(),
                        };
                        setters.push(quote! {
                            pub fn #setter_name(&mut self, value: #ty_ts) {
                                #setter_body
                            }
                        });
                    }
                }
                LeafSpec::Bytes { len, .. } if leaf.path.len() == 1 => {
                    let set_fn = format_ident!("set_{}", fname);
                    let str_fn = format_ident!("{}_str", fname);
                    setters.push(quote! {
                        pub fn #set_fn(&mut self, s: &str) {
                            let bytes = s.as_bytes();
                            let copy_len = bytes.len().min(#len);
                            self.#fname[..copy_len].copy_from_slice(&bytes[..copy_len]);
                            self.#fname[copy_len..].fill(0);
                        }
                        pub fn #str_fn(&self) -> &str {
                            let len = self.#fname.iter().position(|&c| c == 0).unwrap_or(#len);
                            core::str::from_utf8(&self.#fname[..len]).unwrap_or("")
                        }
                    });
                }
                _ => {}
            }
        }
    }

    let eq_body = if eq_comparisons.is_empty() {
        quote! { true }
    } else {
        quote! { #(#eq_comparisons)&&* }
    };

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
            pub const fn const_default() -> Self {
                Self { #(#default_inits),* }
            }

            /// Decodes a stored value, upgrading one saved before fields were
            /// appended to this struct: the fields it lacks keep their
            /// defaults. `None` for a value cut off inside a field or with
            /// bytes left over (saved by a newer layout).
            pub fn from_stored_bytes(bytes: &[u8]) -> Option<Self> {
                let mut __value = Self::const_default();
                let mut __rest = bytes;
                #(#stored_field_reads)*
                __rest.is_empty().then_some(__value)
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

        impl PartialEq for #name {
            fn eq(&self, other: &Self) -> bool {
                #eq_body
            }
        }
    })
}

fn generate_dispatch(registry: &RegistryDef, selection_group_idx: u8) -> Result<TokenStream> {
    let mut get_arms: Vec<TokenStream> = Vec::new();
    let mut default_arms: Vec<TokenStream> = Vec::new();
    let mut apply_fns: Vec<TokenStream> = Vec::new();
    let mut static_defaults: Vec<TokenStream> = Vec::new();
    let mut group_constants: Vec<TokenStream> = Vec::new();
    let mut instance_count_arms: Vec<TokenStream> = Vec::new();
    let mut load_instance_arms: Vec<TokenStream> = Vec::new();

    for (group_idx, entry) in registry.entries.iter().enumerate() {
        let ty = &entry.ty;
        let field_name = &entry.field_name;
        let group_idx = group_idx as u8;
        let instances = entry.instances;
        let is_multi = instances != 1;

        let default_static_name =
            format_ident!("DEFAULT_{}", field_name.to_string().to_uppercase());
        static_defaults.push(quote! {
            static #default_static_name: #ty = #ty::const_default();
        });

        let ty_name = entry.ty.segments.last().unwrap().ident.to_string();
        let group_const_ident = format_ident!("{}_ENTITY_GROUP", to_screaming_snake(&ty_name));
        group_constants.push(quote! { pub const #group_const_ident: u8 = #group_idx; });

        let cache_field = if !is_multi {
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

        default_arms.push(quote! {
            #group_idx => {
                let offset = desc.field_offset as usize;
                let dt = desc.data_type();
                let size = dt.size().unwrap_or_else(|| desc.bytes_len() as usize);
                let base = &#default_static_name as *const #ty as *const u8;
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
                if desc.validate_bytes(bytes).is_err() {
                    return false;
                }
                let offset = desc.field_offset as usize;
                let dt = desc.data_type();
                let full_size = dt.size().unwrap_or_else(|| desc.bytes_len() as usize);
                let copy_size = full_size.min(bytes.len());
                if copy_size > 0 {
                    unsafe {
                        let dest = (target as *mut #ty as *mut u8).add(offset);
                        core::ptr::copy_nonoverlapping(bytes.as_ptr(), dest, copy_size);
                        if copy_size < full_size {
                            dest.add(copy_size).write_bytes(0, full_size - copy_size);
                        }
                    }
                }
                true
            }
        });

        // entity_instance_count arm (generated into regular fn scope, no $crate needed)
        instance_count_arms.push(quote! {
            #group_idx => <#ty as supren_protocol::storage::StorageEntity>::INSTANCE_COUNT
        });

        // __supren_load_instance! arm — only for multi-instance groups
        if is_multi {
            let active_field = format_ident!("active_{}", field_name);
            load_instance_arms.push(quote! {
                #group_idx => {
                    // Active index lives in _selection, not a parent entity field.
                    let __active = $cache._selection.#field_name as usize;
                    if $idx != __active
                        && $idx < <$crate::#ty as supren_protocol::storage::StorageEntity>::INSTANCE_COUNT
                    {
                        let __key = supren_protocol::storage::entity_key::<$crate::#ty>(Some($idx));
                        if let Some(__val) = crate::tasks::storage::load_value::<$crate::#ty>(__key).await {
                            $cache.#active_field = __val;
                        }
                    }
                }
            });
        }
    }
    // _SelectionState: non-instanced, always 1 instance
    instance_count_arms.push(quote! { #selection_group_idx => 1usize });
    // entity group constant
    group_constants.push(quote! {
        pub const SELECTION_STATE_ENTITY_GROUP: u8 = #selection_group_idx;
    });
    // dispatch_get for _SelectionState
    get_arms.push(quote! {
        #selection_group_idx => {
            let offset = desc.field_offset as usize;
            let base = &cache._selection as *const _SelectionState as *const u8;
            let bytes = unsafe { core::slice::from_raw_parts(base.add(offset), 1) };
            supren_protocol::EntityValue::from_bytes(supren_protocol::DataType::U8, bytes)
        }
    });
    // No apply__selection_setting helper here: _SelectionState writes are
    // fully handled by the set_active_<field> bridge fns above (bounds-
    // checked against INSTANCE_COUNT, keeps the cache and flash write in
    // sync) via the __supren_core_dispatch! arm for _SelectionState. An
    // earlier direct-unsafe-write variant of this helper existed alongside
    // that bridge with zero call sites, no bounds check, and no cache/flash
    // sync — removed rather than patched, since the bridge already
    // implements this correctly.

    Ok(quote! {
        #(#group_constants)*
        #(#static_defaults)*

        pub fn find_setting_descriptor(id: u16) -> Option<&'static supren_protocol::SettingDescriptor> {
            let idx = id.wrapping_sub(1) as usize;
            let result = _DESCRIPTORS_STATIC.get(idx);
            debug_assert!(
                result.map_or(true, |d| d.id == id),
                "descriptor id/index mismatch — define_settings! ordering is broken"
            );
            result
        }

        pub fn all_setting_descriptors() -> &'static [supren_protocol::SettingDescriptor] {
            &_DESCRIPTORS_STATIC
        }

        pub fn dispatch_get<'a>(id: u16, cache: &'a AppCache) -> Option<supren_protocol::EntityValue<'a>> {
            let desc = find_setting_descriptor(id)?;
            match desc.entity_group {
                #(#get_arms)*
                _ => None,
            }
        }

        pub fn dispatch_get_default(id: u16) -> Option<supren_protocol::EntityValue<'static>> {
            let desc = find_setting_descriptor(id)?;
            match desc.entity_group {
                #(#default_arms)*
                _ => None,
            }
        }

        pub fn validate_setting(id: u16, bytes: &[u8]) -> Result<(), &'static str> {
            let desc = find_setting_descriptor(id).ok_or("unknown setting id")?;
            desc.validate_bytes(bytes)
        }

        /// Returns the number of instances for a given entity group index.
        pub fn entity_instance_count(group: u8) -> usize {
            match group {
                #(#instance_count_arms,)*
                _ => 0,
            }
        }

        #(#apply_fns)*

        // Bridge macro: mutates a base AppCache to load the specified (group, idx) instance.
        // Async — must be used inside an async context.
        #[allow(clippy::crate_in_macro_def)]
        #[macro_export]
        macro_rules! __supren_load_instance {
            ($group:expr, $idx:expr, $cache:expr) => {
                match $group {
                    #(#load_instance_arms,)*
                    _ => {}
                }
            };
        }
    })
}
