/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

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
