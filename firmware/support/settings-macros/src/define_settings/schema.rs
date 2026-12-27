/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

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
