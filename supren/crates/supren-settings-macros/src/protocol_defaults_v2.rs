/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use proc_macro2::TokenStream;
use quote::quote;
use syn::spanned::Spanned;
use syn::{Expr, Ident, Result, Token, Visibility, parse::Parse, parse::ParseStream, parse_quote};

/// Redesigned protocol_defaults macro that supports inline initialization syntax.
///
/// Phase 1: Simple fields with constraint macros
///
/// Example:
/// ```
/// #[protocol_defaults]
/// struct Settings {
///     version: readOnly!(u16, 1),
///     volume: constraint!(u8, 25, 0, 100),
/// }
/// ```

pub fn protocol_defaults_impl(input: TokenStream) -> TokenStream {
    let input_struct = match syn::parse2::<StructInput>(input) {
        Ok(s) => s,
        Err(e) => return e.to_compile_error(),
    };

    match generate_code(input_struct) {
        Ok(tokens) => tokens,
        Err(e) => e.to_compile_error(),
    }
}

/// Parsed input structure
struct StructInput {
    vis: Visibility,
    name: Ident,
    fields: Vec<FieldInput>,
}

/// A single field in the struct
struct FieldInput {
    vis: Visibility,
    name: Ident,
    value: FieldValue,
}

/// The value/type of a field
enum FieldValue {
    /// constraint!(type, default, min, max)
    Constraint {
        field_type: syn::Type,
        default: Expr,
        #[allow(dead_code)]
        min: Expr,
        #[allow(dead_code)]
        max: Expr,
    },
    /// readOnly!(type, value)
    ReadOnly { field_type: syn::Type, value: Expr },
    /// enumDefault!(type, default)
    EnumDefault {
        field_type: syn::Type,
        default: Expr,
    },
    /// textDefault!(type, text)
    TextDefault { field_type: syn::Type, text: String },
    /// arrayConstraint!(type, count, default, min, max)
    ArrayConstraint {
        elem_type: syn::Type,
        count: Expr,
        default: Expr,
        #[allow(dead_code)]
        min: Expr,
        #[allow(dead_code)]
        max: Expr,
    },
    /// TypeName { field1: ..., field2: ... }
    NestedStruct {
        struct_type: syn::Path,
        fields: Vec<FieldInput>,
    },
    /// [StructInit1, StructInit2, ...]
    ArrayLiteral { elements: Vec<ArrayElement> },
}

enum ArrayElement {
    StructInit {
        struct_type: syn::Path,
        fields: Vec<FieldInput>,
    },
}

impl Parse for StructInput {
    fn parse(input: ParseStream) -> Result<Self> {
        // Parse: [pub] struct Name { fields }
        let vis: Visibility = input.parse()?;
        input.parse::<Token![struct]>()?;
        let name: Ident = input.parse()?;

        let content;
        syn::braced!(content in input);

        let mut fields = Vec::new();
        while !content.is_empty() {
            // Parse field with lookahead to handle both simple and complex syntax
            let field = parse_field_with_visibility(&content)?;
            fields.push(field);

            // Optional trailing comma
            if content.peek(Token![,]) {
                content.parse::<Token![,]>()?;
            }
        }

        Ok(StructInput { vis, name, fields })
    }
}

/// Parse a field, handling visibility
fn parse_field_with_visibility(input: ParseStream) -> Result<FieldInput> {
    let vis: Visibility = input.parse()?;
    let name: Ident = input.parse()?;
    input.parse::<Token![:]>()?;

    let value = parse_field_value(input)?;

    Ok(FieldInput { vis, name, value })
}

/// Parse the field value (constraint macro or struct init or array)
fn parse_field_value(input: ParseStream) -> Result<FieldValue> {
    // Try to parse as array literal first: [elem1, elem2, ...]
    if input.peek(syn::token::Bracket) {
        let content;
        syn::bracketed!(content in input);

        let mut elements = Vec::new();
        while !content.is_empty() {
            // Parse struct initialization in array
            let path: syn::Path = content.parse()?;
            let fields_content;
            syn::braced!(fields_content in content);

            let mut fields = Vec::new();
            while !fields_content.is_empty() {
                let field = parse_field_with_visibility(&fields_content)?;
                fields.push(field);

                if fields_content.peek(Token![,]) {
                    fields_content.parse::<Token![,]>()?;
                }
            }

            elements.push(ArrayElement::StructInit {
                struct_type: path,
                fields,
            });

            // Optional trailing comma between array elements
            if content.peek(Token![,]) {
                content.parse::<Token![,]>()?;
            }
        }

        return Ok(FieldValue::ArrayLiteral { elements });
    }

    // Try to parse as struct initialization: TypeName { fields }
    let fork = input.fork();
    if let Ok(path) = fork.parse::<syn::Path>() {
        // Check if followed by '{'
        if fork.peek(syn::token::Brace) {
            // This is a struct initialization
            input.parse::<syn::Path>()?; // consume the path

            let content;
            syn::braced!(content in input);

            let mut fields = Vec::new();
            while !content.is_empty() {
                let field = parse_field_with_visibility(&content)?;
                fields.push(field);

                // Optional trailing comma
                if content.peek(Token![,]) {
                    content.parse::<Token![,]>()?;
                }
            }

            return Ok(FieldValue::NestedStruct {
                struct_type: path,
                fields,
            });
        }
    }

    // Otherwise, parse as macro invocation
    let mac: syn::Macro = input.parse()?;
    let macro_name = mac
        .path
        .segments
        .last()
        .ok_or_else(|| syn::Error::new(mac.path.span(), "Empty macro path"))?
        .ident
        .to_string();

    match macro_name.as_str() {
        "constraint" => parse_constraint_macro(mac),
        "readOnly" => parse_read_only_macro(mac),
        "enumDefault" => parse_enum_default_macro(mac),
        "textDefault" => parse_text_default_macro(mac),
        "arrayConstraint" => parse_array_constraint_macro(mac),
        _ => {
            let suggestion = match macro_name.as_str() {
                "read_only" => "\n\n💡 Did you mean `readOnly!`? (camelCase)",
                "enum_default" => "\n\n💡 Did you mean `enumDefault!`? (camelCase)",
                "text_default" => "\n\n💡 Did you mean `textDefault!`? (camelCase)",
                "array_constraint" => "\n\n💡 Did you mean `arrayConstraint!`? (camelCase)",
                _ => "",
            };
            Err(syn::Error::new(
                mac.path.span(),
                format!(
                    "Unknown constraint macro: `{}`\n\n\
                    Supported macros:\n\
                    • constraint!(type = T, default = D, min = M, max = X)\n\
                    • readOnly!(type = T, value = V)\n\
                    • enumDefault!(type = T, default = D)\n\
                    • textDefault!(type = [u8; N], text = \"...\")\n\
                    • arrayConstraint!(type = T, count = N, default = D, min = M, max = X){}",
                    macro_name, suggestion
                ),
            ))
        }
    }
}

/// Parse: constraint!(type = T, default = D, min = M, max = X)
fn parse_constraint_macro(mac: syn::Macro) -> Result<FieldValue> {
    let args: ConstraintArgs = mac.parse_body()?;
    Ok(FieldValue::Constraint {
        field_type: args.field_type,
        default: args.default,
        min: args.min,
        max: args.max,
    })
}

struct ConstraintArgs {
    field_type: syn::Type,
    default: Expr,
    min: Expr,
    max: Expr,
}

impl Parse for ConstraintArgs {
    fn parse(input: ParseStream) -> Result<Self> {
        // Parse: type = T
        crate::parse_keyword_as_ident(input, "type")?;
        input.parse::<Token![=]>()?;
        let field_type: syn::Type = input.parse()?;
        input.parse::<Token![,]>()?;

        // Parse: default = D
        crate::parse_keyword_as_ident(input, "default")?;
        input.parse::<Token![=]>()?;
        let default: Expr = input.parse()?;
        input.parse::<Token![,]>()?;

        // Parse: min = M
        crate::parse_keyword_as_ident(input, "min")?;
        input.parse::<Token![=]>()?;
        let min: Expr = input.parse()?;
        input.parse::<Token![,]>()?;

        // Parse: max = X
        crate::parse_keyword_as_ident(input, "max")?;
        input.parse::<Token![=]>()?;
        let max: Expr = input.parse()?;

        Ok(ConstraintArgs {
            field_type,
            default,
            min,
            max,
        })
    }
}

/// Parse: readOnly!(type = T, value = V)
fn parse_read_only_macro(mac: syn::Macro) -> Result<FieldValue> {
    let args: ReadOnlyArgs = mac.parse_body()?;
    Ok(FieldValue::ReadOnly {
        field_type: args.field_type,
        value: args.value,
    })
}

struct ReadOnlyArgs {
    field_type: syn::Type,
    value: Expr,
}

impl Parse for ReadOnlyArgs {
    fn parse(input: ParseStream) -> Result<Self> {
        crate::parse_keyword_as_ident(input, "type")?;
        input.parse::<Token![=]>()?;
        let field_type: syn::Type = input.parse()?;
        input.parse::<Token![,]>()?;

        crate::parse_keyword_as_ident(input, "value")?;
        input.parse::<Token![=]>()?;
        let value: Expr = input.parse()?;
        Ok(ReadOnlyArgs { field_type, value })
    }
}

/// Parse: enumDefault!(type = T, default = D)
fn parse_enum_default_macro(mac: syn::Macro) -> Result<FieldValue> {
    let args: EnumDefaultArgs = mac.parse_body()?;
    Ok(FieldValue::EnumDefault {
        field_type: args.field_type,
        default: args.default,
    })
}

struct EnumDefaultArgs {
    field_type: syn::Type,
    default: Expr,
}

impl Parse for EnumDefaultArgs {
    fn parse(input: ParseStream) -> Result<Self> {
        crate::parse_keyword_as_ident(input, "type")?;
        input.parse::<Token![=]>()?;
        let field_type: syn::Type = input.parse()?;
        input.parse::<Token![,]>()?;

        crate::parse_keyword_as_ident(input, "default")?;
        input.parse::<Token![=]>()?;
        let default: Expr = input.parse()?;
        Ok(EnumDefaultArgs {
            field_type,
            default,
        })
    }
}

/// Parse: textDefault!(type = [u8; N], text = "...")
fn parse_text_default_macro(mac: syn::Macro) -> Result<FieldValue> {
    let args: TextDefaultArgs = mac.parse_body()?;
    Ok(FieldValue::TextDefault {
        field_type: args.field_type,
        text: args.text,
    })
}

struct TextDefaultArgs {
    field_type: syn::Type,
    text: String,
}

impl Parse for TextDefaultArgs {
    fn parse(input: ParseStream) -> Result<Self> {
        crate::parse_keyword_as_ident(input, "type")?;
        input.parse::<Token![=]>()?;
        let field_type: syn::Type = input.parse()?;
        input.parse::<Token![,]>()?;

        crate::parse_keyword_as_ident(input, "text")?;
        input.parse::<Token![=]>()?;
        let text_lit: syn::LitStr = input.parse()?;
        Ok(TextDefaultArgs {
            field_type,
            text: text_lit.value(),
        })
    }
}

/// Parse: arrayConstraint!(type = T, count = N, default = D, min = M, max = X)
fn parse_array_constraint_macro(mac: syn::Macro) -> Result<FieldValue> {
    let args: ArrayConstraintArgs = mac.parse_body()?;
    Ok(FieldValue::ArrayConstraint {
        elem_type: args.elem_type,
        count: args.count,
        default: args.default,
        min: args.min,
        max: args.max,
    })
}

struct ArrayConstraintArgs {
    elem_type: syn::Type,
    count: Expr,
    default: Expr,
    min: Expr,
    max: Expr,
}

impl Parse for ArrayConstraintArgs {
    fn parse(input: ParseStream) -> Result<Self> {
        crate::parse_keyword_as_ident(input, "type")?;
        input.parse::<Token![=]>()?;
        let elem_type: syn::Type = input.parse()?;
        input.parse::<Token![,]>()?;

        crate::parse_keyword_as_ident(input, "count")?;
        input.parse::<Token![=]>()?;
        let count: Expr = input.parse()?;
        input.parse::<Token![,]>()?;

        crate::parse_keyword_as_ident(input, "default")?;
        input.parse::<Token![=]>()?;
        let default: Expr = input.parse()?;
        input.parse::<Token![,]>()?;

        crate::parse_keyword_as_ident(input, "min")?;
        input.parse::<Token![=]>()?;
        let min: Expr = input.parse()?;
        input.parse::<Token![,]>()?;

        crate::parse_keyword_as_ident(input, "max")?;
        input.parse::<Token![=]>()?;
        let max: Expr = input.parse()?;

        Ok(ArrayConstraintArgs {
            elem_type,
            count,
            default,
            min,
            max,
        })
    }
}

/// Helper function to generate field initialization expressions (for nested structs)
fn generate_field_inits(fields: &[FieldInput]) -> Result<Vec<TokenStream>> {
    let mut inits = Vec::new();

    for field in fields {
        let field_name = &field.name;

        let init_expr = match &field.value {
            FieldValue::Constraint { default, .. } => {
                quote! { #default }
            }
            FieldValue::ReadOnly { value, .. } => {
                quote! { #value }
            }
            FieldValue::EnumDefault { default, .. } => {
                quote! { #default }
            }
            FieldValue::TextDefault { field_type, text } => {
                let text_bytes = text.as_bytes();

                // Extract array length from [u8; N] type
                let array_len = if let syn::Type::Array(arr) = field_type {
                    &arr.len
                } else {
                    return Err(syn::Error::new_spanned(
                        field_type,
                        "textDefault! requires array type [u8; N]",
                    ));
                };

                quote! {
                    {
                        let mut arr = [0u8; #array_len];
                        let text = &[#(#text_bytes),*];
                        let len = text.len().min(#array_len);
                        arr[..len].copy_from_slice(&text[..len]);
                        arr
                    }
                }
            }
            FieldValue::ArrayConstraint { default, count, .. } => {
                quote! { [#default; #count] }
            }
            FieldValue::NestedStruct {
                struct_type,
                fields,
            } => {
                // Recursively generate nested initialization
                let nested_inits = generate_field_inits(fields)?;
                quote! {
                    #struct_type {
                        #(#nested_inits),*
                    }
                }
            }
            FieldValue::ArrayLiteral { elements } => {
                // Generate array literal with struct initializations
                let mut elem_inits = Vec::new();
                for elem in elements {
                    match elem {
                        ArrayElement::StructInit {
                            struct_type,
                            fields,
                        } => {
                            let nested_inits = generate_field_inits(fields)?;
                            elem_inits.push(quote! {
                                #struct_type {
                                    #(#nested_inits),*
                                }
                            });
                        }
                    }
                }
                quote! {
                    [#(#elem_inits),*]
                }
            }
        };

        inits.push(quote! { #field_name: #init_expr });
    }

    Ok(inits)
}

/// Generate the final code
fn generate_code(input: StructInput) -> Result<TokenStream> {
    let struct_name = &input.name;
    let vis = &input.vis;

    // Generate field definitions for struct
    let mut field_defs = Vec::new();
    let mut field_inits = Vec::new();
    let mut validation_stmts = Vec::new();
    let mut setter_methods = Vec::new();
    let mut constraint_consts = Vec::new(); // Shared constants for zero duplication

    for field in &input.fields {
        let field_name = &field.name;
        let field_vis = &field.vis;

        let (field_type, init_expr, protocol_attrs) = match &field.value {
            FieldValue::Constraint {
                field_type,
                default,
                min,
                max,
            } => {
                // Generate shared const values - SINGLE SOURCE OF TRUTH
                // Both protocol attributes AND validation code reference these
                // Include struct name to avoid conflicts between structs with same field names
                let const_min_name = syn::Ident::new(
                    &format!(
                        "__{}_{}_MIN",
                        struct_name.to_string().to_uppercase(),
                        field_name.to_string().to_uppercase()
                    ),
                    field_name.span(),
                );
                let const_max_name = syn::Ident::new(
                    &format!(
                        "__{}_{}_MAX",
                        struct_name.to_string().to_uppercase(),
                        field_name.to_string().to_uppercase()
                    ),
                    field_name.span(),
                );

                constraint_consts.push(quote! {
                    const #const_min_name: #field_type = #min;
                    const #const_max_name: #field_type = #max;
                });

                // Protocol attribute references the shared consts
                let protocol_attr = quote! {
                    #[protocol(min = #const_min_name, max = #const_max_name)]
                };

                // Validation references the shared consts
                validation_stmts.push(quote! {
                    if validated.#field_name < #const_min_name {
                        validated.#field_name = #const_min_name;
                    }
                    if validated.#field_name > #const_max_name {
                        validated.#field_name = #const_max_name;
                    }
                });

                // Setter references the shared consts
                let setter_name =
                    syn::Ident::new(&format!("set_{}", field_name), field_name.span());
                setter_methods.push(quote! {
                    #[doc = concat!("Set `", stringify!(#field_name), "` with automatic validation.\n\n")]
                    #[doc = concat!("Value will be clamped to range [", stringify!(#const_min_name), ", ", stringify!(#const_max_name), "].")]
                    pub fn #setter_name(&mut self, value: #field_type) {
                        self.#field_name = if value < #const_min_name {
                            #const_min_name
                        } else if value > #const_max_name {
                            #const_max_name
                        } else {
                            value
                        };
                    }
                });

                (field_type.clone(), quote! { #default }, protocol_attr)
            }
            FieldValue::ReadOnly { field_type, value } => {
                (field_type.clone(), quote! { #value }, quote! {})
            }
            FieldValue::EnumDefault {
                field_type,
                default,
            } => {
                // For enums, we could generate #[protocol(enum_type = "...")] but we'd need the enum name
                // For now, keep it simple - user can add manually if needed for protocol metadata
                (field_type.clone(), quote! { #default }, quote! {})
            }
            FieldValue::TextDefault { field_type, text } => {
                let text_bytes = text.as_bytes();

                // Extract array length from [u8; N] type
                let array_len = if let syn::Type::Array(arr) = field_type {
                    &arr.len
                } else {
                    return Err(syn::Error::new_spanned(
                        field_type,
                        "textDefault! requires array type [u8; N]",
                    ));
                };

                // Generate initialization for [u8; N]
                let init = quote! {
                    {
                        let mut arr = [0u8; #array_len];
                        let text = &[#(#text_bytes),*];
                        let len = text.len().min(#array_len);
                        arr[..len].copy_from_slice(&text[..len]);
                        arr
                    }
                };
                (field_type.clone(), init, quote! {})
            }
            FieldValue::ArrayConstraint {
                elem_type,
                count,
                default,
                min,
                max,
            } => {
                let array_type: syn::Type = parse_quote! { [#elem_type; #count] };
                let init = quote! { [#default; #count] };
                // Generate protocol attribute for array element constraints
                let protocol_attr = quote! {
                    #[protocol(min = #min, max = #max)]
                };
                (array_type, init, protocol_attr)
            }
            FieldValue::NestedStruct {
                struct_type,
                fields,
            } => {
                // Recursively generate initialization for nested struct
                let nested_inits = generate_field_inits(fields)?;
                let init = quote! {
                    #struct_type {
                        #(#nested_inits),*
                    }
                };
                let field_type: syn::Type = parse_quote! { #struct_type };
                (field_type, init, quote! {})
            }
            FieldValue::ArrayLiteral { elements } => {
                // Generate array type and initialization
                let count = elements.len();

                // Infer element type from first element
                let elem_type = match elements.first() {
                    Some(ArrayElement::StructInit { struct_type, .. }) => struct_type.clone(),
                    None => {
                        return Err(syn::Error::new_spanned(
                            field_name,
                            "Array literal must have at least one element",
                        ));
                    }
                };

                // Generate array literal initialization
                let mut elem_inits = Vec::new();
                for elem in elements {
                    match elem {
                        ArrayElement::StructInit {
                            struct_type,
                            fields,
                        } => {
                            let nested_inits = generate_field_inits(fields)?;
                            elem_inits.push(quote! {
                                #struct_type {
                                    #(#nested_inits),*
                                }
                            });
                        }
                    }
                }

                let array_type: syn::Type = parse_quote! { [#elem_type; #count] };
                let init = quote! { [#(#elem_inits),*] };
                (array_type, init, quote! {})
            }
        };

        // Add protocol attributes to the field definition
        field_defs.push(quote! {
            #protocol_attrs
            #field_vis #field_name: #field_type
        });
        field_inits.push(quote! { #field_name: #init_expr });
    }

    Ok(quote! {
        // Shared constraint constants - SINGLE SOURCE OF TRUTH
        // Referenced by: protocol attributes, validation, and setters
        // Module-level so protocol derive can see them
        #(#constraint_consts)*

        #[derive(
            Copy,
            Clone,
            Debug,
            serde::Serialize,
            serde::Deserialize,
            postcard::experimental::max_size::MaxSize,
            supren_protocol::Protocol
        )]
        #[repr(C)]
        #[protocol(kind = "setting")]
        #vis struct #struct_name {
            #(#field_defs),*
        }

        impl #struct_name {
            pub fn const_default() -> Self {
                Self {
                    #(#field_inits),*
                }
            }

            /// Validate and clamp all fields to their constraint ranges.
            /// Returns a corrected copy with all values within valid bounds.
            pub fn validate(&self) -> Self {
                let mut validated = self.clone();
                #(#validation_stmts)*
                validated
            }

            // Auto-generated setter methods with validation
            #(#setter_methods)*
        }

        impl Default for #struct_name {
            fn default() -> Self {
                Self::const_default()
            }
        }
    })
}
