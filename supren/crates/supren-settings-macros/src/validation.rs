/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Compile-time constraint validation.
//!
//! Provides validation functions that check constraint validity at compile time.

use proc_macro2::Span;
use syn::{Error, Expr, Result};

/// Validates that a constraint's default value is within its min/max range.
///
/// Attempts to evaluate const expressions at compile time. If successful,
/// checks that `min <= default <= max`.
///
/// Currently unused but kept for future Phase 5 validation implementation.
#[allow(dead_code)]
pub fn validate_constraint(default: &Expr, min: &Expr, max: &Expr, span: Span) -> Result<()> {
    // Try to evaluate const expressions
    if let (Some(d), Some(mn), Some(mx)) = (eval_const(default), eval_const(min), eval_const(max)) {
        // Check min <= max
        if mn > mx {
            return Err(Error::new(
                span,
                format!("Invalid constraint: min ({}) > max ({})", mn, mx),
            ));
        }

        // Check min <= default <= max
        if d < mn {
            return Err(Error::new(
                span,
                format!("Invalid constraint: default ({}) < min ({})", d, mn),
            ));
        }
        if d > mx {
            return Err(Error::new(
                span,
                format!("Invalid constraint: default ({}) > max ({})", d, mx),
            ));
        }
    }

    Ok(())
}

/// Attempts to evaluate a simple const expression to an integer.
///
/// This is limited to:
/// - Integer literals
/// - Simple binary operations (+, -, *, /)
/// - Const identifiers (not evaluated, returns None)
///
/// For more complex expressions, returns None (can't validate at compile time).
#[allow(dead_code)]
fn eval_const(expr: &Expr) -> Option<i64> {
    match expr {
        Expr::Lit(lit) => {
            if let syn::Lit::Int(lit_int) = &lit.lit {
                lit_int.base10_parse::<i64>().ok()
            } else {
                None
            }
        }
        Expr::Unary(unary) => {
            let val = eval_const(&unary.expr)?;
            match unary.op {
                syn::UnOp::Neg(_) => Some(-val),
                _ => None,
            }
        }
        Expr::Binary(bin) => {
            let left = eval_const(&bin.left)?;
            let right = eval_const(&bin.right)?;
            match bin.op {
                syn::BinOp::Add(_) => Some(left + right),
                syn::BinOp::Sub(_) => Some(left - right),
                syn::BinOp::Mul(_) => Some(left * right),
                syn::BinOp::Div(_) => Some(left / right),
                _ => None,
            }
        }
        Expr::Paren(paren) => eval_const(&paren.expr),
        _ => None, // Can't evaluate, assume valid
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quote::quote;
    use syn::parse_quote;

    #[test]
    fn test_eval_literal() {
        let expr: Expr = parse_quote!(42);
        assert_eq!(eval_const(&expr), Some(42));
    }

    #[test]
    fn test_eval_binary() {
        let expr: Expr = parse_quote!(10 + 5);
        assert_eq!(eval_const(&expr), Some(15));

        let expr: Expr = parse_quote!(20 - 3);
        assert_eq!(eval_const(&expr), Some(17));

        let expr: Expr = parse_quote!(4 * 5);
        assert_eq!(eval_const(&expr), Some(20));
    }

    #[test]
    fn test_validate_constraint_valid() {
        let default: Expr = parse_quote!(50);
        let min: Expr = parse_quote!(0);
        let max: Expr = parse_quote!(100);

        assert!(validate_constraint(&default, &min, &max, Span::call_site()).is_ok());
    }

    #[test]
    fn test_validate_constraint_default_too_high() {
        let default: Expr = parse_quote!(150);
        let min: Expr = parse_quote!(0);
        let max: Expr = parse_quote!(100);

        assert!(validate_constraint(&default, &min, &max, Span::call_site()).is_err());
    }

    #[test]
    fn test_validate_constraint_default_too_low() {
        let default: Expr = parse_quote!(-10);
        let min: Expr = parse_quote!(0);
        let max: Expr = parse_quote!(100);

        assert!(validate_constraint(&default, &min, &max, Span::call_site()).is_err());
    }

    #[test]
    fn test_validate_constraint_min_greater_than_max() {
        let default: Expr = parse_quote!(50);
        let min: Expr = parse_quote!(100);
        let max: Expr = parse_quote!(0);

        assert!(validate_constraint(&default, &min, &max, Span::call_site()).is_err());
    }
}
