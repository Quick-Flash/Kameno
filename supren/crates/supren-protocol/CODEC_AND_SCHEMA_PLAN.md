# Implementation Plan: SET_MULTIPLE Codec & Schema Hash

## Issue #1: SET_MULTIPLE Codec Implementation

### Current State

**Messages defined:**
```rust
// In messages.rs - DONE ✅
MessageType::SetMultipleReq = 0x74,
MessageType::SetMultipleResp = 0x75,

Request::SetMultiple {
    count: u8,
    items: [(u16, u8, [u8; 8]); 16],
}

Response::SetMultipleResp {
    success_count: u8,
    failed_count: u8,
    failed_mask: u16,
}
```

**Codecs missing:**
```rust
// In codec.rs - TODO ❌
decode_request() doesn't handle SetMultipleReq
encode_set_multiple_resp() doesn't exist
```

---

### Wire Format Design

#### SetMultipleReq Wire Format

```
Byte 0:      count (u8)                    // Number of items (1-16)
Byte 1-2:    id[0] (u16 LE)                // First item ID
Byte 3:      len[0] (u8)                   // First item value length (1-8)
Byte 4-11:   value[0] (8 bytes)            // First item value (padded)
Byte 12-13:  id[1] (u16 LE)                // Second item ID
Byte 14:     len[1] (u8)                   // Second item value length
Byte 15-22:  value[1] (8 bytes)            // Second item value
...
(repeat for count items)

Total: 1 + (count * 11) bytes
Max: 1 + (16 * 11) = 177 bytes (fits in 256 byte frame)
```

**Example:**
```
// Set 3 values
count = 3

Item 0: target_fps = 120 (u16)
  id = 0x0001 (1)
  len = 2
  value = [120, 0, 0, 0, 0, 0, 0, 0]

Item 1: volume = 75 (u8)
  id = 0x0002 (2)
  len = 1
  value = [75, 0, 0, 0, 0, 0, 0, 0]

Item 2: gamma = 2.2 (f32)
  id = 0x0005 (5)
  len = 4
  value = [0xCD, 0xCC, 0x0C, 0x40, 0, 0, 0, 0]  // 2.2 in LE

Wire bytes:
[03] [01 00] [02] [78 00 00 00 00 00 00 00] [02 00] [01] [4B 00 00 00 00 00 00 00] [05 00] [04] [CD CC 0C 40 00 00 00 00]
```

#### SetMultipleResp Wire Format

```
Byte 0:      success_count (u8)
Byte 1:      failed_count (u8)
Byte 2-3:    failed_mask (u16 LE)

Total: 4 bytes
```

**Example:**
```
// 2 succeeded, 1 failed (item[2])
success_count = 2
failed_count = 1
failed_mask = 0b0100 = 0x04

Wire bytes:
[02] [01] [04 00]
```

---

### Implementation Code

#### Decode SetMultipleReq

```rust
// Add to decode_request() in codec.rs

MessageType::SetMultipleReq => {
    if payload.is_empty() {
        return None;
    }
    
    let count = payload[0];
    if count == 0 || count > 16 {
        return None;
    }
    
    let mut items = [(0u16, 0u8, [0u8; 8]); 16];
    let mut offset = 1;
    
    for i in 0..count as usize {
        // Need at least 11 bytes per item (id + len + 8 value bytes)
        if offset + 11 > payload.len() {
            return None;
        }
        
        // Parse ID (u16 LE)
        let id = u16::from_le_bytes([
            payload[offset],
            payload[offset + 1],
        ]);
        
        // Parse length
        let len = payload[offset + 2];
        if len > 8 {
            return None;  // Invalid length
        }
        
        // Parse value (always 8 bytes in wire format)
        let mut value = [0u8; 8];
        value.copy_from_slice(&payload[offset + 3..offset + 11]);
        
        items[i] = (id, len, value);
        offset += 11;
    }
    
    Some(Request::SetMultiple { count, items })
}
```

#### Encode SetMultipleResp

```rust
// Add new function to codec.rs

/// Encode SET_MULTIPLE_RESP
pub fn encode_set_multiple_resp(
    success_count: u8,
    failed_count: u8,
    failed_mask: u16,
    buf: &mut [u8],
) -> usize {
    buf[0] = success_count;
    buf[1] = failed_count;
    buf[2..4].copy_from_slice(&failed_mask.to_le_bytes());
    4
}
```

#### Update SetResp Encoder

```rust
// Update existing function to include ID

/// Encode SET_RESP (updated to include ID)
pub fn encode_set_resp(id: u16, status: u8, buf: &mut [u8]) -> usize {
    buf[0..2].copy_from_slice(&id.to_le_bytes());
    buf[2] = status;
    3  // Now 3 bytes instead of 1
}
```

---

### Testing

```rust
#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_decode_set_multiple() {
        let payload = [
            3,           // count = 3
            // Item 0: id=1, len=2, value=[120, 0]
            1, 0,        // id (LE)
            2,           // len
            120, 0, 0, 0, 0, 0, 0, 0,  // value
            // Item 1: id=2, len=1, value=[75]
            2, 0,
            1,
            75, 0, 0, 0, 0, 0, 0, 0,
            // Item 2: id=5, len=4, value=[f32 2.2]
            5, 0,
            4,
            0xCD, 0xCC, 0x0C, 0x40, 0, 0, 0, 0,
        ];
        
        let req = decode_request(0x74, &payload).unwrap();
        
        match req {
            Request::SetMultiple { count, items } => {
                assert_eq!(count, 3);
                assert_eq!(items[0].0, 1);  // id
                assert_eq!(items[0].1, 2);  // len
                assert_eq!(items[0].2[0], 120);
                assert_eq!(items[1].0, 2);
                assert_eq!(items[2].0, 5);
            }
            _ => panic!("Wrong request type"),
        }
    }
    
    #[test]
    fn test_encode_set_multiple_resp() {
        let mut buf = [0u8; 256];
        let len = encode_set_multiple_resp(2, 1, 0b0100, &mut buf);
        
        assert_eq!(len, 4);
        assert_eq!(buf[0], 2);  // success_count
        assert_eq!(buf[1], 1);  // failed_count
        assert_eq!(buf[2], 4);  // failed_mask low byte
        assert_eq!(buf[3], 0);  // failed_mask high byte
    }
}
```

---

## Issue #2: Schema Hash Generation

### Current State

**Placeholder hash:**
```rust
// Currently hardcoded in examples
const SCHEMA_HASH: u32 = 0x12345678;
```

**Problem:**
- Client and device can have mismatched schemas
- No detection of incompatibility
- Breaking changes go unnoticed

---

### Design Goals

1. **Deterministic** - Same schema always produces same hash
2. **Compile-time** - No runtime overhead
3. **Sensitive** - Changes to any descriptor affects hash
4. **Fast** - Hash computation is quick

---

### What to Hash

**Include in hash:**
- ✅ Entity IDs
- ✅ Entity names
- ✅ Entity types (U8, U16, Enum, etc.)
- ✅ Constraints (min, max)
- ✅ Default values
- ✅ Enum variant names and order
- ✅ Instance numbers (for replication)

**Exclude from hash:**
- ❌ Descriptions/documentation
- ❌ Getter/setter function pointers
- ❌ Group names (internal organization)

---

### Implementation Strategy

#### Option A: Build Script (Recommended)

**Pros:**
- Full access to generated descriptors
- Can inspect all fields
- Easy to debug

**Cons:**
- Requires build.rs
- Extra build step

**Implementation:**

```rust
// In build.rs

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

fn main() {
    // This would need to parse the generated descriptors
    // or have the proc macro output them to a file
    
    let schema_hash = compute_schema_hash();
    
    println!("cargo:rustc-env=SCHEMA_HASH={}", schema_hash);
}

fn compute_schema_hash() -> u32 {
    let mut hasher = DefaultHasher::new();
    
    // Hash all descriptors in deterministic order
    // (sorted by ID)
    for descriptor in get_all_descriptors().sort_by(|a, b| a.id.cmp(&b.id)) {
        descriptor.id.hash(&mut hasher);
        descriptor.name.hash(&mut hasher);
        descriptor.dtype.hash(&mut hasher);
        descriptor.min.hash(&mut hasher);
        descriptor.max.hash(&mut hasher);
        descriptor.default.hash(&mut hasher);
    }
    
    hasher.finish() as u32
}
```

#### Option B: Proc Macro Generation (Simpler)

**Pros:**
- No build script needed
- Generated alongside descriptors
- Automatic

**Cons:**
- Harder to inspect all descriptors
- Need to collect from all types

**Implementation:**

```rust
// In proc macro (lib.rs)

// Generate alongside descriptors
pub fn derive_protocol(input: TokenStream) -> TokenStream {
    // ... existing code ...
    
    // After generating descriptors, compute hash
    let schema_hash = compute_hash_for_type(&struct_name, &entities);
    
    quote! {
        // Existing descriptor generation
        #descriptors
        
        // Add hash constant for this type
        impl #struct_name {
            pub const SCHEMA_HASH_CONTRIBUTION: u32 = #schema_hash;
        }
    }
}

fn compute_hash_for_type(name: &Ident, entities: &[EntityInfo]) -> u32 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    
    let mut hasher = DefaultHasher::new();
    
    // Hash type name
    name.to_string().hash(&mut hasher);
    
    // Hash all entities (already sorted by ID)
    for entity in entities {
        entity.id.hash(&mut hasher);
        entity.field_name.hash(&mut hasher);
        // Hash field type, constraints, etc.
    }
    
    hasher.finish() as u32
}
```

Then combine all contributions:

```rust
// In application code
pub const SCHEMA_HASH: u32 = 
    GlobalSettings::SCHEMA_HASH_CONTRIBUTION
    .wrapping_add(Profile::SCHEMA_HASH_CONTRIBUTION)
    .wrapping_add(Telemetry::SCHEMA_HASH_CONTRIBUTION);
```

#### Option C: Manual Registration (Simplest)

**Pros:**
- No magic, explicit
- Easy to understand
- No build complexity

**Cons:**
- Easy to forget to update
- Manual work

**Implementation:**

```rust
// In your protocol module

// Manually bump this when schema changes
pub const SCHEMA_VERSION: u32 = 1;

// Or compute from descriptor count as sanity check
pub const SCHEMA_HASH: u32 = {
    let setting_count = GlobalSettings::settings().len() as u32;
    let telemetry_count = Telemetry::telemetry().len() as u32;
    
    // Simple hash: version * prime + counts
    SCHEMA_VERSION * 31 + setting_count * 17 + telemetry_count * 13
};
```

---

### Recommended Approach

**For Supren: Option C (Manual) → Upgrade to Option B later**

**Phase 1: Manual version (Now)**
```rust
pub const SCHEMA_VERSION: u32 = 1;  // Bump manually on changes
```

**Phase 2: Proc macro (Later)**
```rust
// Auto-generated per type
impl GlobalSettings {
    pub const SCHEMA_HASH_CONTRIBUTION: u32 = 0x12AB34CD;
}

// Combine in app
pub const SCHEMA_HASH: u32 = 
    GlobalSettings::SCHEMA_HASH_CONTRIBUTION
    .wrapping_add(Profile::SCHEMA_HASH_CONTRIBUTION);
```

---

### Testing Schema Hash

```rust
#[test]
fn test_schema_compatibility() {
    // Connect to device
    let hello = device.hello()?;
    
    // Check hash matches
    assert_eq!(
        hello.schema_hash,
        SCHEMA_HASH,
        "Schema mismatch! Device: 0x{:08X}, Client: 0x{:08X}",
        hello.schema_hash,
        SCHEMA_HASH
    );
}

#[test]
fn test_schema_hash_deterministic() {
    // Hash should be same across compilations
    const EXPECTED: u32 = 0xABCD1234;
    assert_eq!(SCHEMA_HASH, EXPECTED);
}
```

---

## Implementation Checklist

### SET_MULTIPLE Codec
- [ ] Add `SetMultipleReq` decode to `codec.rs::decode_request()`
- [ ] Add `encode_set_multiple_resp()` function
- [ ] Update `encode_set_resp()` to include entity ID
- [ ] Add unit tests for decode/encode
- [ ] Test with real protocol handler

**Estimated time: 2 hours**

### Schema Hash
- [ ] Choose implementation strategy (recommend Manual → Proc Macro)
- [ ] Phase 1: Add `SCHEMA_VERSION` constant
- [ ] Update `encode_hello_resp()` to use it
- [ ] Add version check in protocol handler
- [ ] Phase 2 (optional): Add proc macro hash generation
- [ ] Add tests

**Estimated time: 1 hour (manual) or 3 hours (proc macro)**

---

## Summary

**SET_MULTIPLE Codec:**
- Wire format designed ✓
- Decode implementation ready ✓
- Encode implementation ready ✓
- Just needs to be added to `codec.rs`

**Schema Hash:**
- Three options available
- Manual version simplest (1 hour)
- Proc macro version most robust (3 hours)
- Recommend: Start manual, upgrade later

**Total effort: 3-5 hours to complete both**

These are the last two pieces to make the protocol production-ready! 🎯
