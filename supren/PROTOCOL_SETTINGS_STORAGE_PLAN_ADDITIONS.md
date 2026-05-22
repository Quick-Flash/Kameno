# Protocol Settings Storage - Implementation Details & Additions

This document contains additional sections to complete the main plan.

---

## Implementation Details

### Macro Hierarchy

**1. `#[protocol_settings]` - Top-Level Container**
- Parses all fields marked with `#[protocol(instances = N)]`
- Auto-assigns sequential storage keys starting from 1
- Generates `StorageEntity` impls for each type
- Generates cache structures
- Generates accessor functions

**2. `#[protocol_defaults]` - Struct Definition**
- Parses inline constraint macros
- Validates all fields have constraints (compile error if missing)
- Generates actual Rust struct with proper types
- Generates `const_default()` function
- Generates Protocol derive attributes

**3. Constraint Macros - Field-Level**
```rust
// Numeric constraints
constraint!(type, default, min, max) → expands to default value + metadata

// Read-only (version fields, hardware IDs)
readOnly!(type, value) → expands to value + readonly flag

// Enum defaults (Active::High, DisplayMode::RGB)
enumDefault!(type,Enum::Variant) → expands to variant + enum metadata

// Text/byte array (profile names, UUIDs)
textDefault!([u8; N], "text") → expands to UTF-8 encoded array

// Optional: Validated (custom validation functions)
validated!(type, default, min, max, validator_fn) → adds custom validator
```

### Auto-Generated Code

From the `#[protocol_settings]` macro:

```rust
// Storage keys auto-assigned
impl StorageEntity for GlobalSettings {
    const STORAGE_KEY: u16 = 1;
    const IS_INSTANCED: bool = false;
}

impl StorageEntity for Profile {
    const STORAGE_KEY: u16 = 2;  // Base key
    const IS_INSTANCED: bool = true;
    const INSTANCE_COUNT: usize = NUM_PROFILES;
    // Actual keys: 2-65 for 64 profiles
}

// Cache structure
pub struct AppCache {
    pub global_settings: GlobalSettings,
    pub active_profile: Profile,
}

// Cache accessor functions
pub fn get_cached_global_settings() -> &'static GlobalSettings { ... }
pub fn get_cached_active_profile() -> &'static Profile { ... }

// Storage functions
pub async fn load_global_settings() -> Option<GlobalSettings> { ... }
pub async fn store_global_settings(s: &GlobalSettings) -> StorageResult<()> { ... }
pub async fn load_profile(index: usize) -> Option<Profile> { ... }
pub async fn store_profile(index: usize, p: &Profile) -> StorageResult<()> { ... }

// Profile switching
pub async fn set_active_profile(index: u8) -> StorageResult<()> { ... }
pub async fn update_and_store_active_profile<F>(f: F) -> StorageResult<()>
where F: FnOnce(&mut Profile) { ... }
```

---

## Constraint Validation Strategy

### Compile-Time Validation
```rust
// Macro validates at compile time:
constraint!(u8, 128, 0, 255)  // ✅ OK: 128 is in [0, 255]
constraint!(u8, 300, 0, 255)  // ❌ Compile error: default exceeds max
constraint!(u8, 50, 100, 200) // ❌ Compile error: default below min

// Type checking
constraint!(u8, 1.5, 0, 255)  // ❌ Compile error: float for u8 field
readOnly!(u16, "text")        // ❌ Compile error: string for u16 field
```

### Runtime Validation
```rust
// Protocol set_field validates at runtime:
protocol.set_field::<Profile>(Some(5), "brightness", 200)?;  // ✅ OK
protocol.set_field::<Profile>(Some(5), "brightness", 300)?;  // ❌ Error: exceeds max

// Validated by protocol descriptors, no manual validation needed
```

---

## Storage Key Allocation

### Auto-Assignment Strategy
```rust
#[protocol_settings]
struct Settings {
    #[protocol(instances = 1)]
    global: GlobalSettings,           // Auto-assigned key 1
    
    #[protocol(instances = NUM_PROFILES)]
    profiles: Profile,                // Auto-assigned keys 2-65 (64 instances)
    
    #[protocol(instances = 8)]
    custom_presets: CustomPreset,     // Auto-assigned keys 66-73 (8 instances)
}
```

**Rules:**
1. Keys assigned sequentially in struct field order
2. Non-instanced types get 1 key
3. Instanced types get `instances` consecutive keys
4. First field always starts at key 1
5. Compile error if key space exhausted (> 65535)

### Manual Override (if needed)
```rust
#[protocol_settings]
struct Settings {
    #[protocol(instances = 1, storage_key = 1)]
    global: GlobalSettings,           // Explicit key 1
    
    #[protocol(instances = NUM_PROFILES, storage_key = 100)]
    profiles: Profile,                // Explicit keys 100-163
}
```

---

## Nested Struct Handling

### Approach 1: Inline Expansion (Your Current Design)
```rust
#[protocol_defaults]
struct GlobalSettings {
    io_config: RadioIOConfig {
        UIButtonsConfig {
            left: InputConfig {
                pin: constraint!(u8, 0, 0, 31),
                active: enumDefault!(Active::Low),
            },
            // ... fully expanded
        },
    },
}
```

**Pros:** Single source of truth, all constraints visible  
**Cons:** Very verbose for deep nesting

### Approach 2: Referenced Defaults (Alternative)
```rust
#[protocol_defaults]
struct InputConfig {
    pin: constraint!(u8, 0, 0, 31),
    active: enumDefault!(Active::Low),
}

#[protocol_defaults]
struct GlobalSettings {
    io_config: nested!(RadioIOConfig),  // Uses RadioIOConfig's defaults
}
```

**Pros:** Reusable, less verbose  
**Cons:** Defaults split across files

**Recommendation:** Start with Approach 1 (inline), add `nested!()` macro later if needed.

---

## Error Messages

### Compile-Time Errors (Helpful!)
```rust
error: Missing constraint for field 'brightness'
  --> src/settings.rs:10:5
   |
10 |     brightness: u8,
   |     ^^^^^^^^^^
   |
   = help: Add constraint: brightness: constraint!(u8, DEFAULT, MIN, MAX)

error: Default value 300 exceeds maximum 255
  --> src/settings.rs:12:37
   |
12 |     brightness: constraint!(u8, 300, 0, 255),
   |                                 ^^^
   |
   = note: Default must be in range [0, 255]
```

### Runtime Errors (Protocol)
```rust
Err(ConstraintViolation {
    field: "brightness",
    value: 300,
    constraint: Range { min: 0, max: 255 },
})
```

---

## Migration Path

### Phase 1: Macro Infrastructure (Week 1)
**Goal:** Build the macro tooling

**Tasks:**
- [ ] Implement `constraint!()`, `readOnly!()`, `enumDefault!()`, `textDefault!()` declarative macros
- [ ] Implement `#[protocol_defaults]` proc macro (parses constraint syntax)
- [ ] Implement `#[protocol_settings]` proc macro (container + code generation)
- [ ] Generate StorageEntity impls
- [ ] Compile-time constraint validation
- [ ] Write macro unit tests

**Deliverable:** Macros compile and generate correct code for simple test structs

### Phase 2: Settings Conversion (Week 2)
**Goal:** Migrate existing settings to new system

**Tasks:**
- [ ] Convert Profile to new syntax (simpler, start here)
- [ ] Convert GlobalSettings to new syntax
- [ ] Convert all nested IO config structs
- [ ] Remove old manual StorageEntity impls
- [ ] Remove old protocol attributes
- [ ] Verify all existing tests pass

**Deliverable:** All settings use new macro system, no manual impls

### Phase 3: Storage Integration (Week 3)
**Goal:** Auto-generate storage and cache code

**Tasks:**
- [ ] Generate cache management code from `#[protocol_settings]`
- [ ] Generate accessor functions (get_cached_*, load_*, store_*)
- [ ] Integrate with existing storage.rs double-buffer system
- [ ] Remove manual storage key references
- [ ] Test profile switching with auto-generated code

**Deliverable:** Storage layer fully automated

### Phase 4: Testing & Polish (Week 4)
**Goal:** Comprehensive validation

**Tasks:**
- [ ] Test all constraint types work correctly
- [ ] Test nested struct expansion
- [ ] Test storage key allocation and uniqueness
- [ ] Test profile switching and cache coherency
- [ ] Measure binary size impact (target: < 3KB increase)
- [ ] Write documentation with examples
- [ ] Add constraint validation to protocol tests

**Deliverable:** Production-ready system with full test coverage

---

## Open Design Questions

### Q1: Array Constraints?
```rust
// How to constrain arrays?
name: textDefault!([u8; 16], ""),  // ✅ You have this

// But what about numeric arrays?
coefficients: [f32; 8],  // How to set defaults for each element?

// Option A: Default all to same value
coefficients: arrayDefault!(f32, 0.0, 8, -1.0, 1.0),  // type, default, count, min, max

// Option B: Explicit per-element (verbose but flexible)
coefficients: [
    constraint!(f32, 0.0, -1.0, 1.0),
    constraint!(f32, 0.5, -1.0, 1.0),
    // ... 6 more
],
```

**Recommendation:** Start with Option A (uniform), add Option B if needed

### Q2: Computed Defaults?
```rust
// Can defaults reference other values?
version: readOnly!(u16, VERSION),  // ✅ You have this (VERSION is const)

// But what about:
max_profile_index: readOnly!(u8, NUM_PROFILES - 1),  // Computed from const?
flash_size_kb: readOnly!(u32, FLASH_SIZE / 1024),    // Arithmetic allowed?
```

**Recommendation:** Allow const expressions in macros for computed defaults

### Q3: Conditional Compilation?
```rust
// How to handle target-specific settings?
#[cfg(target = "rp2350")]
pin_count: readOnly!(u8, 32),

#[cfg(target = "stm32")]
pin_count: readOnly!(u8, 64),
```

**Recommendation:** Macro should pass through #[cfg] attributes unchanged

### Q4: Deprecation Strategy?
```rust
// How to deprecate old fields when protocol evolves?
#[deprecated(since = "2.0", note = "Use new_field instead")]
old_field: constraint!(u8, 0, 0, 100),

// Or custom macro?
old_field: deprecated!(u8, 0, 0, 100, "Use new_field instead"),
```

**Recommendation:** Support standard #[deprecated] on fields

### Q5: Field Groups/Sections?
```rust
// For better organization and protocol discovery?
#[protocol_defaults]
struct GlobalSettings {
    // Display settings group
    #[group("Display")]
    target_fps: constraint!(u8, 60, 10, 240),
    startup_time: constraint!(u16, 3000, 0, 10000),
    
    // Audio settings group
    #[group("Audio")]
    volume: constraint!(u8, 25, 0, 100),
}
```

**Recommendation:** Add later if protocol discovery needs grouping

---

## Success Metrics

### Code Quality
- [ ] Settings definition ≤ 250 lines total (all types, including nested IO)
- [ ] Zero manual StorageEntity impls
- [ ] Zero manual storage key references
- [ ] Compile errors for missing/invalid constraints
- [ ] All constraints self-documenting in definition

### Performance
- [ ] Binary size increase < 3KB (constraint metadata overhead)
- [ ] Zero runtime overhead vs current system
- [ ] Same flash wear characteristics (separate profile storage)
- [ ] Cache access still zero-cost (lock-free reads)

### Developer Experience
- [ ] Adding new field takes < 2 minutes
- [ ] Constraint errors clear and actionable
- [ ] Documentation complete with examples
- [ ] IntelliSense/rust-analyzer works in macro expansion

### Testing
- [ ] All 92+ existing tests pass unchanged
- [ ] 20+ new constraint validation tests
- [ ] Storage key allocation tests (uniqueness, ranges)
- [ ] Nested struct expansion tests
- [ ] Profile switching tests with new system

---

## Example: Adding a New Setting Type

```rust
// 1. Define the new type with constraints
#[protocol_defaults]
struct CustomPreset {
    name: textDefault!([u8; 32], "Preset"),
    frequency: constraint!(u32, 2400, 2400, 2500),  // MHz
    power: constraint!(u8, 20, 0, 30),  // dBm
    enabled: constraint!(u8, 0, 0, 1),  // boolean as u8
}

// 2. Add to Settings container
#[protocol_settings]
struct Settings {
    #[protocol(instances = 1)]
    global: GlobalSettings,
    
    #[protocol(instances = NUM_PROFILES)]
    profiles: Profile,
    
    #[protocol(instances = 16)]  // ← New! Gets keys 66-81 automatically
    presets: CustomPreset,
}

// 3. Use it! (all auto-generated)
let preset = load_custom_preset(5).await?;
store_custom_preset(5, &preset).await?;

// Cache accessor auto-generated if needed
let cached = get_cached_custom_preset();  // If instances=1
```

**That's it!** Storage keys, cache, StorageEntity impl, and accessors all auto-generated.

---

## Macro Implementation Notes

### Parsing Challenges

**Nested Struct Literals:**
The inline syntax is tricky to parse:
```rust
io_config: RadioIOConfig {
    UIButtonsConfig {
        left: InputConfig {
            pin: constraint!(u8, 0, 0, 31),
            active: enumDefault!(Active::Low),
        },
    },
}
```

**Solution:** Use `syn` to parse as expression, recursively process struct literals.

**Type Names Without `pub`:**
The macro needs to generate the actual struct definition:
```rust
// User writes:
#[protocol_defaults]
struct GlobalSettings { ... }

// Macro generates:
#[derive(Serialize, Deserialize, Debug, Clone, MaxSize, Protocol)]
#[repr(C)]
pub struct GlobalSettings { ... }
```

**Constraint Extraction:**
Macros need to track:
- Field name
- Field type (from constraint! first arg)
- Default value
- Min/max/readonly/enum info
- Position for error messages

---

## Alternative Syntax Consideration

**Current (Your Design):**
```rust
#[protocol_defaults]
struct GlobalSettings {
    version: readOnly!(u16, 1),
    volume: constraint!(u8, 25, 0, 100),
}
```

**Alternative (More Rust-like):**
```rust
#[protocol_defaults]
struct GlobalSettings {
    #[readonly(1)]
    version: u16,
    
    #[constraint(default = 25, min = 0, max = 100)]
    volume: u8,
}
```

**Comparison:**

| Aspect | Current | Alternative |
|--------|---------|-------------|
| Verbosity | Compact | More attributes |
| Type info | In constraint | In field type |
| Parsing | Complex | Simpler |
| Errors | Can reference macro args | Clearer field type errors |
| Familiar | New syntax | Standard attribute syntax |

**Recommendation:** Stick with your current design - it's more compact and makes the default value more prominent, which is important for embedded systems.

---

## References & Prior Art

**Similar Systems:**
- **serde** - Serialization with derive macros
- **clap** - CLI parsing with derive + attributes
- **bevy** - Component systems with derive
- **postcard-schema** - Schema generation (your current MaxSize)

**Key Learnings:**
- Make error messages excellent (users will spend time here)
- Support incremental adoption (old + new system coexist temporarily)
- Generate readable code for debugging (syn's `ToTokens`)
- Document macro expansion examples

---

## Next Steps

1. **Review & Approve Plan** - Make sure we agree on syntax and design
2. **Prototype Macros** - Build minimal version of constraint!() and #[protocol_defaults]
3. **Test on Profile** - Convert Profile struct as proof of concept
4. **Iterate** - Refine based on what we learn
5. **Full Migration** - Convert all settings
6. **Polish** - Error messages, docs, examples

**Ready to start implementation?**
