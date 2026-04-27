# Enums and Constraints - Protocol System

## Min/Max Constraints ✅ WORKING

### Current Support

Min/max constraints **work** for these types:
- ✅ `u8`, `u16`, `u32`, `u64`
- ✅ `f32`
- ✅ `bool` (no min/max needed)

### Usage

```rust
#[derive(Protocol)]
#[protocol(kind = "setting")]
struct MySettings {
    #[protocol(min = 0, max = 100)]
    pub volume: u8,
    
    #[protocol(min = 10, max = 240)]
    pub fps: u16,
    
    #[protocol(min = 1000, max = 50000)]
    pub baud_rate: u32,
    
    #[protocol(min = 0.0, max = 1.0)]
    pub gain: f32,
    
    pub enabled: bool,  // No min/max for booleans
}
```

### How It Works

The proc macro:
1. Parses `#[protocol(min = X, max = Y)]` attributes
2. Generates type-safe descriptors with proper types:
   - `u8` min/max are `Option<u8>` (NOT `Option<i64>`!)
   - `f32` min/max are `Option<f32>`
   - etc.

3. Constraints are stored in the descriptor, **not in your struct**:

```rust
// Your struct remains unchanged:
struct MySettings {
    pub volume: u8,  // Just u8, no extra data
}

// Protocol generates descriptors in flash:
SettingDescriptor::U8 {
    info: EntityInfo { id: 1, name: "volume", ... },
    min: Some(0),    // Type: Option<u8>
    max: Some(100),  // Type: Option<u8>
    default: 0,
    getter: ...,
    setter: ...,
}
```

### Not Yet Supported

❌ Signed integers: `i8`, `i16`, `i32`, `i64` (proc macro needs update)
❌ `f64` (proc macro needs update)
❌ Bytes/arrays (no min/max makes sense)

## Enums ❌ NOT YET IMPLEMENTED

### Current Status

Enum support is **partially implemented** but not functional:

**What exists:**
- `EnumVariant` type in `entity.rs` ✅
- `SettingDescriptor::Enum` variant ✅
- Storage in descriptor (8-bit value, variant list) ✅

**What's missing:**
- Proc macro doesn't detect Rust enums ❌
- No attribute syntax for defining variants ❌  
- No automatic variant ID assignment ❌

### Proposed Design

#### Option A: Derive on the enum itself

```rust
#[derive(Protocol)]
#[repr(u8)]  // Required for protocol
enum OutputMode {
    Off = 0,
    Dim = 1,
    Bright = 2,
    Pulse = 3,
}

#[derive(Protocol)]
struct Settings {
    pub mode: OutputMode,  // Automatically detected as enum
}
```

Generates:
```rust
SettingDescriptor::Enum {
    info: EntityInfo { id: 1, name: "mode", ... },
    variants: &[
        EnumVariant { value: 0, name: "Off" },
        EnumVariant { value: 1, name: "Dim" },
        EnumVariant { value: 2, name: "Bright" },
        EnumVariant { value: 3, name: "Pulse" },
    ],
    default: 0,
    getter: || { /* read current mode */ },
    setter: |v| { /* set mode */ },
    instance: None,
}
```

#### Option B: Attribute-based (no actual Rust enum)

```rust
#[derive(Protocol)]
struct Settings {
    #[protocol(enum_variants = ["Off", "Dim", "Bright", "Pulse"])]
    pub mode: u8,
}
```

**Problem**: Loses type safety in your application code.

#### Option C: External enum list (attribute)

```rust
enum OutputMode {
    Off = 0,
    Dim = 1,
    Bright = 2,
}

#[derive(Protocol)]
struct Settings {
    #[protocol(enum_type = "OutputMode")]
    pub mode: u8,
}
```

**Problem**: Requires type resolution in proc macro.

### Recommended: Option A

**Best approach** is to:
1. User derives `Protocol` on the enum
2. Enum must be `#[repr(u8)]` or similar
3. Proc macro generates a const array of variants
4. When used in a struct field, auto-detects it's an enum type

### Example: Full Enum Support

```rust
// Step 1: Define and derive enum
#[derive(Protocol)]
#[repr(u8)]
enum RadioMode {
    Off = 0,
    Receive = 1,
    Transmit = 2,
    #[protocol(hidden)]  // Not exposed in protocol
    Debug = 255,
}

// Step 2: Use in settings
#[derive(Protocol)]
#[protocol(kind = "setting")]
struct RadioSettings {
    pub mode: RadioMode,      // Auto-detected as enum
    pub power: u8,            // Regular u8
    
    #[protocol(readonly)]
    pub status: RadioMode,    // Enum can be readonly
}
```

Generates:
```rust
// Enum generates its own descriptor list
impl RadioMode {
    const VARIANTS: [EnumVariant; 3] = [
        EnumVariant { value: 0, name: "Off" },
        EnumVariant { value: 1, name: "Receive" },
        EnumVariant { value: 2, name: "Transmit" },
    ];
}

// Settings reference the enum's variant list
SettingDescriptor::Enum {
    info: EntityInfo { id: 1, name: "mode", ... },
    variants: &RadioMode::VARIANTS,
    default: 0,
    ...
}
```

## Implementation Roadmap

### Phase 1: Add Missing Primitive Types
- [ ] Add `i8`, `i16`, `i32`, `i64` to proc macro
- [ ] Add `f64` to proc macro
- [ ] Add proper `Bytes` handling (with length, no min/max)

### Phase 2: Basic Enum Support
- [ ] Add `Protocol` derive for enums
- [ ] Generate `VARIANTS` const array from enum
- [ ] Detect enum fields in structs
- [ ] Generate `SettingDescriptor::Enum` with variant ref

### Phase 3: Advanced Enum Features
- [ ] `#[protocol(hidden)]` - exclude variants from protocol
- [ ] `#[protocol(alias = "AltName")]` - rename variants
- [ ] Default value from enum variant
- [ ] Validation on setter (reject invalid values)

### Phase 4: Bytes/Array Support
- [ ] Detect `[u8; N]` fields
- [ ] Generate `SettingDescriptor::Bytes` with max_len
- [ ] Handle dynamic-length byte arrays (if possible)

## Current Workarounds

### For Enums (Temporary)

```rust
// Use u8 with documented values
#[derive(Protocol)]
struct Settings {
    /// Mode: 0=Off, 1=Dim, 2=Bright, 3=Pulse
    #[protocol(min = 0, max = 3)]
    pub mode: u8,
}

// In your code, use a real enum
enum OutputMode {
    Off = 0,
    Dim = 1,
    Bright = 2,
    Pulse = 3,
}

// Convert manually
fn set_mode(mode: OutputMode) {
    let mode_u8 = mode as u8;
    // Set via protocol...
}
```

### For Signed Integers (Temporary)

```rust
// Cast to unsigned with offset
#[derive(Protocol)]
struct Settings {
    #[protocol(min = 0, max = 100)]
    pub offset_raw: u8,  // Actually represents -50 to +50
}

// In your code:
fn get_offset() -> i8 {
    let raw = /* read offset_raw */;
    (raw as i8) - 50
}
```

## Summary

| Feature | Status | Workaround |
|---------|--------|------------|
| **Min/Max for u8-u64** | ✅ Working | None needed |
| **Min/Max for f32** | ✅ Working | None needed |
| **Min/Max for i8-i64** | ❌ Missing | Use u8 with offset |
| **Min/Max for f64** | ❌ Missing | Use f32 |
| **Enum support** | ❌ Missing | Use u8 with docs |
| **Bytes/arrays** | ❌ Missing | Not yet possible |

---

**Bottom line:** Min/max constraints **work great** for unsigned types and f32! Enums need to be implemented in the proc macro, with the recommended approach being to derive Protocol on the enum itself and auto-detect enum fields.
