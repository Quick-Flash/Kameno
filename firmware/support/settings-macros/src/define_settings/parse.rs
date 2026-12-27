/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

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
