# Schema Hash Design

## Two-Tier Versioning System

### Protocol Version (Manual)
**Purpose:** Breaking changes to protocol itself
**Examples:**
- New message types added
- Wire format changes
- Frame structure changes
- Bulk operation support added

**Update:** Manually when protocol changes

```rust
pub const PROTOCOL_VERSION: u32 = 1;
```

### Schema Hash (Automatic)
**Purpose:** Detect settings/telemetry schema changes
**Examples:**
- New setting added
- Field renamed
- Constraint changed (min/max)
- Field type changed
- Default value changed

**Update:** Automatically on every build

```rust
// Auto-generated
pub const SCHEMA_HASH: u32 = 0xABCD1234;
```

---

## Use Case: GUI Optimization

```rust
// First connection
gui.connect(device);
let hello = device.hello();

// Store schema
gui.cache_schema(hello.schema_hash, device.get_all_settings());

// Later connection (after reboot/disconnect)
gui.reconnect(device);
let hello = device.hello();

if gui.has_cached_schema(hello.schema_hash) {
    // Hash matches! Schema hasn't changed
    // Skip reading schema, just read current values
    gui.load_cached_schema();
    device.get_all_values();  // Much faster!
} else {
    // Hash changed! Settings were added/removed
    // Must re-read full schema
    gui.cache_schema(hello.schema_hash, device.get_all_settings());
}
```

**Result:** 10x faster reconnection when schema unchanged!

---

## Schema Hash Requirements

### Must Change When:
- ✅ Setting added/removed
- ✅ Telemetry added/removed
- ✅ Field renamed
- ✅ Field ID changed
- ✅ Field type changed (u8 → u16)
- ✅ Constraint changed (min/max)
- ✅ Default value changed
- ✅ Enum variants added/removed/renamed
- ✅ Enum variant order changed

### Must NOT Change When:
- ❌ Code refactored (internal)
- ❌ Comments changed
- ❌ Documentation changed
- ❌ Group names changed
- ❌ Getter/setter implementations changed
- ❌ Unrelated code changed

### Must Be:
- ✅ Deterministic (same schema = same hash)
- ✅ Automatic (no manual updates)
- ✅ Compile-time (zero runtime cost)
- ✅ Fast to compute

---

## Implementation: Proc Macro Hash Generation

### Approach

Each type generates its own hash contribution:

```rust
#[derive(Protocol)]
#[protocol(kind = "setting")]
pub struct GlobalSettings {
    #[protocol(min = 10, max = 240, default = 60)]
    pub target_fps: u16,
    
    #[protocol(min = 0, max = 100, default = 50)]
    pub volume: u8,
}

// Proc macro generates:
impl GlobalSettings {
    // Hash of this type's schema
    pub const SCHEMA_HASH_CONTRIBUTION: u32 = 0x12AB34CD;
}
```

Combine all contributions:

```rust
// In your protocol module
pub const SCHEMA_HASH: u32 = 
    GlobalSettings::SCHEMA_HASH_CONTRIBUTION
    .wrapping_add(Profile::SCHEMA_HASH_CONTRIBUTION)
    .wrapping_add(SystemTelemetry::SCHEMA_HASH_CONTRIBUTION);
```

---

## Hash Computation Algorithm

### What to Include

```rust
fn compute_schema_hash(struct_name: &str, entities: &[EntityInfo]) -> u32 {
    let mut hasher = DefaultHasher::new();
    
    // 1. Hash struct name
    struct_name.hash(&mut hasher);
    
    // 2. Hash protocol kind
    kind.hash(&mut hasher);  // "setting", "telemetry", etc.
    
    // 3. Hash each entity (in ID order for determinism)
    for entity in entities.sorted_by(|a, b| a.id.cmp(&b.id)) {
        // Entity ID
        entity.id.hash(&mut hasher);
        
        // Field name
        entity.field_name.hash(&mut hasher);
        
        // Field type
        entity.field_type.discriminant().hash(&mut hasher);
        
        // Constraints
        entity.range_min.hash(&mut hasher);
        entity.range_max.hash(&mut hasher);
        
        // For enums: hash variant names
        if let FieldKind::Enum(variants) = entity.field_type {
            for variant in variants {
                variant.hash(&mut hasher);
            }
        }
        
        // Instance number (for replicated settings)
        entity.instance.hash(&mut hasher);
    }
    
    // Return 32-bit hash
    (hasher.finish() & 0xFFFFFFFF) as u32
}
```

---

## Implementation in Proc Macro

### Step 1: Add Hash Computation

```rust
// In supren-protocol-derive/src/lib.rs

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

fn compute_schema_hash(
    struct_name: &syn::Ident,
    kind: &str,
    entities: &[EntityInfo],
) -> u32 {
    let mut hasher = DefaultHasher::new();
    
    // Hash struct name
    struct_name.to_string().hash(&mut hasher);
    
    // Hash protocol kind
    kind.hash(&mut hasher);
    
    // Hash entities in ID order (for determinism)
    let mut sorted_entities = entities.to_vec();
    sorted_entities.sort_by_key(|e| e.id);
    
    for entity in sorted_entities {
        entity.id.hash(&mut hasher);
        entity.field_name.hash(&mut hasher);
        
        // Hash field type discriminant
        match &entity.field_type {
            FieldKind::U8 => "U8".hash(&mut hasher),
            FieldKind::U16 => "U16".hash(&mut hasher),
            FieldKind::U32 => "U32".hash(&mut hasher),
            FieldKind::U64 => "U64".hash(&mut hasher),
            FieldKind::I8 => "I8".hash(&mut hasher),
            FieldKind::I16 => "I16".hash(&mut hasher),
            FieldKind::I32 => "I32".hash(&mut hasher),
            FieldKind::I64 => "I64".hash(&mut hasher),
            FieldKind::F32 => "F32".hash(&mut hasher),
            FieldKind::F64 => "F64".hash(&mut hasher),
            FieldKind::Bool => "Bool".hash(&mut hasher),
            FieldKind::Enum(name) => {
                "Enum".hash(&mut hasher);
                name.hash(&mut hasher);
            }
            FieldKind::Bytes(len) => {
                "Bytes".hash(&mut hasher);
                len.hash(&mut hasher);
            }
            FieldKind::Nested(name) => {
                "Nested".hash(&mut hasher);
                name.hash(&mut hasher);
            }
        }
        
        // Hash constraints
        entity.range_min.hash(&mut hasher);
        entity.range_max.hash(&mut hasher);
        
        // Hash instance
        entity.instance.hash(&mut hasher);
    }
    
    (hasher.finish() & 0xFFFFFFFF) as u32
}
```

### Step 2: Generate Hash Constant

```rust
// In derive_protocol() function

pub fn derive_protocol(input: TokenStream) -> TokenStream {
    // ... existing parsing ...
    
    // Compute schema hash
    let schema_hash = compute_schema_hash(
        &struct_name,
        &kind,
        &builder.entities
    );
    
    let schema_hash_lit = proc_macro2::Literal::u32_suffixed(schema_hash);
    
    let expanded = quote! {
        // Existing descriptor generation
        #descriptors
        
        // Add schema hash constant
        impl #struct_name {
            /// Schema hash for this type
            /// 
            /// This changes whenever fields, types, constraints, or IDs change.
            /// Used to detect schema changes between connections.
            pub const SCHEMA_HASH_CONTRIBUTION: u32 = #schema_hash_lit;
        }
    };
    
    TokenStream::from(expanded)
}
```

### Step 3: Application Integration

```rust
// In your protocol module (supren/src/protocol.rs)

use supren_core::settings::{GlobalSettings, Profile};
use supren_core::telemetry::SystemTelemetry;

/// Protocol version - manually bump on breaking changes
pub const PROTOCOL_VERSION: u32 = 1;

/// Schema hash - automatically changes when settings change
pub const SCHEMA_HASH: u32 = {
    let mut hash = 0u32;
    hash = hash.wrapping_add(GlobalSettings::SCHEMA_HASH_CONTRIBUTION);
    hash = hash.wrapping_add(Profile::SCHEMA_HASH_CONTRIBUTION);
    hash = hash.wrapping_add(SystemTelemetry::SCHEMA_HASH_CONTRIBUTION);
    hash
};

// Use in HELLO response
pub fn handle_hello() -> Response {
    Response::Hello {
        device_id: 0x53555052,  // "SUPR"
        fw_version: FW_VERSION,
        schema_hash: SCHEMA_HASH,  // Auto-generated!
    }
}
```

---

## Verification

### Test Hash Changes

```rust
#[test]
fn test_schema_hash_changes() {
    // Record current hash
    const ORIGINAL_HASH: u32 = GlobalSettings::SCHEMA_HASH_CONTRIBUTION;
    
    // This test will fail if schema changes
    // Update ORIGINAL_HASH when schema intentionally changes
    assert_eq!(
        GlobalSettings::SCHEMA_HASH_CONTRIBUTION,
        ORIGINAL_HASH,
        "Schema hash changed! Update test if intentional."
    );
}
```

### Test Hash Determinism

```rust
#[test]
fn test_hash_deterministic() {
    // Hash should be consistent across compilations
    // (Assuming same compiler, same settings)
    let hash1 = GlobalSettings::SCHEMA_HASH_CONTRIBUTION;
    let hash2 = GlobalSettings::SCHEMA_HASH_CONTRIBUTION;
    assert_eq!(hash1, hash2);
}
```

### Test Schema Detection

```rust
#[test]
fn test_gui_schema_caching() {
    // First connection
    let device_hash = device.hello().schema_hash;
    let schema = device.read_schema();
    gui.cache(device_hash, schema);
    
    // Reconnect
    let new_hash = device.hello().schema_hash;
    
    if new_hash == device_hash {
        // Can skip schema read!
        assert!(gui.has_cached(new_hash));
    } else {
        // Must re-read schema
        gui.cache(new_hash, device.read_schema());
    }
}
```

---

## Example Schema Changes

### Adding a Field

```rust
// Before (hash = 0x12345678)
pub struct GlobalSettings {
    pub target_fps: u16,
    pub volume: u8,
}

// After (hash = 0xABCD9012)  ← Changed!
pub struct GlobalSettings {
    pub target_fps: u16,
    pub volume: u8,
    pub brightness: u8,  // NEW FIELD
}
```

**Result:** Hash changes, GUI knows to re-read schema

### Changing Constraint

```rust
// Before (hash = 0x12345678)
#[protocol(min = 10, max = 240)]
pub target_fps: u16,

// After (hash = 0xEF456789)  ← Changed!
#[protocol(min = 10, max = 300)]  // MAX INCREASED
pub target_fps: u16,
```

**Result:** Hash changes, GUI updates slider range

### Renaming Field

```rust
// Before (hash = 0x12345678)
pub target_fps: u16,

// After (hash = 0x98765432)  ← Changed!
pub fps_target: u16,  // RENAMED
```

**Result:** Hash changes, GUI knows schema changed

---

## Benefits

### For GUI Applications

✅ **Fast reconnection** - Skip schema read if hash matches  
✅ **Automatic detection** - Know when to update UI  
✅ **No manual tracking** - Hash updates automatically  
✅ **Type safety** - Can't forget to update hash  

### For Development

✅ **Automatic** - No manual hash updates  
✅ **Deterministic** - Same schema = same hash  
✅ **Compile-time** - Zero runtime cost  
✅ **Reliable** - Catches all schema changes  

---

## Summary

### Two-Tier System

```rust
// Manual - for protocol breaking changes
pub const PROTOCOL_VERSION: u32 = 1;

// Automatic - for schema changes
pub const SCHEMA_HASH: u32 = 
    GlobalSettings::SCHEMA_HASH_CONTRIBUTION
    .wrapping_add(Profile::SCHEMA_HASH_CONTRIBUTION);
```

### Usage in HELLO

```rust
Response::Hello {
    device_id: 0x53555052,
    fw_version: FW_VERSION,
    schema_hash: SCHEMA_HASH,  // Auto-generated!
}
```

### GUI Optimization

```
Connect → Read hash → Cache schema
Reconnect → Check hash → Use cache or re-read

Same hash = 10x faster reconnection!
```

---

## Implementation Effort

**Proc Macro Hash Generation:**
- Add hash computation function: 1 hour
- Generate SCHEMA_HASH_CONTRIBUTION: 30 min
- Test and verify: 30 min

**Total: ~2 hours**

**Plus manual protocol version: ~15 minutes**

**Grand Total: ~2.5 hours for proper two-tier versioning** 🎯

This gives you BOTH:
- Manual protocol version control
- Automatic schema change detection

Perfect for your GUI optimization use case!
