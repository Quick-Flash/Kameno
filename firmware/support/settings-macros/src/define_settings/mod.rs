/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use proc_macro2::{TokenStream, TokenTree};
use quote::{format_ident, quote};
use syn::{Expr, Ident, Path, Result, Token, Type, Visibility, parse::Parse, parse::ParseStream};

mod dispatch;
mod generate;
mod parse;
mod schema;
mod validate;

use dispatch::generate_dispatch;
use generate::generate;
pub(crate) use schema::*;
pub(crate) use validate::*;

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
