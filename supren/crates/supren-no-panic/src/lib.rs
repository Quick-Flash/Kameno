/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Panic-safety policy markers. Both expand to the function unchanged, so
//! they never affect codegen.
//!
//! - `#[no_panic]`: function must contain no reachable panic in firmware.
//!   `cargo xtask no-panic` proves this against traps in the built ELF
//!   (`panic = "immediate-abort"` lowers every panic, bounds check and
//!   unwrap failure to a trap instruction).
//! - `#[panic_unproven(reason = "...")]`: function is not yet proven
//!   panic-free. Documented debt, not permission to crash.
//!
//! Paths marked `checked` in `panic-policy.toml` require one of these on
//! every function.
//!
//! dtolnay's `no-panic` crate cannot be used here: it detects panics through
//! an unwind-path drop guard, and this target has no unwinding.

use proc_macro::{TokenStream, TokenTree};

#[proc_macro_attribute]
pub fn no_panic(attr: TokenStream, item: TokenStream) -> TokenStream {
    if !attr.is_empty() {
        return error("#[no_panic] takes no arguments", item);
    }
    item
}

#[proc_macro_attribute]
pub fn panic_unproven(attr: TokenStream, item: TokenStream) -> TokenStream {
    let tokens: Vec<TokenTree> = attr.into_iter().collect();
    let valid = match tokens.as_slice() {
        [
            TokenTree::Ident(key),
            TokenTree::Punct(eq),
            TokenTree::Literal(reason),
        ] => {
            let reason = reason.to_string();
            key.to_string() == "reason"
                && eq.as_char() == '='
                && reason.starts_with('"')
                && !reason.trim_matches('"').trim().is_empty()
        }
        _ => false,
    };
    if !valid {
        return error(
            r#"expected #[panic_unproven(reason = "non-empty explanation")]"#,
            item,
        );
    }
    item
}

/// Keep item so its callers do not cascade into unrelated errors.
fn error(message: &str, item: TokenStream) -> TokenStream {
    let mut output: TokenStream = format!("compile_error!({message:?});").parse().unwrap();
    output.extend(item);
    output
}
