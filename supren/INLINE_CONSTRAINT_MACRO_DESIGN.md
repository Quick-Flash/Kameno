# Inline Constraint Macro Design
**Complete redesign of `#[protocol_defaults]` to support inline struct initialization**

## 1. Overview

The `#[protocol_defaults]` macro must support inline struct initialization syntax where ALL constraints are defined at the point of use, including deeply nested structures. If any field lacks constraint metadata, compilation must fail.

### Design Goals
1. **All-or-nothing constraint definition**: Every primitive field must have a constraint macro
2. **Inline nested initialization**: Struct fields use inline initialization syntax
3. **Deep validation**: Constraints must be extractable from any nesting depth
4. **Type inference**: Infer struct types from initialization syntax
5. **Compile-time enforcement**: Missing constraints = compilation error

---

## 2. Syntax Specification

### 2.1 Simple Fields
```rust
#[protocol_defaults]
struct Settings {
    version: readOnly!(u16, 1),
    volume: constraint!(u8, 25, 0, 100),
    name: textDefault!([u8; 16], "Device"),
    active: enumDefault!(Active, Active::Low),
}
```

**Rules:**
- Field name, colon, constraint macro
- Constraint macro contains: type, default, and optional min/max/value
- No separate type declaration (type comes from macro)

### 2.2 Nested Structs
```rust
#[protocol_defaults]
struct Settings {
    config: SomeConfig {
        field1: constraint!(u8, 10, 0, 100),
        field2: constraint!(u16, 500, 0, 1000),
    },
}
```

**Rules:**
- Field name, colon, **struct type name**, open brace
- Nested fields follow same constraint rules
- Struct type (`SomeConfig`) must already exist
- All fields of `SomeConfig` must be specified

### 2.3 Arrays of Primitives
```rust
#[protocol_defaults]
struct Settings {
    gains: arrayConstraint!(f32, 8, 1.0, 0.0, 10.0), // type, count, default, min, max
}
```

**Rules:**
- Array syntax with constraint inside
- Constraint applied to each element
- Count must be literal or const
- Each element of the array has the same default, min and max
- Saves space as each element shares the same default, min and max

### 2.4 Arrays of Structs
```rust
#[protocol_defaults]
struct Settings {
    switches: [
        TwoPosSwitchConfig {
            pin: InputConfig {
                pin: constraint!(u8, 15, 0, 31),
                active: enumDefault!(Active, Active::Low),
            },
        },
        TwoPosSwitchConfig {
            pin: InputConfig {
                pin: constraint!(u8, 16, 0, 31),
                active: enumDefault!(Active, Active::Low),
            },
        },
    ],
}
```

**Rules:**
- Array literal with multiple struct initializations
- Each element fully specified
- All elements must have same struct type
- Count inferred from array length

### 2.5 Complete Example (from plan)
```rust
#[protocol_defaults]
struct GlobalSettings {
    version: readOnly!(u16, 1),
    active_profile: constraint!(u8, 0, 0, 63),
    target_fps: constraint!(u8, 60, 10, 60),
    volume: constraint!(u8, 25, 0, 100),
    startup_time: constraint!(u16, 3000, 0, 10000),
    animation_time: constraint!(u16, 2000, 0, 5000),
    io_config: RadioIOConfig {
        ui: UIButtonsConfig {
            left: InputConfig {
                pin: constraint!(u8, 0, 0, 31),
                active: enumDefault!(Active, Active::Low),
            },
            up: InputConfig {
                pin: constraint!(u8, 1, 0, 31),
                active: enumDefault!(Active, Active::Low),
            },
            // ... more buttons
        },
        encoder: EncoderConfig {
            a: InputConfig {
                pin: constraint!(u8, 5, 0, 31),
                active: enumDefault!(Active, Active::Low),
            },
            b: InputConfig {
                pin: constraint!(u8, 6, 0, 31),
                active: enumDefault!(Active, Active::Low),
            },
        },
        trims: TrimButtonsConfig { /* ... */ },
        switches: SwitchesConfig {
            two_pos: [
                TwoPosSwitchConfig {
                    pin: InputConfig {
                        pin: constraint!(u8, 15, 0, 31),
                        active: enumDefault!(Active, Active::Low),
                    },
                },
                // ... 3 more switches
            ],
            three_pos: [
                ThreePosSwitchConfig {
                    high: InputConfig {
                        pin: constraint!(u8, 19, 0, 31),
                        active: enumDefault!(Active, Active::Low),
                    },
                    low: InputConfig {
                        pin: constraint!(u8, 20, 0, 31),
                        active: enumDefault!(Active, Active::Low),
                    },
                },
                // ... 3 more switches
            ],
        },
    },
}
```

---

## 3. Parsing Strategy

### 3.1 Field Value Classification
For each field, the value after the colon can be:
1. **Constraint macro**: `constraint!(...)`
2. **Struct initialization**: `TypeName { fields }`
3. **Array literal**: `[elements]`
4. **Array with constraint**: `[constraint!(...); N]`

### 3.2 Parsing Algorithm

```
parse_field(field):
    field_name = field.ident
    field_value = field.ty (actually the value in struct init syntax)
    
    if field_value is macro_invocation:
        // Case 1: constraint!(u8, 0, 0, 100)
        return parse_constraint_macro(field_value)
    
    elif field_value is struct_expression:
        // Case 2: TypeName { field1: ..., field2: ... }
        struct_type = field_value.path (TypeName)
        nested_fields = field_value.fields
        
        // Recursively parse each nested field
        parsed_nested = []
        for nested_field in nested_fields:
            parsed_nested.append(parse_field(nested_field))
        
        return NestedStruct(struct_type, parsed_nested)
    
    elif field_value is array_expression:
        // Case 3: [elem1, elem2, ...] or [constraint!(...); N]
        if is_repeat_array(field_value):
            // [constraint!(...); N]
            constraint = parse_constraint_macro(field_value.elem)
            count = field_value.count
            return ArrayWithConstraint(constraint, count)
        else:
            // [elem1, elem2, ...]
            elements = []
            for elem in field_value.elems:
                elements.append(parse_struct_init(elem))
            return ArrayOfStructs(elements)
    
    else:
        return error("Field must have constraint or struct initialization")
```

### 3.3 Constraint Macro Parsing

Each constraint macro has this structure:
```
constraint!(type, default, min, max)
readOnly!(type, value)
enumDefault!(type, default)
textDefault!(type, text)
```

Parse as:
```rust
struct ConstraintInfo {
    macro_name: String,  // "constraint", "readOnly", etc.
    field_type: syn::Type,
    default: syn::Expr,
    min: Option<syn::Expr>,
    max: Option<syn::Expr>,
}
```

---

## 4. Code Generation Strategy

### 4.1 Struct Definition Generation

**Input:**
```rust
#[protocol_defaults]
struct GlobalSettings {
    version: readOnly!(u16, 1),
    volume: constraint!(u8, 25, 0, 100),
    config: SomeConfig {
        field1: constraint!(u8, 10, 0, 100),
    },
}
```

**Output:**
```rust
#[derive(Copy, Clone, Debug, serde::Serialize, serde::Deserialize, 
         postcard::experimental::max_size::MaxSize, supren_protocol::Protocol)]
#[repr(C)]
pub struct GlobalSettings {
    pub version: u16,
    pub volume: u8,
    pub config: SomeConfig,
}
```

**Algorithm:**
```
generate_struct_definition(parsed_fields):
    field_defs = []
    
    for field in parsed_fields:
        field_name = field.name
        
        if field is ConstraintField:
            field_type = field.constraint.field_type
        elif field is NestedStruct:
            field_type = field.struct_type
        elif field is ArrayWithConstraint:
            elem_type = field.constraint.field_type
            count = field.count
            field_type = [elem_type; count]
        elif field is ArrayOfStructs:
            elem_type = infer_type_from_first_element(field.elements)
            count = len(field.elements)
            field_type = [elem_type; count]
        
        field_defs.append(quote! { pub #field_name: #field_type })
    
    return quote! {
        #[derive(Copy, Clone, Debug, serde::Serialize, serde::Deserialize,
                 postcard::experimental::max_size::MaxSize, supren_protocol::Protocol)]
        #[repr(C)]
        pub struct #struct_name {
            #(#field_defs),*
        }
    }
```

### 4.2 const_default() Generation

**Algorithm:**
```
generate_const_default(parsed_fields):
    field_inits = []
    
    for field in parsed_fields:
        field_name = field.name
        
        if field is ConstraintField:
            init_expr = field.constraint.default
        
        elif field is NestedStruct:
            // Recursively generate initialization
            nested_inits = generate_struct_init(field.nested_fields)
            init_expr = quote! {
                #struct_type {
                    #(#nested_inits),*
                }
            }
        
        elif field is ArrayWithConstraint:
            default_val = field.constraint.default
            count = field.count
            init_expr = quote! { [#default_val; #count] }
        
        elif field is ArrayOfStructs:
            // Generate each element initialization
            elem_inits = []
            for elem in field.elements:
                elem_inits.append(generate_struct_init(elem.fields))
            init_expr = quote! { [#(#elem_inits),*] }
        
        field_inits.append(quote! { #field_name: #init_expr })
    
    return quote! {
        impl #struct_name {
            pub fn const_default() -> Self {
                Self {
                    #(#field_inits),*
                }
            }
        }
    }
```

### 4.3 Default Trait Implementation

```rust
impl Default for #struct_name {
    fn default() -> Self {
        Self::const_default()
    }
}
```

---

## 5. Type Checking & Validation

### 5.1 Nested Struct Validation

When parsing:
```rust
config: SomeConfig {
    field1: constraint!(u8, 10, 0, 100),
}
```

**Validation steps:**
1. Verify `SomeConfig` type exists in scope
2. Check that ALL fields of `SomeConfig` are specified
3. Ensure no extra fields are provided
4. Type-check each field's constraint against `SomeConfig`'s field types

**Implementation approach:**
- Cannot verify struct fields at macro expansion time (no type info)
- Generate code that will fail compilation if mismatch
- Rely on Rust's type checker for final validation

### 5.2 Array Struct Validation

For array literals:
```rust
switches: [
    TwoPosSwitchConfig { pin: ... },
    TwoPosSwitchConfig { pin: ... },
]
```

**Validation:**
1. All elements must have same struct type
2. Count all elements to generate array type
3. Each element validated recursively

### 5.3 Constraint Completeness

**Rule:** Every primitive field must have a constraint macro.

**Enforcement:**
- Parser only accepts:
  - Constraint macros for primitive types
  - Struct initializations (which must recursively contain constraint macros)
  - Arrays (of constraints or structs)
- Any other syntax = compilation error

**Example that should fail:**
```rust
#[protocol_defaults]
struct Settings {
    volume: u8,  // ERROR: No constraint macro
}
```

---

## 6. Edge Cases & Considerations

### 6.1 Macro Hygiene
- Generated code must not conflict with user code
- Use fully qualified paths: `serde::Serialize`, not `Serialize`
- Avoid generating identifiers that could shadow user variables

### 6.2 Const vs Non-Const
- `const_default()` should be a regular function, not `const fn`
- Struct initializations may use non-const expressions
- Arrays may require runtime initialization

### 6.3 Repr and Alignment
- Always use `#[repr(C)]` for consistent memory layout
- Required for flash storage and protocol serialization
- Struct field order must be preserved

### 6.4 Span Preservation
- Preserve original spans for better error messages
- When parsing fails, point to exact location in source

### 6.5 Recursive Depth Limits
- Macro recursion limits in Rust
- May need to limit nesting depth (but should be deep enough for realistic use)
- Current example has 4 levels: GlobalSettings → RadioIOConfig → UIButtonsConfig → InputConfig

---

## 7. Implementation Phases

### Phase 1: Simple Fields Only
**Goal:** Parse and generate code for simple constraint fields
```rust
#[protocol_defaults]
struct Settings {
    version: readOnly!(u16, 1),
    volume: constraint!(u8, 25, 0, 100),
}
```

**Tasks:**
- Parse constraint macro invocations
- Extract type, default, min/max
- Generate struct definition
- Generate const_default()
- Generate Default trait impl

**Test cases:**
- All constraint types: constraint, readOnly, enumDefault, textDefault
- Verify correct types extracted
- Verify correct defaults generated

### Phase 2: One Level Nesting
**Goal:** Support struct initialization one level deep
```rust
#[protocol_defaults]
struct Settings {
    config: SomeConfig {
        field1: constraint!(u8, 10, 0, 100),
        field2: enumDefault!(Active, Active::Low),
    },
}
```

**Tasks:**
- Parse struct expression syntax
- Extract struct type name
- Recursively parse nested fields
- Generate nested initialization in const_default()
- Validate struct type exists

**Test cases:**
- Single nested struct
- Multiple fields in nested struct
- Mixed constraint types in nested struct

### Phase 3: Array Support
**Goal:** Support array literals and array constraints
```rust
#[protocol_defaults]
struct Settings {
    // Array with constraint
    gains: [constraint!(f32, 1.0, 0.0, 10.0); 8],
    
    // Array of structs
    switches: [
        SwitchConfig { pin: constraint!(u8, 0, 0, 31) },
        SwitchConfig { pin: constraint!(u8, 1, 0, 31) },
    ],
}
```

**Tasks:**
- Parse array expressions
- Distinguish repeat arrays from literal arrays
- Count literal array elements
- Generate array initialization code
- Handle arrays of structs

**Test cases:**
- Repeat array with constraint
- Literal array with 1 element
- Literal array with multiple elements
- Array of nested structs

### Phase 4: Deep Nesting
**Goal:** Support arbitrary nesting depth
```rust
#[protocol_defaults]
struct GlobalSettings {
    io_config: RadioIOConfig {
        ui: UIButtonsConfig {
            left: InputConfig {
                pin: constraint!(u8, 0, 0, 31),
                active: enumDefault!(Active, Active::Low),
            },
            // ... more buttons
        },
        switches: SwitchesConfig {
            two_pos: [
                TwoPosSwitchConfig {
                    pin: InputConfig {
                        pin: constraint!(u8, 15, 0, 31),
                        active: enumDefault!(Active, Active::Low),
                    },
                },
                // ... more switches
            ],
        },
    },
}
```

**Tasks:**
- Ensure recursion works at any depth
- Handle nested structs within arrays within structs
- Optimize for compilation time
- Add recursion depth safety checks

**Test cases:**
- 4+ levels of nesting
- Arrays within nested structs
- Nested structs within arrays
- Full GlobalSettings from plan

### Phase 5: Error Messages & Polish
**Goal:** Excellent error messages for common mistakes

**Tasks:**
- Clear error when constraint is missing
- Clear error when struct field is missing
- Clear error when struct field is extra
- Clear error when type mismatch
- Helpful suggestions (e.g., "did you mean constraint!(...)?")

**Test cases:**
- Missing constraint on primitive field
- Missing nested struct field
- Typo in struct field name
- Wrong constraint type for field

---

## 8. Testing Strategy

### 8.1 Unit Tests (in supren-settings-macros)
- Test each parsing function in isolation
- Test constraint extraction
- Test struct initialization parsing
- Test array parsing
- Mock/simplified structs for testing

### 8.2 Integration Tests (in supren-settings-macros/tests)
- Test complete macro expansions
- Verify generated code compiles
- Test with real struct types
- Test all constraint combinations
- Test nesting up to 4 levels

### 8.3 End-to-End Tests (in supren-core)
- Full GlobalSettings from plan
- Full Profile from plan
- Verify storage integration works
- Verify serialization works
- Verify const_default() produces correct values

### 8.4 Negative Tests
- Should fail: primitive without constraint
- Should fail: missing nested field
- Should fail: extra nested field
- Should fail: wrong struct type
- Verify error messages are helpful

---

## 9. Migration Plan

### 9.1 Backup Current Implementation
- Save current working macro code
- Document what works today
- Keep as reference

### 9.2 Incremental Rollout
1. Implement Phase 1 (simple fields)
2. Test with Profile struct (simple, no nesting)
3. Implement Phase 2 (one level nesting)
4. Test with InputConfig → simple parent
5. Implement Phase 3 (arrays)
6. Test with SwitchesConfig
7. Implement Phase 4 (deep nesting)
8. Test with full GlobalSettings

### 9.3 Validation at Each Step
- All existing tests must pass
- cargo xtask build-release must succeed
- No regressions in functionality

---

## 10. Example Transformations

### Example 1: Simple Profile
**Input:**
```rust
#[protocol_defaults]
struct Profile {
    name: textDefault!([u8; 16], ""),
    counter: constraint!(u32, 0, 0, 4294967295),
    brightness: constraint!(u8, 128, 0, 255),
}
```

**Generated:**
```rust
#[derive(Copy, Clone, Debug, serde::Serialize, serde::Deserialize,
         postcard::experimental::max_size::MaxSize, supren_protocol::Protocol)]
#[repr(C)]
pub struct Profile {
    pub name: [u8; 16],
    pub counter: u32,
    pub brightness: u8,
}

impl Profile {
    pub fn const_default() -> Self {
        Self {
            name: {
                let mut arr = [0u8; 16];
                let text = b"";
                let len = text.len().min(16);
                arr[..len].copy_from_slice(&text[..len]);
                arr
            },
            counter: 0,
            brightness: 128,
        }
    }
}

impl Default for Profile {
    fn default() -> Self {
        Self::const_default()
    }
}
```

### Example 2: Nested InputConfig
**Input:**
```rust
#[protocol_defaults]
struct Settings {
    button: InputConfig {
        pin: constraint!(u8, 5, 0, 31),
        active: enumDefault!(Active, Active::Low),
    },
}
```

**Generated:**
```rust
#[derive(Copy, Clone, Debug, serde::Serialize, serde::Deserialize,
         postcard::experimental::max_size::MaxSize, supren_protocol::Protocol)]
#[repr(C)]
pub struct Settings {
    pub button: InputConfig,
}

impl Settings {
    pub fn const_default() -> Self {
        Self {
            button: InputConfig {
                pin: 5,
                active: Active::Low,
            },
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self::const_default()
    }
}
```

### Example 3: Array of Structs
**Input:**
```rust
#[protocol_defaults]
struct Settings {
    switches: [
        SwitchConfig {
            pin: constraint!(u8, 15, 0, 31),
        },
        SwitchConfig {
            pin: constraint!(u8, 16, 0, 31),
        },
    ],
}
```

**Generated:**
```rust
#[derive(Copy, Clone, Debug, serde::Serialize, serde::Deserialize,
         postcard::experimental::max_size::MaxSize, supren_protocol::Protocol)]
#[repr(C)]
pub struct Settings {
    pub switches: [SwitchConfig; 2],
}

impl Settings {
    pub fn const_default() -> Self {
        Self {
            switches: [
                SwitchConfig { pin: 15 },
                SwitchConfig { pin: 16 },
            ],
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self::const_default()
    }
}
```

---

## 11. Success Criteria

The macro redesign is successful when:

1. ✅ **Plan example compiles**: The full GlobalSettings from PROTOCOL_SETTINGS_STORAGE_PLAN.md compiles without modification
2. ✅ **Constraint enforcement**: Removing any constraint macro causes compilation failure
3. ✅ **Deep nesting works**: 4+ levels of nesting supported
4. ✅ **Arrays work**: Both literal arrays and repeat arrays supported
5. ✅ **No regressions**: All existing tests pass
6. ✅ **Binary builds**: cargo xtask build-release succeeds
7. ✅ **Storage integration**: Settings can be saved/loaded from flash
8. ✅ **Clear errors**: Helpful error messages for common mistakes
9. ✅ **Type safety**: Rust's type checker validates all generated code
10. ✅ **Documentation**: Clear examples of all syntax variants

---

## 12. Technical Notes

### 12.1 Syn Parsing
The macro will use `syn::parse` to handle:
- `syn::ExprStruct` for struct initializations
- `syn::ExprArray` for array literals
- `syn::Macro` for constraint macro invocations
- `syn::FieldValue` for field assignments

### 12.2 Quote Generation
Use `quote!` macro for code generation with proper hygiene.

### 12.3 Error Handling
Use `syn::Error` with spans for precise error locations.

### 12.4 Proc Macro Debugging
- Use `RUST_LOG=debug` for macro expansion debugging
- Use `cargo expand` to see generated code
- Add debug prints during development (removed in production)

---

## 13. Open Questions

1. **Const evaluation**: Can we make const_default() truly const, or must it be a regular function?
   - **Decision**: Regular function, since text_default! and nested init may not be const-compatible

2. **Partial specifications**: Should we allow referencing a struct without specifying all fields if it already has #[protocol_defaults]?
   - **Decision**: No. All fields must be specified inline. This ensures complete constraint tree in one place.

3. **Macro hygiene**: Should generated code use `crate::` paths or fully qualified paths?
   - **Decision**: Fully qualified paths (e.g., `serde::Serialize`) for maximum compatibility

4. **Error verbosity**: How detailed should error messages be?
   - **Decision**: Very detailed. This is a power-user macro, errors should guide users to correct usage.

---

## 14. Summary

This design document specifies a complete redesign of `#[protocol_defaults]` to support inline struct initialization with deep nesting. The implementation will proceed in 5 phases, with each phase building on the previous. Success means the example from PROTOCOL_SETTINGS_STORAGE_PLAN.md compiles and works correctly.

**Next Steps:**
1. Review this design with stakeholders
2. Create implementation plan for Phase 1
3. Set up test infrastructure
4. Begin Phase 1 implementation
