# Nested Struct Traversal Implementation Plan

## Current Status ✅

**All tests passing: 83 tests total**
- supren-core: 48 tests ✓
- supren-protocol: 35 tests ✓
- All examples compile ✓

### What Works Now

1. **Basic Protocol derive** - Simple structs with primitive fields
2. **Enums** - Full enum support with #[protocol(enum_type)]
3. **Profile replication** - #[protocol(replicate = N)]
4. **Constraints** - min/max validation on numeric types
5. **Group queries** - Settings organized by group paths
6. **Schema hashing** - Automatic schema versioning
7. **Bulk operations** - SET_MULTIPLE codec
8. **ProtocolType trait** - Infrastructure for getter/setter closures

### What's Not Yet Implemented

1. **Nested struct traversal** - Expanding nested Protocol-derived structs
2. **Bytes field descriptors** - Array types like `[u8; 16]`

## Nested Traversal: The Proper Implementation

### Goal
Transform this:
```rust
#[derive(Protocol)]
#[protocol(kind = "setting")]
struct DisplayConfig {
    pub brightness: u8,
    pub enabled: bool,
}

#[derive(Protocol)]
#[protocol(kind = "setting")]
struct GlobalSettings {
    pub version: u16,
    pub display: DisplayConfig,  // Nested!
}
```

Into flat descriptors:
```
ID  Name                Group      Type
1   version             ""         U16
2   brightness          "display"  U8
3   enabled             "display"  Bool
```

With correct accessor chains:
- `settings.version` → root field
- `settings.display.brightness` → nested field
- `settings.display.enabled` → nested field

## Implementation Steps

### Step 1: Detect Nested Protocol Types ✓ (DONE)

**Status:** Already implemented in `traverse_fields()`

```rust
if let FieldKind::Nested(type_name) = &kind {
    group_path.push(field_name.clone());
    accessor.push(field_name.clone());
    // Mark as nested...
}
```

**Current Issue:** We mark nested types but don't actually expand them.

### Step 2: Generate Descriptor Composition Code 🔨 (IN PROGRESS)

**Challenge:** Proc macros can't resolve types from other files at compile time.

**Solution:** Generate code that calls the nested type's Protocol trait methods at const-eval time:

```rust
// Instead of trying to parse DisplayConfig's fields at compile time,
// generate code that calls DisplayConfig::settings() and transforms the results

impl ProtocolSettings for GlobalSettings {
    const SETTINGS: &'static [SettingDescriptor] = &{
        const_eval!({
            let mut descriptors = Vec::new();
            
            // Add root fields
            descriptors.push(/* version descriptor */);
            
            // Inline nested struct's descriptors
            for nested_desc in DisplayConfig::settings() {
                let mut desc = nested_desc.clone();
                // Prepend "display" to group path
                desc.info.group = prepend_group("display", desc.info.group);
                // Adjust accessor chain: display.brightness
                desc.accessor = prepend_accessor("display", desc.accessor);
                descriptors.push(desc);
            }
            
            descriptors
        })
    };
}
```

**Implementation approach:**
1. In `traverse_fields()`, when we hit a nested field, emit code that will call `NestedType::settings()`
2. Generate transformation code to:
   - Prepend group path
   - Prepend accessor chain  
   - Adjust IDs sequentially
3. Use const evaluation or build-time concatenation

### Step 3: Update Accessor Chain Generation ✓ (DONE)

**Status:** Already implemented

The `generate_getter` and `generate_setter` functions now accept `accessor_path: &[String]` and generate:
```rust
settings.display.brightness  // Not just settings.brightness
```

### Step 4: Handle ID Assignment 🔨 (TODO)

**Challenge:** Nested structs add variable number of fields.

**Current:** IDs assigned sequentially during traversal.

**Needed:** 
- Reserve ID space for nested structs
- Assign IDs during const evaluation when we know nested field count

**Implementation:**
```rust
// Pseudo-code for ID assignment with nesting
let mut current_id = 1;

// Root fields
current_id += 1;  // version = 1

// Nested struct - need to know field count
let nested_field_count = DisplayConfig::settings().len();
// Assign IDs nested_start .. nested_start + count
current_id += nested_field_count;  // brightness = 2, enabled = 3
```

### Step 5: Add Comprehensive Tests 🧪 (TODO)

Tests to write (in `nested_traversal_test.rs`):

```rust
#[test]
fn test_simple_nested_expansion() {
    // ParentConfig { enabled, nested: NestedConfig { pin, active }, threshold }
    // Should create 4 flat descriptors
}

#[test]
fn test_deeply_nested_expansion() {
    // Level1 { enabled, level2: Level2 { name, level3: Level3 { value } } }
    // Should handle 3-level nesting
}

#[test]
fn test_multiple_nested_at_same_level() {
    // IOConfig { input: InputConfig, output: OutputConfig }
    // Should create separate groups: "input" and "output"
}

#[test]
fn test_nested_with_replication() {
    // ProfileWithNested { brightness, button: ButtonConfig }
    // Should replicate nested struct across all instances
}

#[test]
fn test_nested_accessor_chains() {
    // Verify getters/setters use correct chains: obj.display.brightness
}
```

## Technical Details

### Const Evaluation Challenge

Rust's const evaluation is limited. We may need to use macros or build-time code generation:

**Option A: Const functions (if possible)**
```rust
const fn flatten_descriptors() -> [SettingDescriptor; N] {
    // Combine root + nested descriptors
}
```

**Option B: Macro-based composition**
```rust
macro_rules! compose_settings {
    ($root:ty, $($nested:ty),*) => {
        // Generate combined descriptor array
    };
}
```

**Option C: Build script**
- Generate `_generated.rs` files during build
- Include in main source

### Accessor Path Encoding

Already implemented using `Vec<String>` during traversal and `quote!` repetition:

```rust
let accessor_tokens: Vec<_> = accessor_path
    .iter()
    .map(|s| format_ident!("{}", s))
    .collect();

quote! {
    settings.#(#accessor_tokens).*
}
```

Generates: `settings.display.brightness`

## Files That Need Changes

1. **`supren-protocol-derive/src/lib.rs`**
   - `traverse_fields()` - Emit composition code for nested types
   - `generate_descriptors()` - Handle nested descriptor arrays
   - ID assignment logic - Account for nested field counts

2. **`supren-protocol/tests/nested_traversal_test.rs`**
   - Uncomment and fix all tests
   - Add ProtocolType implementations for test types

3. **`supren-protocol/tests/full_integration_test.rs`**
   - Re-enable nested GlobalSettings tests

## Testing Strategy

1. **Start Simple:**
   - One-level nesting first
   - Single nested struct
   - No replication

2. **Add Complexity:**
   - Multiple nested structs
   - Deep nesting (3+ levels)
   - Nested + replication

3. **Verify Correctness:**
   - ID assignment sequential
   - Group paths correct
   - Accessor chains work
   - Getters/setters functional

## Success Criteria

- [ ] Simple nested struct expands to flat descriptors
- [ ] Group paths correct (`"display"` for nested fields)
- [ ] Accessor chains work (`settings.display.brightness`)
- [ ] IDs sequential across nesting
- [ ] All tests in `nested_traversal_test.rs` pass
- [ ] Deep nesting (3+ levels) works
- [ ] Multiple nested structs at same level work
- [ ] Nested + profile replication works

## Next Session Action Items

1. **Design the composition mechanism**
   - Decide: const fn, macro, or build script?
   - Prototype with simple example

2. **Implement descriptor composition**
   - Generate code to call nested Protocol impls
   - Transform descriptors (groups, accessors, IDs)

3. **Test incrementally**
   - One test at a time
   - Fix issues before moving to next complexity level

4. **Document patterns**
   - Show users how to use nested structs
   - Explain limitations (if any)
