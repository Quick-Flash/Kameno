# Phase 1: Macro Infrastructure Implementation

**Goal:** Build all constraint macros and proc macros for settings definition  
**Timeline:** Week 1  
**Status:** ✅ **COMPLETE**

---

## Overview

Phase 1 builds the foundation for the protocol settings system. We'll implement:
1. **7 declarative macros** - Simple token replacement for constraint syntax
2. **2 proc macros** - Complex AST parsing for code generation
3. **Validation** - Compile-time checking of constraints
4. **Tests** - Verify macro expansion works correctly

---

## Step 1: Project Structure Setup

### Create New Crate: `supren-settings-macros`

**Location:** `c:\dev\Supren\supren\crates\supren-settings-macros`

**Purpose:** Houses all proc macros (must be separate crate per Rust rules)

**Files to create:**
```
supren-settings-macros/
├── Cargo.toml
├── src/
│   ├── lib.rs                    # Exports all macros
│   ├── declarative.rs            # Declarative macros (constraint!, read_only!, etc.)
│   ├── protocol_defaults.rs      # #[protocol_defaults] proc macro
│   ├── protocol_settings.rs      # #[protocol_settings] proc macro
│   ├── validation.rs             # Compile-time constraint validation
│   └── codegen.rs                # Code generation helpers
└── tests/
    ├── declarative_tests.rs
    ├── protocol_defaults_tests.rs
    └── protocol_settings_tests.rs
```

### Cargo.toml
```toml
[package]
name = "supren-settings-macros"
version = "0.1.0"
edition = "2024"

[lib]
proc-macro = true

[dependencies]
syn = { version = "2.0", features = ["full", "extra-traits"] }
quote = "1.0"
proc-macro2 = "1.0"

[dev-dependencies]
trybuild = "1.0"  # For testing macro expansion
```

---

## Step 2: Declarative Macros

**File:** `src/declarative.rs`

These are simple token-replacement macros that capture constraint metadata.

### 2.1 `constraint!()` - Numeric constraints

**Input:**
```rust
volume: constraint!(type = u8, default = 25, min = 0, max = 100),
```

**Output (runtime):**
```rust
volume: 25u8,  // Just the default value at runtime
```

**Captured metadata:** Type, default, min, max (for proc macro to extract)

**Implementation:**
```rust
#[macro_export]
macro_rules! constraint {
    (type = $ty:ty, default = $default:expr, min = $min:expr, max = $max:expr) => {
        $default as $ty
    };
}
```

**Variants needed:**
- All must support const expressions in default/min/max
- Must work with: u8, u16, u32, u64, i8, i16, i32, i64, f32, f64

### 2.2 `read_only!()` - Immutable fields

**Input:**
```rust
version: read_only!(type = u16, value = VERSION),
```

**Output:**
```rust
version: VERSION as u16,
```

**Implementation:**
```rust
#[macro_export]
macro_rules! read_only {
    (type = $ty:ty, value = $value:expr) => {
        $value as $ty
    };
}
```

### 2.3 `enum_default!()` - Enum fields

**Input:**
```rust
active: enum_default!(type = Active, default = Active::Low),
```

**Output:**
```rust
active: Active::Low,
```

**Implementation:**
```rust
#[macro_export]
macro_rules! enum_default {
    (type = $ty:ty, default = $default:expr) => {
        $default
    };
}
```

### 2.4 `text_default!()` - Text/byte arrays

**Input:**
```rust
name: text_default!(type = [u8; 16], text = "Profile"),
```

**Output:**
```rust
name: {
    let mut arr = [0u8; 16];
    let bytes = "Profile".as_bytes();
    let len = bytes.len().min(16);
    arr[..len].copy_from_slice(&bytes[..len]);
    arr
},
```

**Implementation:**
```rust
#[macro_export]
macro_rules! text_default {
    (type = [$ty:ty; $len:expr], text = $text:expr) => {{
        let mut arr = [0 as $ty; $len];
        let bytes = $text.as_bytes();
        let len = bytes.len().min($len);
        arr[..len].copy_from_slice(&bytes[..len]);
        arr
    }};
}
```

### 2.5 `array_default!()` - Primitive arrays

**Input:**
```rust
coefficients: array_default!(type = f32, count = 8, default = 0.0, min = -1.0, max = 1.0),
```

**Output:**
```rust
coefficients: [0.0f32; 8],
```

**Implementation:**
```rust
#[macro_export]
macro_rules! array_default {
    (type = $ty:ty, count = $count:expr, default = $default:expr, min = $min:expr, max = $max:expr) => {
        [$default as $ty; $count]
    };
}
```

### 2.6 `nested!()` - Nested struct composition

**Input:**
```rust
io_config: nested!(RadioIOConfig),
```

**Output:**
```rust
io_config: RadioIOConfig::const_default(),
```

**Implementation:**
```rust
#[macro_export]
macro_rules! nested {
    ($ty:ty) => {
        <$ty>::const_default()
    };
}
```

### 2.7 `array_nested!()` - Arrays of nested structs

**Input:**
```rust
two_pos: array_nested!(type = TwoPosSwitchConfig, count = 4),
```

**Output:**
```rust
two_pos: [TwoPosSwitchConfig::const_default(); 4],
```

**Implementation:**
```rust
#[macro_export]
macro_rules! array_nested {
    (type = $ty:ty, count = $count:expr) => {
        [<$ty>::const_default(); $count]
    };
}
```

**Test file:** `tests/declarative_tests.rs`
```rust
#[test]
fn test_constraint_expansion() {
    let volume = constraint!(type = u8, default = 25, min = 0, max = 100);
    assert_eq!(volume, 25u8);
}

#[test]
fn test_constraint_const_expr() {
    const MAX: u8 = 100;
    let volume = constraint!(type = u8, default = 25, min = 0, max = MAX);
    assert_eq!(volume, 25u8);
}

#[test]
fn test_text_default() {
    let name = text_default!(type = [u8; 8], text = "Hello");
    assert_eq!(&name[..5], b"Hello");
    assert_eq!(&name[5..], &[0u8; 3]);
}

// More tests...
```

---

## Step 3: `#[protocol_defaults]` Proc Macro

**File:** `src/protocol_defaults.rs`

This is the complex part - parses the struct definition and generates code.

### What it does:

**Input:**
```rust
#[protocol_defaults]
struct GlobalSettings {
    version: read_only!(type = u16, value = VERSION),
    volume: constraint!(type = u8, default = 25, min = 0, max = 100),
    io_config: nested!(RadioIOConfig),
}
```

**Output (generated):**
```rust
// 1. The actual struct definition
#[derive(Serialize, Deserialize, Debug, Clone, MaxSize, supren_protocol::Protocol)]
#[repr(C)]
pub struct GlobalSettings {
    pub version: u16,
    pub volume: u8,
    pub io_config: RadioIOConfig,
}

// 2. Protocol attributes (for Protocol derive to read)
impl GlobalSettings {
    #[doc(hidden)]
    pub const __PROTOCOL_FIELD_version: (&'static str, FieldConstraint) = (
        "version",
        FieldConstraint::ReadOnly { value: VERSION }
    );
    
    #[doc(hidden)]
    pub const __PROTOCOL_FIELD_volume: (&'static str, FieldConstraint) = (
        "volume",
        FieldConstraint::Range { 
            default: 25,
            min: 0,
            max: 100,
        }
    );
    
    // ... more fields
}

// 3. const_default() function
impl GlobalSettings {
    pub const fn const_default() -> Self {
        Self {
            version: VERSION as u16,
            volume: 25u8,
            io_config: RadioIOConfig::const_default(),
        }
    }
}
```

### Implementation Strategy:

```rust
use proc_macro::TokenStream;
use quote::quote;
use syn::{parse_macro_input, DeriveInput, Field, Expr};

#[proc_macro_attribute]
pub fn protocol_defaults(_attr: TokenStream, item: TokenStream) -> TokenStream {
    let input = parse_macro_input!(item as DeriveInput);
    
    // 1. Extract struct name and fields
    let struct_name = &input.ident;
    let fields = match &input.data {
        syn::Data::Struct(data) => &data.fields,
        _ => panic!("#[protocol_defaults] only works on structs"),
    };
    
    // 2. Parse each field to extract:
    //    - Field name
    //    - Field type (extract from macro call)
    //    - Constraint metadata (from macro arguments)
    let mut field_defs = Vec::new();
    let mut field_constraints = Vec::new();
    let mut field_defaults = Vec::new();
    
    for field in fields {
        let field_name = field.ident.as_ref().unwrap();
        let field_expr = &field.ty;  // This is the macro call
        
        // Parse the macro call to extract type and constraints
        let (field_type, constraint, default_value) = parse_constraint_macro(field_expr);
        
        field_defs.push(quote! {
            pub #field_name: #field_type
        });
        
        field_constraints.push(quote! {
            #[doc(hidden)]
            pub const __PROTOCOL_FIELD_#field_name: (&'static str, FieldConstraint) = (
                stringify!(#field_name),
                #constraint
            );
        });
        
        field_defaults.push(quote! {
            #field_name: #default_value
        });
    }
    
    // 3. Generate the output
    let output = quote! {
        #[derive(Serialize, Deserialize, Debug, Clone, MaxSize, supren_protocol::Protocol)]
        #[repr(C)]
        pub struct #struct_name {
            #(#field_defs),*
        }
        
        impl #struct_name {
            #(#field_constraints)*
            
            pub const fn const_default() -> Self {
                Self {
                    #(#field_defaults),*
                }
            }
        }
    };
    
    output.into()
}

fn parse_constraint_macro(expr: &Type) -> (Type, TokenStream, TokenStream) {
    // Parse the macro call to extract:
    // 1. Type (from type = ...)
    // 2. Constraint metadata (for FieldConstraint enum)
    // 3. Default value (for const_default())
    
    // This is complex - need to match on macro name and arguments
    // Use syn to parse the macro invocation
    todo!("Implement macro parsing")
}
```

### Challenges:

1. **Parsing macro calls as types** - The field type is actually a macro invocation
2. **Extracting named parameters** - Need to parse `type = u8, default = 25, ...`
3. **Validation** - Check default is within min/max at compile time
4. **Error messages** - Provide helpful errors with span information

**Test file:** `tests/protocol_defaults_tests.rs`
```rust
use supren_settings_macros::protocol_defaults;

#[protocol_defaults]
struct TestStruct {
    value: constraint!(type = u8, default = 50, min = 0, max = 100),
}

#[test]
fn test_struct_generated() {
    let s = TestStruct::const_default();
    assert_eq!(s.value, 50);
}

#[test]
fn test_constraint_metadata() {
    // Check that __PROTOCOL_FIELD_value const exists
    let (_name, _constraint) = TestStruct::__PROTOCOL_FIELD_value;
}
```

---

## Step 4: `#[protocol_settings]` Proc Macro

**File:** `src/protocol_settings.rs`

This macro wraps the entire settings container and generates storage code.

### What it does:

**Input:**
```rust
#[protocol_settings]
struct Settings {
    #[protocol(instances = 1)]
    global: GlobalSettings,
    
    #[protocol(instances = 64)]
    profiles: Profile,
}
```

**Output (generated):**
```rust
// 1. The container struct (not really used, just for type grouping)
struct Settings;

// 2. Auto-assign storage keys
impl StorageEntity for GlobalSettings {
    const STORAGE_KEY: u16 = 1;
    const IS_INSTANCED: bool = false;
}

impl StorageEntity for Profile {
    const STORAGE_KEY: u16 = 2;  // Base key
    const IS_INSTANCED: bool = true;
    const INSTANCE_COUNT: usize = 64;
}

// 3. Generate cache structure
pub struct AppCache {
    pub global_settings: GlobalSettings,
    pub active_profile: Profile,
}

// 4. Generate accessor functions (Phase 2 work)
// pub fn get_cached_global_settings() -> &'static GlobalSettings { ... }
// etc.
```

### Implementation Strategy:

```rust
#[proc_macro_attribute]
pub fn protocol_settings(_attr: TokenStream, item: TokenStream) -> TokenStream {
    let input = parse_macro_input!(item as DeriveInput);
    
    // 1. Extract fields with #[protocol(instances = N)]
    let fields = extract_protocol_fields(&input);
    
    // 2. Auto-assign storage keys sequentially
    let mut storage_key = 1u16;
    let mut storage_impls = Vec::new();
    let mut cache_fields = Vec::new();
    
    for field in fields {
        let field_type = &field.ty;
        let instances = field.instances;
        
        if instances == 1 {
            // Non-instanced
            storage_impls.push(quote! {
                impl StorageEntity for #field_type {
                    const STORAGE_KEY: u16 = #storage_key;
                    const IS_INSTANCED: bool = false;
                }
            });
            
            cache_fields.push(quote! {
                pub #field_name: #field_type
            });
            
            storage_key += 1;
        } else {
            // Instanced
            storage_impls.push(quote! {
                impl StorageEntity for #field_type {
                    const STORAGE_KEY: u16 = #storage_key;
                    const IS_INSTANCED: bool = true;
                    const INSTANCE_COUNT: usize = #instances;
                }
            });
            
            // Only cache "active" instance for instanced types
            let active_name = format_ident!("active_{}", field_name);
            cache_fields.push(quote! {
                pub #active_name: #field_type
            });
            
            storage_key += instances;
        }
    }
    
    // 3. Generate output
    let output = quote! {
        #(#storage_impls)*
        
        pub struct AppCache {
            #(#cache_fields),*
        }
    };
    
    output.into()
}
```

**Test file:** `tests/protocol_settings_tests.rs`

---

## Step 5: Validation

**File:** `src/validation.rs`

Compile-time checks for constraint validity.

### Validations needed:

1. **Default within range:**
   ```rust
   constraint!(type = u8, default = 300, min = 0, max = 255)  // ❌ Error!
   ```

2. **Min < Max:**
   ```rust
   constraint!(type = u8, default = 50, min = 100, max = 50)  // ❌ Error!
   ```

3. **Type consistency:**
   ```rust
   field: u16 = constraint!(type = u8, default = 50, ...)  // ❌ Error!
   ```

4. **Required fields:**
   ```rust
   #[protocol_defaults]
   struct Bad {
       field: u8,  // ❌ Error: no constraint!
   }
   ```

### Implementation:

Use `syn::Error` with span information for helpful errors:

```rust
pub fn validate_constraint(
    default: &Expr,
    min: &Expr,
    max: &Expr,
    span: Span,
) -> Result<(), syn::Error> {
    // Try to evaluate const expressions at compile time
    // If we can evaluate them, check constraints
    // Otherwise, emit warning that we can't validate
    
    if let (Some(d), Some(mn), Some(mx)) = (eval_const(default), eval_const(min), eval_const(max)) {
        if mn > mx {
            return Err(syn::Error::new(span, format!("min ({}) > max ({})", mn, mx)));
        }
        if d < mn || d > mx {
            return Err(syn::Error::new(span, format!("default ({}) not in range [{}, {}]", d, mn, mx)));
        }
    }
    
    Ok(())
}

fn eval_const(expr: &Expr) -> Option<i64> {
    // Try to evaluate simple const expressions
    // This is limited but handles literals and simple math
    match expr {
        Expr::Lit(lit) => { /* extract value */ },
        Expr::Binary(bin) => { /* handle +, -, *, / */ },
        _ => None,
    }
}
```

---

## Step 6: Integration & Testing

### 6.1 Update supren-core to use macros

**File:** `crates/supren-core/Cargo.toml`
```toml
[dependencies]
supren-settings-macros = { path = "../supren-settings-macros" }
```

### 6.2 Simple test case

**File:** `crates/supren-core/src/test_settings.rs`
```rust
use supren_settings_macros::*;

#[protocol_defaults]
struct SimpleSettings {
    value: constraint!(type = u8, default = 50, min = 0, max = 100),
}

#[protocol_settings]
struct TestSettings {
    #[protocol(instances = 1)]
    simple: SimpleSettings,
}

#[test]
fn test_simple_settings() {
    let s = SimpleSettings::const_default();
    assert_eq!(s.value, 50);
}
```

### 6.3 Build and verify

```bash
cd c:\dev\Supren\supren
cargo build -p supren-settings-macros
cargo test -p supren-settings-macros
cargo build -p supren-core
```

---

## Deliverables Checklist

- [ ] Create `supren-settings-macros` crate
- [ ] Implement 7 declarative macros
- [ ] Implement `#[protocol_defaults]` proc macro
- [ ] Implement `#[protocol_settings]` proc macro  
- [ ] Add compile-time validation
- [ ] Write unit tests for all macros
- [ ] Integration test in supren-core
- [ ] Documentation for macro usage
- [ ] Error messages are clear and helpful

---

## Success Criteria

**Functionality:**
- [ ] All declarative macros expand correctly
- [ ] `#[protocol_defaults]` generates struct + const_default()
- [ ] `#[protocol_settings]` generates StorageEntity impls
- [ ] Constraint validation catches errors at compile time

**Testing:**
- [ ] All macro tests pass
- [ ] Integration test compiles and runs
- [ ] Error messages tested with invalid input

**Code Quality:**
- [ ] Clean separation of concerns
- [ ] Well-documented code
- [ ] Follows Rust macro best practices

---

## Next Steps After Phase 1

Once macros work:
- **Phase 2:** Generate cache and accessor functions
- **Phase 3:** Convert actual settings to use new system
- **Phase 4:** Protocol API integration

**Let's start with Step 1: Create the new crate!**
