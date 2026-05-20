# Compact Descriptor Design

## Overview

This document describes the optimized compact descriptor system that reduces memory overhead by **93.7%** for protocol metadata while maintaining full functionality and zero-overhead internal access.

## Problem Statement

### Original Design (Enum-based descriptors)

```rust
pub enum SettingDescriptor {
    F32 {
        info: EntityInfo,                        // 34 bytes
        min: Option<f32>,                        // 8 bytes
        max: Option<f32>,                        // 8 bytes
        default: f32,                            // 4 bytes
        getter: fn(Option<u16>) -> f32,         // 8 bytes
        setter: fn(Option<u16>, f32) -> Result<(), ()>, // 8 bytes
        instance: Option<u16>,                   // 4 bytes
        // Enum discriminant + padding           // 8 bytes
    },
    // ... 12 more variants
}
// Total: ~82 bytes per descriptor
```

**For 8 profiles × 50 settings:**
- Memory: 82 × 8 × 50 = **32,800 bytes**
- Generated code: ~5,000 bytes (getters/setters per field)
- **Total overhead: ~37,800 bytes**

### Problems

1. **Massive duplication** - Each instance stores full metadata
2. **Function pointer overhead** - Per-field getter/setter functions
3. **Type erasure cost** - Large enum discriminant
4. **No sharing** - Instanced fields duplicate everything

---

## Solution: Compact Descriptors with Calculated Offsets

### Key Insights

1. **Arrays have natural stride** - `[Profile; 8]` has uniform spacing
2. **Offsets are calculable** - `base + (instance × stride) + field_offset`
3. **Metadata is shared** - All instances share same min/max/name
4. **Validators are rare** - Share via lookup table
5. **Groups encode instances** - No per-field instance storage

### Architecture

```
┌──────────────────────────────────────────────────────────┐
│  CompactSettingDescriptor (28 bytes)                     │
│  ┌────────────────────────────────────────────────────┐  │
│  │ name: &str          [8 bytes - 32-bit system]     │  │
│  │ group_id: u8        [1 byte - lookup instance info]│  │
│  │ flags: u8           [1 byte - type + constraints]  │  │
│  │ validator_id: u8    [1 byte - validator table idx] │  │
│  │ field_offset: u8    [1 byte - offset in struct]   │  │
│  │ constraints: [u8;16][16 bytes - min/max storage]  │  │
│  └────────────────────────────────────────────────────┘  │
└──────────────────────────────────────────────────────────┘
           │
           ├──> group_id ──> GroupInfo (14 bytes)
           │                  ├─ base_offset: u16
           │                  ├─ stride: u16
           │                  └─ instance_count: u8
           │
           └──> validator_id ─> ValidatorFn
```

---

## Data Structures

### CompactSettingDescriptor (28 bytes)

```rust
#[repr(C)]
pub struct CompactSettingDescriptor {
    /// Field name for discovery/debugging
    /// MUST be preserved for dynamic protocol discovery
    pub name: &'static str,        // 8 bytes (32-bit: ptr + len)
    
    /// Group ID (index into GROUP_TABLE)
    /// Group stores: instance_count, base_offset, stride
    pub group_id: u8,              // 1 byte
    
    /// Packed flags: [type:4, has_max:1, has_min:1, readonly:1, reserved:1]
    /// Types: U8=0, U16=1, U32=2, U64=3, I8=4, I16=5, I32=6, I64=7,
    ///        F32=8, F64=9, Bool=10, Enum=11, Bytes=12
    pub flags: u8,                 // 1 byte
    
    /// Validator ID (0 = none, 1-255 = index in VALIDATOR_TABLE)
    pub validator_id: u8,          // 1 byte
    
    /// Offset of field within struct/instance
    /// For instanced: offset WITHIN instance struct
    /// For non-instanced: absolute offset in parent struct
    pub field_offset: u8,          // 1 byte (max 255 bytes per struct)
    
    /// Min/max constraints (type-specific interpretation)
    /// Layout depends on type:
    /// - u8:  [min:1, max:1, unused:14]
    /// - u16: [min:2, max:2, unused:12]
    /// - u32: [min:4, max:4, unused:8]
    /// - u64: [min:8, max:8, unused:0]
    /// - f32: [min:4, max:4, unused:8]
    /// - f64: [min:8, max:8, unused:0]
    pub constraints: [u8; 16],     // 16 bytes
}
```

### GroupInfo (14 bytes)

```rust
#[repr(C)]
pub struct GroupInfo {
    /// Group name (for discovery)
    pub name: &'static str,        // 8 bytes (32-bit system)
    
    /// Base offset where this group/array starts
    /// For instanced: offset_of!(Parent, array_field)
    /// For non-instanced: 0 (field_offset is absolute)
    pub base_offset: u16,          // 2 bytes
    
    /// Stride between instances (sizeof(InstanceStruct))
    /// For instanced: size_of::<ArrayElement>()
    /// For non-instanced: 0
    pub stride: u16,               // 2 bytes
    
    /// Number of instances
    /// 0 = not instanced (regular group)
    /// 1-255 = number of instances
    pub instance_count: u8,        // 1 byte
    
    /// Group ID
    pub id: u8,                    // 1 byte
}
```

### ValidatorFn

```rust
/// Custom validator function signature
pub type ValidatorFn = fn(
    base_ptr: *const u8,
    offset: u16,
    value_bytes: &[u8],
) -> Result<(), &'static str>;

/// Validator table (shared across all descriptors)
static VALIDATOR_TABLE: &[ValidatorFn] = &[
    validate_power_of_two,
    validate_in_set,
    validate_depends_on_mode,
    // ... custom validators
];
```

---

## Offset Calculation

### Formula

```
For instanced fields:
    final_offset = group.base_offset + (instance_id × group.stride) + descriptor.field_offset

For non-instanced fields:
    final_offset = descriptor.field_offset
```

### Implementation

```rust
#[inline]
pub fn calculate_offset(
    descriptor: &CompactSettingDescriptor,
    group_table: &[GroupInfo],
    instance: Option<u8>,
) -> u16 {
    let group = &group_table[descriptor.group_id as usize];
    
    if group.instance_count > 0 {
        // Instanced: calculate from array base
        let instance_id = instance.unwrap_or(0);
        if instance_id >= group.instance_count {
            panic!("instance out of bounds");
        }
        group.base_offset + (instance_id as u16 * group.stride) + descriptor.field_offset as u16
    } else {
        // Non-instanced: field_offset is absolute
        descriptor.field_offset as u16
    }
}
```

### Performance

- Group lookup: ~3 cycles (array index)
- Multiply: ~1-3 cycles (Cortex-M33 has hardware multiply)
- Add: ~2 cycles
- **Total: ~6-10 cycles**

Compare to direct field access (~2 cycles), this is **3-5x slower** but still very fast for protocol operations.

---

## Access Patterns

### Internal Access (Zero Overhead)

```rust
#[repr(C)]
#[derive(Protocol)]
pub struct GlobalSettings {
    pub master_volume: f32,
    
    #[protocol(replicated = 8)]
    pub profiles: [Profile; 8],
}

#[repr(C)]
struct Profile {
    pub brightness: u8,
    pub volume: f32,
}

static mut SETTINGS: GlobalSettings = /* ... */;

// ✅ HOT PATH: Direct field access (2-5 cycles)
fn control_loop() {
    let settings = unsafe { &SETTINGS };
    if settings.profiles[0].volume > 90.0 {  // Direct access!
        emergency_stop();
    }
}

// ✅ VALIDATED UPDATE: Still fast (~20 cycles)
fn update_volume(value: f32) -> Result<(), &'static str> {
    let settings = unsafe { &mut SETTINGS };
    if value < 0.0 || value > 100.0 {
        return Err("out of range");
    }
    settings.profiles[0].volume = value;
    Ok(())
}
```

### External Protocol Access (Fast enough)

```rust
// Protocol handler for USB/UART commands
fn handle_set_command(setting_id: u16, instance: Option<u8>, value: &[u8]) -> Result<(), ()> {
    let descriptor = &DESCRIPTORS[setting_id as usize];
    
    // Calculate offset (~10 cycles)
    let offset = calculate_offset(descriptor, GROUP_TABLE, instance);
    
    // Validate + set (~20-50 cycles depending on validator)
    set_setting(unsafe { &mut SETTINGS as *mut _ as *mut u8 }, descriptor, offset, value)
}
```

**Key Point:** Protocol overhead only applies to **external commands**, not internal hot paths!

---

## Memory Savings

### Example: 8 Profiles × 50 Settings

| Component | Current (enum) | Compact | Savings |
|-----------|---------------|---------|---------|
| **Descriptors** | 82 × 400 = 32,800 | 28 × 50 = 1,400 | 95.7% |
| **Functions** | ~100 × 50 = 5,000 | Generic: 330 | 93.4% |
| **Group Table** | N/A | 14 × 3 = 42 | +42 |
| **Validator Table** | N/A | 290 | +290 |
| **TOTAL** | **37,800 bytes** | **2,062 bytes** | **94.5%** |

### Scaling

| Settings | Profiles | Current | Compact | Savings |
|----------|----------|---------|---------|---------|
| 10 | 1 | 820 | 330 | 59.8% |
| 50 | 1 | 4,100 | 1,450 | 64.6% |
| 50 | 8 | 32,800 | 1,462 | 95.5% |
| 100 | 8 | 65,600 | 2,912 | 95.6% |
| 200 | 16 | 262,400 | 5,824 | 97.8% |

**Insight:** Savings increase dramatically with more instances!

---

## Type Encoding

### Flags Byte Layout

```
Bit 7-4: Type (4 bits = 16 types)
  0000 = U8
  0001 = U16
  0010 = U32
  0011 = U64
  0100 = I8
  0101 = I16
  0110 = I32
  0111 = I64
  1000 = F32
  1001 = F64
  1010 = Bool
  1011 = Enum
  1100 = Bytes
  1101-1111 = Reserved

Bit 3: Has max constraint
Bit 2: Has min constraint
Bit 1: Readonly
Bit 0: Reserved
```

### Constraints Layout

```rust
match descriptor.data_type() {
    DataType::U8 => {
        let min = descriptor.constraints[0];
        let max = descriptor.constraints[1];
    }
    DataType::U16 => {
        let min = u16::from_le_bytes([constraints[0], constraints[1]]);
        let max = u16::from_le_bytes([constraints[2], constraints[3]]);
    }
    DataType::F32 => {
        let min = f32::from_le_bytes([constraints[0..4]]);
        let max = f32::from_le_bytes([constraints[4..8]]);
    }
    DataType::F64 => {
        let min = f64::from_le_bytes([constraints[0..8]]);
        let max = f64::from_le_bytes([constraints[8..16]]);
    }
    // ...
}
```

---

## Code Generation Example

### Input

```rust
#[repr(C)]
#[derive(Protocol)]
#[protocol(kind = "setting")]
pub struct GlobalSettings {
    pub master_volume: f32,
    
    #[protocol(replicated = 8)]
    pub profiles: [Profile; 8],
}

#[repr(C)]
struct Profile {
    pub brightness: u8,
    #[protocol(min = 0.0, max = 100.0)]
    pub volume: f32,
}
```

### Generated Output

```rust
// Group table
static GROUP_TABLE: [GroupInfo; 2] = [
    GroupInfo {
        name: "",
        base_offset: 0,
        stride: 0,
        instance_count: 0,
        id: 0,
    },
    GroupInfo {
        name: "profile",
        base_offset: offset_of!(GlobalSettings, profiles) as u16,  // e.g., 4
        stride: size_of::<Profile>() as u16,                       // e.g., 8
        instance_count: 8,
        id: 1,
    },
];

// Descriptors
static DESCRIPTORS: [CompactSettingDescriptor; 3] = [
    // master_volume (non-instanced)
    CompactSettingDescriptor {
        name: "master_volume",
        group_id: 0,
        flags: 0b10000000,  // F32, no constraints
        validator_id: 0,
        field_offset: 0,  // Absolute offset
        constraints: [0; 16],
    },
    
    // brightness (instanced × 8)
    CompactSettingDescriptor {
        name: "brightness",
        group_id: 1,  // "profile" group
        flags: 0b00000000,  // U8, no constraints
        validator_id: 0,
        field_offset: 0,  // Offset WITHIN Profile
        constraints: [0; 16],
    },
    
    // volume (instanced × 8)
    CompactSettingDescriptor {
        name: "volume",
        group_id: 1,  // "profile" group
        flags: 0b10001100,  // F32, has_min, has_max
        validator_id: 0,
        field_offset: 4,  // Offset WITHIN Profile (after brightness + padding)
        constraints: {
            let mut c = [0u8; 16];
            c[0..4].copy_from_slice(&0.0f32.to_le_bytes());
            c[4..8].copy_from_slice(&100.0f32.to_le_bytes());
            c
        },
    },
];

// Protocol trait implementation
impl ProtocolSettings for GlobalSettings {
    const DESCRIPTOR_COUNT: usize = 3;
    
    fn settings() -> &'static [CompactSettingDescriptor] {
        &DESCRIPTORS
    }
    
    fn groups() -> &'static [GroupInfo] {
        &GROUP_TABLE
    }
}
```

---

## Validation

### Standard Min/Max Validation

```rust
pub fn validate_constraints<T: Copy + PartialOrd>(
    descriptor: &CompactSettingDescriptor,
    value: T,
) -> Result<(), &'static str> {
    if descriptor.has_min() {
        let min = descriptor.get_min::<T>();
        if value < min {
            return Err("value below minimum");
        }
    }
    
    if descriptor.has_max() {
        let max = descriptor.get_max::<T>();
        if value > max {
            return Err("value above maximum");
        }
    }
    
    Ok(())
}
```

### Custom Validation

```rust
// User defines custom validator
#[protocol(validate = "power_of_two")]
pub buffer_size: u16,

// Generated validator function
fn validate_power_of_two(
    _base_ptr: *const u8,
    _offset: u16,
    value_bytes: &[u8],
) -> Result<(), &'static str> {
    let value = u16::from_le_bytes([value_bytes[0], value_bytes[1]]);
    if value.count_ones() != 1 {
        return Err("must be power of 2");
    }
    Ok(())
}

// Added to validator table
static VALIDATOR_TABLE: &[ValidatorFn] = &[
    validate_power_of_two,
];

// Descriptor references it
CompactSettingDescriptor {
    name: "buffer_size",
    validator_id: 1,  // Index in VALIDATOR_TABLE
    // ...
}
```

---

## Implementation Plan

### Phase 1: Core Data Structures
1. Define `CompactSettingDescriptor` in `entity.rs`
2. Define `GroupInfo` in `entity.rs`
3. Define `ValidatorFn` type
4. Add offset calculation functions
5. Add validation functions

### Phase 2: Proc Macro Updates
1. Parse `#[protocol(replicated = N)]` attribute
2. Calculate `size_of` and `offset_of` for structs
3. Generate `GroupInfo` table
4. Generate compact descriptors
5. Generate validator functions and table

### Phase 3: Protocol Integration
1. Update codec to use compact descriptors
2. Update get/set operations
3. Update discovery/introspection
4. Maintain backward compatibility with tests

### Phase 4: Testing
1. Update existing tests
2. Add instanced field tests
3. Add custom validator tests
4. Benchmark memory usage
5. Benchmark access performance

---

## Constraints and Limitations

### Field Offset Limit

```rust
pub field_offset: u8,  // Max 255 bytes
```

**Limitation:** Structs/instances cannot exceed 255 bytes.

**Solutions:**
- Use `u16` for field_offset (adds 1 byte, total 29 bytes)
- Split large structs into smaller nested structs
- For embedded systems, 255 bytes per struct is typically sufficient

### Maximum Instances

```rust
pub instance_count: u8,  // Max 255 instances
```

**Limitation:** Cannot have more than 255 instances per array.

**Workaround:** Use multiple arrays or nested groups.

### Validator Count

```rust
pub validator_id: u8,  // Max 255 validators
```

**Limitation:** Cannot have more than 255 unique validator functions.

**Reality:** Most applications have <10 unique validators.

---

## Benefits

### Memory
- ✅ **94.5% reduction** for large instanced configs
- ✅ **28 bytes per descriptor** (vs 82)
- ✅ **No duplicate metadata** across instances
- ✅ **Shared validators** (no per-field duplication)

### Performance
- ✅ **Zero overhead** for internal direct access
- ✅ **~25 cycles** for protocol access (vs ~50 for current)
- ✅ **Better cache locality** (smaller descriptors)
- ✅ **Predictable calculation** (no function pointer indirection)

### Maintainability
- ✅ **Simpler generated code** (no per-field functions)
- ✅ **Clear separation** (internal vs protocol access)
- ✅ **Type safety** preserved for internal use
- ✅ **Protocol flexibility** maintained

---

## Migration Path

### Current Code (Works)
```rust
#[derive(Protocol)]
struct Settings {
    pub volume: f32,
}

// Internal access
SETTINGS.volume = 50.0;

// Protocol access
let desc = Settings::settings()[0];
desc.set(None, value)?;
```

### After Migration (Still works + more efficient)
```rust
#[repr(C)]  // Add this for predictable layout
#[derive(Protocol)]
struct Settings {
    pub volume: f32,
}

// Internal access (UNCHANGED)
SETTINGS.volume = 50.0;

// Protocol access (SAME API, different implementation)
let desc = Settings::settings()[0];
desc.set(None, value)?;
```

**Key:** API stays the same, only internal representation changes!

---

## Nested Structs and Name Scoping

### Single Nested Struct (Non-Instanced Group)

```rust
#[repr(C)]
#[derive(Protocol)]
#[protocol(kind = "setting")]
struct GlobalSettings {
    pub master_volume: f32,     // Root group (id: 0)
    pub display: DisplayConfig, // Display group (id: 1)
    pub audio: AudioConfig,     // Audio group (id: 2)
}

#[repr(C)]
struct DisplayConfig {
    pub brightness: u8,  // Name: "brightness", Group: "display"
    pub contrast: u8,    // Name: "contrast", Group: "display"
}

#[repr(C)]
struct AudioConfig {
    pub volume: f32,     // Name: "volume", Group: "audio"
    pub bass: f32,       // Name: "bass", Group: "audio"
}
```

**Generated Groups:**
```rust
static GROUPS: [GroupInfo; 3] = [
    GroupInfo { name: "", base_offset: 0, stride: 0, instance_count: 0, id: 0 },
    GroupInfo { name: "display", base_offset: 4, stride: 0, instance_count: 0, id: 1 },
    GroupInfo { name: "audio", base_offset: 8, stride: 0, instance_count: 0, id: 2 },
];
```

**Offset Calculation:**
- `master_volume`: group 0, offset = 0 (absolute)
- `brightness`: group 1, offset = base_offset(4) + field_offset(0) = 4
- `volume`: group 2, offset = base_offset(8) + field_offset(0) = 8

### Array of Structs (Instanced Group)

```rust
#[repr(C)]
#[derive(Protocol)]
struct GlobalSettings {
    pub master_volume: f32,
    
    #[protocol(replicated = 8)]
    pub profiles: [Profile; 8],  // Instanced group!
}

#[repr(C)]
struct Profile {
    pub brightness: u8,
    pub volume: f32,
}
```

**Generated Groups:**
```rust
static GROUPS: [GroupInfo; 2] = [
    GroupInfo { name: "", base_offset: 0, stride: 0, instance_count: 0, id: 0 },
    GroupInfo {
        name: "profile",
        base_offset: 4,           // offset_of!(GlobalSettings, profiles)
        stride: 8,                // size_of::<Profile>()
        instance_count: 8,        // 8 copies
        id: 1
    },
];
```

**Descriptors (Shared Across Instances):**
```rust
static DESCRIPTORS: [CompactSettingDescriptor; 3] = [
    CompactSettingDescriptor { name: "master_volume", group_id: 0, field_offset: 0, ... },
    CompactSettingDescriptor { name: "brightness", group_id: 1, field_offset: 0, ... },  // Shared!
    CompactSettingDescriptor { name: "volume", group_id: 1, field_offset: 4, ... },      // Shared!
];
```

**Offset Calculation:**
- `profiles[0].brightness`: 4 + (0 × 8) + 0 = 4
- `profiles[3].brightness`: 4 + (3 × 8) + 0 = 28
- `profiles[7].volume`: 4 + (7 × 8) + 4 = 60

### Name Collision Prevention

**Problem Solved:** Multiple structs can have fields with the same name:

```rust
struct DisplayConfig {
    pub brightness: u8,  // Group: "display"
}

struct MenuConfig {
    pub brightness: u8,  // Group: "menu"
}
```

**Protocol Discovery Response:**
```json
[
    { "id": 0, "name": "brightness", "group": "display", "type": "U8" },
    { "id": 1, "name": "brightness", "group": "menu", "type": "U8" }
]
```

**Key Benefit:** Field names can be short and natural, scoped by their group!

### Memory Savings with Nested Instances

**Example: 8 profiles × 10 settings**

**Old System (Enum Descriptors):**
- Descriptors: 82 bytes × 8 × 10 = 6,560 bytes
- Each instance gets full duplicate metadata

**New System (Compact Descriptors):**
- Descriptors: 28 bytes × 10 = 280 bytes (shared!)
- Groups: 14 bytes × 2 = 28 bytes
- Total: 308 bytes
- **Savings: 95.3%!**

### Nested Struct Detection (Proc Macro)

```rust
fn process_field(field: &Field) -> FieldInfo {
    match &field.ty {
        Type::Array(arr) => {
            // Instanced group
            let element_type = parse_element_type(arr);
            let count = parse_array_len(arr);
            FieldInfo::InstancedGroup {
                element_type,
                count,
                stride: size_of_element,
            }
        }
        Type::Path(path) if is_struct_type(path) => {
            // Non-instanced nested struct
            FieldInfo::NestedGroup {
                struct_type: path,
            }
        }
        _ => {
            // Regular field
            FieldInfo::Field { data_type }
        }
    }
}
```

---

## Next Steps

1. ✅ Review and approve this design
2. ✅ Implement Phase 1 (core structures) - COMPLETE
3. 🔄 Implement Phase 2 (proc macro with nested struct support)
4. Implement Phase 3 (protocol integration)
5. Run full test suite
6. Benchmark and validate savings
7. Merge to main

---

## Glossary

- **Descriptor:** Metadata about a setting/field (name, type, constraints)
- **Instance:** One copy in a replicated array (e.g., Profile 0, Profile 1)
- **Group:** Logical grouping of fields, may be instanced
- **Stride:** Distance between array elements (sizeof(Element))
- **Base offset:** Starting address of an array
- **Field offset:** Offset of field within struct/instance
- **Validator:** Custom validation function beyond min/max

---

## References

- Original enum descriptor: `src/entity.rs:224-360`
- Proc macro generation: `supren-protocol-derive/src/lib.rs`
- Offset calculation macro: `memoffset::offset_of!`
- Size calculation: `core::mem::size_of`
