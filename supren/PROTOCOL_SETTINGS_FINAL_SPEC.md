# Protocol Settings Storage - Final Specification

**Status:** Ready for Implementation  
**Date:** May 22, 2026

---

## Design Decisions (Finalized)

### 1. Constraint Syntax
**Decision:** Named parameters for clarity
```rust
constraint!(type = u8, default = 25, min = 0, max = 100)
```
- ✅ Self-documenting
- ✅ Order doesn't matter
- ✅ Supports const expressions

### 2. Access Patterns
**Decision:** Dual API - Hot (cached) and Cold (direct)

**Hot Path (Cached):**
- Zero-cost reads from cache
- Only active profile in RAM
- Typical MCU usage

**Cold Path (Direct):**
- Field-by-field flash access
- No bulk loading
- Explicit slower operations

### 3. Array Constraints
**Decision:** Primitive arrays only, uniform constraints
```rust
array_default!(type = f32, count = 8, default = 0.0, min = -1.0, max = 1.0)
```

### 4. Enum Handling
**Decision:** Define enums normally, no special macro
```rust
pub enum Active {
    High = 0,
    Low = 1,
}

// Use in constraints:
active: enum_default!(type = Active, default = Active::Low),
```

### 5. Nested Structs
**Decision:** Use `nested!()` for composition
```rust
io_config: nested!(RadioIOConfig),
```

---

## Complete Syntax Examples

### Top-Level Settings Container
```rust
#[protocol_settings]
struct Settings {
    #[protocol(instances = 1)]
    global: GlobalSettings,
    
    #[protocol(instances = 64)]
    profiles: Profile,
}
```

### Global Settings with Constraints
```rust
#[protocol_defaults]
struct GlobalSettings {
    version: read_only!(type = u16, value = VERSION),
    active_profile: constraint!(type = u8, default = 0, min = 0, max = NUM_PROFILES - 1),
    target_fps: constraint!(type = u8, default = 60, min = 10, max = 60),
    volume: constraint!(type = u8, default = 25, min = 0, max = 100),
    startup_time_ms: constraint!(type = u16, default = 3000, min = 0, max = 10000),
    animation_time_ms: constraint!(type = u16, default = 2000, min = 0, max = 5000),
    io_config: nested!(RadioIOConfig),
}
```

### Profile Settings
```rust
#[protocol_defaults]
struct Profile {
    name: text_default!(type = [u8; 16], text = ""),
    counter: constraint!(type = u32, default = 0, min = 0, max = u32::MAX),
    brightness: constraint!(type = u8, default = 128, min = 0, max = 255),
    contrast: constraint!(type = u8, default = 128, min = 0, max = 255),
    gamma: constraint!(type = f32, default = 2.2, min = 0.5, max = 5.0),
    pixel_clock: constraint!(type = u32, default = 25_000_000, min = 0, max = 100_000_000),
}
```

### Nested Configuration
```rust
#[protocol_defaults]
struct RadioIOConfig {
    ui: nested!(UIButtonsConfig),
    encoder: nested!(EncoderConfig),
    trims: nested!(TrimButtonsConfig),
    switches: nested!(SwitchesConfig),
}

#[protocol_defaults]
struct InputConfig {
    pin: constraint!(type = u8, default = 0, min = 0, max = 31),
    active: enum_default!(type = Active, default = Active::Low),
}

// Regular enum, no macro needed
pub enum Active {
    High = 0,
    Low = 1,
}
```

### Array Constraints
```rust
#[protocol_defaults]
struct CalibrationData {
    coefficients: array_default!(type = f32, count = 8, default = 0.0, min = -1.0, max = 1.0),
}
```

---

## Auto-Generated Code

### Storage Keys (Automatic)
```rust
// From #[protocol_settings]
impl StorageEntity for GlobalSettings {
    const STORAGE_KEY: u16 = 1;
    const IS_INSTANCED: bool = false;
}

impl StorageEntity for Profile {
    const STORAGE_KEY: u16 = 2;  // Base key
    const IS_INSTANCED: bool = true;
    const INSTANCE_COUNT: usize = 64;
    // Keys 2-65 for 64 profiles
}
```

### Cache Structure (Automatic)
```rust
pub struct AppCache {
    pub global_settings: GlobalSettings,
    pub active_profile: Profile,  // Only ONE profile in RAM
}
```

### Hot Path API (Automatic)
```rust
// Cache accessors (lock-free, zero-cost)
pub fn get_cached_global_settings() -> &'static GlobalSettings;
pub fn get_cached_active_profile() -> &'static Profile;

// Profile switching
pub async fn set_active_profile(index: u8) -> Result<()>;

// Modify active profile
pub async fn update_and_store_active_profile<F>(f: F) -> Result<()>
where F: FnOnce(&mut Profile);

// Store global settings
pub async fn store_global_settings(settings: &GlobalSettings) -> Result<()>;
```

### Cold Path API (Automatic)
```rust
// Direct field access (slower, bypasses cache)
pub async fn read_profile_field(instance: u8, field: &str) -> Result<Value>;
pub async fn write_profile_field(instance: u8, field: &str, value: Value) -> Result<()>;

// Global settings can also be accessed directly
pub async fn read_global_field(field: &str) -> Result<Value>;
pub async fn write_global_field(field: &str, value: Value) -> Result<()>;
```

### Protocol API (Automatic)
```rust
// Type-aware protocol interface
impl Protocol {
    // Non-instanced (GlobalSettings)
    pub fn get<T: StorageEntity>(&self, field: &str) -> Result<Value>
    where T: NonInstanced;
    
    pub fn set<T: StorageEntity>(&self, field: &str, value: Value) -> Result<()>
    where T: NonInstanced;
    
    // Instanced (Profile)
    pub fn get<T: StorageEntity>(&self, instance: u8, field: &str) -> Result<Value>
    where T: Instanced;
    
    pub fn set<T: StorageEntity>(&self, instance: u8, field: &str, value: Value) -> Result<()>
    where T: Instanced;
}

// Usage:
protocol.get::<GlobalSettings>("volume")?;           // No instance
protocol.set::<Profile>(5, "brightness", 200)?;      // Instance required
```

---

## Constraint Macros Reference

### `constraint!()` - Numeric types with range
```rust
field_name: constraint!(
    type = u8,           // Rust type
    default = 128,       // Default value (can be const expression)
    min = 0,             // Minimum value (inclusive)
    max = 255            // Maximum value (inclusive)
),
```

Supported types: `u8`, `u16`, `u32`, `u64`, `i8`, `i16`, `i32`, `i64`, `f32`, `f64`

### `read_only!()` - Immutable fields
```rust
field_name: read_only!(
    type = u16,          // Rust type
    value = VERSION      // Fixed value (can be const expression)
),
```

Used for version numbers, hardware IDs, etc.

### `enum_default!()` - Enum fields
```rust
field_name: enum_default!(
    type = Active,       // Enum type
    default = Active::Low // Default variant
),
```

Enum must be defined normally (no macro wrapper).

### `text_default!()` - Byte arrays for text
```rust
field_name: text_default!(
    type = [u8; 16],     // Fixed-size byte array
    text = "Default"     // UTF-8 string (truncated/padded to fit)
),
```

### `array_default!()` - Primitive arrays with uniform constraints
```rust
field_name: array_default!(
    type = f32,          // Element type (primitives only)
    count = 8,           // Array length
    default = 0.0,       // Default for all elements
    min = -1.0,          // Min for all elements
    max = 1.0            // Max for all elements
),
```

### `nested!()` - Nested struct composition
```rust
field_name: nested!(Type),
```

Uses the nested type's `#[protocol_defaults]` definition.

### `array_nested!()` - Arrays of nested structs
```rust
field_name: array_nested!(
    type = TwoPosSwitchConfig,
    count = 4
),
```

Each element uses its type's defaults.

---

## Usage Examples

### MCU Code - Hot Path (Typical Usage)
```rust
// Read cached settings (instant)
let settings = get_cached_global_settings();
let fps = settings.target_fps;
let volume = settings.volume;

// Read cached profile (instant)
let profile = get_cached_active_profile();
let brightness = profile.brightness;

// Modify active profile
update_and_store_active_profile(|p| {
    p.brightness = 200;
    p.contrast = 150;
}).await?;

// Switch to different profile
set_active_profile(5).await?;  // Now profile 5 is cached
```

### MCU Code - Cold Path (Occasional Direct Access)
```rust
// Read specific field from non-cached profile (slow, direct flash)
let brightness_p7 = read_profile_field(7, "brightness").await?;

// Write specific field to non-cached profile (slow, direct flash)
write_profile_field(7, "brightness", 180).await?;

// Note: Profile 7 is NOT loaded into cache, just one field accessed
```

### Host/USB Code - Protocol Access
```rust
// Read any setting
let volume = protocol.get::<GlobalSettings>("volume")?;
let brightness_p5 = protocol.get::<Profile>(5, "brightness")?;

// Write any setting (validates constraints)
protocol.set::<GlobalSettings>("volume", 50)?;           // ✅ Valid
protocol.set::<Profile>(5, "brightness", 200)?;          // ✅ Valid
protocol.set::<Profile>(5, "brightness", 300)?;          // ❌ Error: exceeds max

// Compiler enforces instance requirements
protocol.set::<GlobalSettings>(5, "volume", 50)?;        // ❌ Compile error
protocol.set::<Profile>("brightness", 200)?;             // ❌ Compile error
```

---

## Implementation Phases

### Phase 1: Macro Infrastructure (Week 1)
**Goal:** Build the macro tooling

**Macros to implement:**
1. `constraint!()` - Numeric constraints (declarative macro)
2. `read_only!()` - Immutable fields (declarative macro)
3. `enum_default!()` - Enum fields (declarative macro)
4. `text_default!()` - Text fields (declarative macro)
5. `array_default!()` - Primitive arrays (declarative macro)
6. `nested!()` - Nested structs (declarative macro)
7. `array_nested!()` - Nested struct arrays (declarative macro)
8. `#[protocol_defaults]` - Struct parser (proc macro)
9. `#[protocol_settings]` - Container + codegen (proc macro)

**Deliverables:**
- [ ] All declarative macros implemented
- [ ] `#[protocol_defaults]` parses and generates struct + const_default()
- [ ] `#[protocol_settings]` assigns storage keys and generates StorageEntity impls
- [ ] Compile-time validation for constraint bounds
- [ ] Unit tests for macro expansion

### Phase 2: Code Generation (Week 2)
**Goal:** Generate cache and accessor functions

**Features:**
- [ ] Generate AppCache structure
- [ ] Generate hot path accessors (get_cached_*)
- [ ] Generate cold path accessors (read_*_field, write_*_field)
- [ ] Generate profile switching functions
- [ ] Integrate with existing storage.rs

**Deliverables:**
- [ ] Full accessor API generated
- [ ] Zero manual StorageEntity impls
- [ ] Integration tests with actual storage

### Phase 3: Settings Migration (Week 3)
**Goal:** Convert existing settings to new system

**Tasks:**
- [ ] Convert GlobalSettings to new syntax
- [ ] Convert Profile to new syntax
- [ ] Convert all IO config structs to new syntax
- [ ] Remove old manual impls
- [ ] Update all call sites

**Deliverables:**
- [ ] All settings use new macro system
- [ ] All 92+ tests still pass
- [ ] No manual boilerplate remaining

### Phase 4: Protocol Integration (Week 4)
**Goal:** Type-aware protocol API

**Features:**
- [ ] Implement trait-based protocol.get/set methods
- [ ] Compile-time instance checking
- [ ] Runtime constraint validation
- [ ] Error messages and documentation

**Deliverables:**
- [ ] Protocol API fully integrated
- [ ] Constraint violations caught and reported
- [ ] Documentation complete
- [ ] Ready for production

---

## Validation & Testing

### Compile-Time Checks
- [ ] Default value within min/max range
- [ ] Type consistency (type in constraint matches field type)
- [ ] All fields have constraints (no missing defaults)
- [ ] Storage key uniqueness
- [ ] Instance requirements enforced by type system

### Runtime Checks
- [ ] Protocol constraint validation
- [ ] Flash read/write operations work
- [ ] Cache coherency maintained
- [ ] Profile switching saves/loads correctly

### Performance Checks
- [ ] Binary size increase < 3KB
- [ ] Cache access still zero-cost
- [ ] Flash wear characteristics unchanged
- [ ] No runtime overhead vs manual system

---

## Success Metrics

**Code Quality:**
- [ ] Settings definition < 250 lines total
- [ ] Zero manual StorageEntity impls
- [ ] Zero manual storage key management
- [ ] Compile errors for invalid constraints

**Performance:**
- [ ] Binary size +/- 3KB
- [ ] Zero-cost cached reads
- [ ] No change to flash wear
- [ ] Same cache performance

**Developer Experience:**
- [ ] Adding new field < 2 minutes
- [ ] Clear compile errors
- [ ] IntelliSense works in macros
- [ ] Documentation with examples

**Testing:**
- [ ] All existing tests pass
- [ ] 20+ new constraint tests
- [ ] Storage key allocation tests
- [ ] Profile switching tests
- [ ] Protocol API tests

---

## Open Questions Resolved

1. **Array constraints?** → Uniform constraints only, type-first ordering
2. **Computed defaults?** → Yes, support const expressions
3. **Enum handling?** → Define normally, use `enum_default!()` in constraints
4. **Nested structs?** → Use `nested!()` macro for composition
5. **Access patterns?** → Dual API: hot (cached) and cold (direct field access)
6. **Manual storage keys?** → Never, always auto-assigned

---

## Next Steps

1. **Review & Approve** - Final sign-off on specification ✅
2. **Phase 1: Macros** - Implement constraint macros and proc macros
3. **Phase 2: Codegen** - Generate cache and accessor functions
4. **Phase 3: Migration** - Convert all settings to new system
5. **Phase 4: Integration** - Protocol API and testing

**Ready to begin implementation!**
