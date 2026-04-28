# Supren Protocol - Usage Guide

## Complete Low-Overhead Embedded Protocol System

The supren-protocol system provides **zero-overhead telemetry** and **automatic schema generation** for embedded devices with clean integration into your settings structures.

---

## Quick Start

### 1. Define Your Settings

```rust
use supren_protocol::Protocol;

#[derive(Protocol)]
#[protocol(kind = "setting")]
pub struct GlobalSettings {
    pub version: u16,
    
    #[protocol(min = 10, max = 240)]
    pub target_fps: u16,
    
    #[protocol(min = 0, max = 100)]
    pub volume: u8,
    
    pub enabled: bool,
}
```

### 2. Implement ProtocolType

```rust
use supren_protocol::protocol_type::ProtocolType;

impl ProtocolType for GlobalSettings {
    fn protocol_ref() -> &'static Self {
        // Return reference to your cached settings
        &CACHED_SETTINGS
    }
    
    fn protocol_update<F>(f: F) -> Result<(), ()>
    where
        F: FnOnce(&mut Self)
    {
        // Update settings and save to flash
        update_and_store_settings(f)
    }
}
```

### 3. Use Protocol Features

```rust
// Get all settings descriptors
let settings = GlobalSettings::settings();

// Access via protocol
for setting in settings {
    let id = setting.info().id;
    let name = setting.info().name;
    println!("Setting {} (ID {})", name, id);
}
```

---

## Bulk Operations

### Get All Settings at Once

The protocol supports efficient bulk operations that chunk data into 256-byte frames:

```rust
// Host sends: GET_ALL_SETTINGS
// Device responds with:
// - VALUE_CHUNK (up to 16 values per frame)
// - VALUE_CHUNK (next batch)
// - GET_ALL_DONE (total count)
```

**Benefits:**
- Single request for all settings
- Automatic chunking for frame size limits
- Up to 16 values per chunk (each up to 8 bytes)
- Total overhead: ~3 bytes per value

### Get All Telemetry

```rust
// Host sends: GET_ALL_TELEMETRY
// Device streams all telemetry values in chunks
```

---

## Profile Replication

Create multiple instances automatically:

```rust
#[derive(Protocol)]
#[protocol(kind = "setting", replicate = 64)]
pub struct Profile {
    pub name: [u8; 16],
    pub brightness: u8,
    pub contrast: u8,
}

// Generates 64 × 3 = 192 settings
// IDs: 1-3 (profile 0), 1001-1003 (profile 1), etc.
```

---

## Telemetry (Zero-Overhead)

```rust
#[derive(Protocol)]
#[protocol(kind = "telemetry")]
pub struct SystemStats {
    pub uptime_ms: u64,
    pub heap_free: u32,
    pub cpu_usage: u16,
}

impl ProtocolType for SystemStats {
    fn protocol_ref() -> &'static Self {
        &SYSTEM_TELEMETRY  // Direct static reference
    }
    
    fn protocol_update<F>(_f: F) -> Result<(), ()> {
        Err(())  // Telemetry is read-only
    }
}
```

**Zero-copy guarantee:**
- Telemetry getters read directly from static memory
- No allocations, no copies
- Single pointer dereference per read

---

## Enum Support

```rust
#[derive(Protocol)]
#[repr(u8)]
enum OutputMode {
    Off = 0,
    Dim = 1,
    Bright = 2,
}

#[derive(Protocol)]
#[protocol(kind = "setting")]
struct DeviceSettings {
    #[protocol(enum_type = "OutputMode")]
    pub mode: u8,
}

// Host receives enum variants in schema
// Values transmitted as u8 (1 byte)
```

---

## Clean Settings Integration

### Before (Manual)

```rust
pub struct GlobalSettings {
    pub version: u16,
    pub fps: u16,
    // ... many fields
}

impl GlobalSettings {
    pub const fn const_default() -> Self {
        Self {
            version: 1,
            fps: 60,
            // ... repeat all fields
        }
    }
}
```

### After (Protocol-Driven)

```rust
#[derive(Protocol, Default)]
#[protocol(kind = "setting")]
pub struct GlobalSettings {
    #[protocol(min = 10, max = 240)]
    pub target_fps: u16,  // Default comes from Default trait
    
    pub volume: u8,
}

// Default implementation can be derived
// Protocol descriptors store defaults automatically
```

---

## Memory Overhead

| Component | RAM | Flash |
|-----------|-----|-------|
| Entity descriptors | 0 | ~50 bytes/entity |
| Getter/setter functions | 0 | ~20 bytes/entity |
| Bulk operation buffers | ~200 bytes | 0 |
| **Total (100 entities)** | **~200 bytes** | **~7 KB** |

**Comparison to alternatives:**
- JSON schema: ~500 bytes RAM + slow parsing
- Manual protocol: High maintenance, error-prone
- This system: **Minimal RAM, compile-time generation**

---

## Protocol Message Flow

### Schema Discovery

```
Host → HELLO_REQ
Device → HELLO_RESP {device_id, fw_version, schema_hash}

Host → GET_SCHEMA_REQ
Device → ENTITY_INFO {id=1, name="fps", type=U16, min=10, max=240}
Device → ENTITY_INFO {id=2, name="volume", type=U8, min=0, max=100}
Device → SCHEMA_DONE {count=2}
```

### Bulk Get

```
Host → GET_ALL_SETTINGS
Device → VALUE_CHUNK {count=3, [(1, 60), (2, 75), (3, 1)]}
Device → GET_ALL_DONE {total=3}
```

### Individual Access

```
Host → GET_REQ(id=1)
Device → GET_RESP(id=1, value=[60, 0])  // 60 as u16

Host → SET_REQ(id=2, value=[80])
Device → SET_RESP(status=0)  // Success
```

---

## Advanced Features

### Chunked Schema Transfer

For devices with many entities (>50), schema is automatically chunked:

```rust
// Each ENTITY_INFO frame: ~40 bytes
// Max per frame: ~6 entities
// Automatically split across multiple frames
```

### Query by Group

```rust
// Get only display-related settings
let display_settings = GlobalSettings::settings_in_group("display");

// Get all nested settings
let all_io = GlobalSettings::settings_with_prefix("io");
```

### Constraints and Validation

```rust
#[protocol(min = 0, max = 100)]
pub volume: u8,  // Host can validate before sending

// Setter can also validate
fn setter(value: u8) -> Result<(), ()> {
    if value > 100 { return Err(()); }
    // Update...
}
```

---

## Best Practices

### 1. Use ProtocolType for All Protocol Entities

```rust
impl ProtocolType for MySettings {
    fn protocol_ref() -> &'static Self {
        &CACHED_SETTINGS  // Your storage system
    }
    
    fn protocol_update<F>(f: F) -> Result<(), ()> {
        // Integrate with your storage
        update_and_store(f)
    }
}
```

### 2. Separate Settings, Telemetry, Commands

```rust
#[protocol(kind = "setting")]    // Mutable config
#[protocol(kind = "telemetry")]  // Read-only data
#[protocol(kind = "input")]      // Write-only actions
```

### 3. Use Bulk Operations

```rust
// Good: Single request for all settings
GET_ALL_SETTINGS

// Less efficient: Individual requests
GET_REQ(1), GET_REQ(2), GET_REQ(3), ...
```

### 4. Minimize Entity Count

- Use nested structs for logical grouping
- Profile replication for similar structures
- Consider if telemetry needs protocol exposure

---

## Size Optimization Tips

1. **Use smallest types**: `u8` instead of `u32` when possible
2. **Profile replication**: Better than individual definitions
3. **Shared enums**: Define once, use in multiple structs
4. **Selective exposure**: Not every field needs protocol access

---

## Integration Example

```rust
// Define settings
#[derive(Protocol, Default, Serialize, Deserialize)]
#[protocol(kind = "setting")]
pub struct GlobalSettings {
    pub version: u16,
    #[protocol(min = 10, max = 240)]
    pub fps: u16,
}

// Implement protocol integration
impl ProtocolType for GlobalSettings {
    fn protocol_ref() -> &'static Self {
        get_cached_settings()
    }
    
    fn protocol_update<F>(f: F) -> Result<(), ()> {
        update_and_store_settings(f)
    }
}

// Use in protocol handler
let settings = GlobalSettings::settings();
for setting in settings {
    // Register with protocol system
}
```

---

## Summary

✅ **Zero-overhead telemetry** - Direct memory reads  
✅ **Automatic schema generation** - No manual maintenance  
✅ **Bulk operations** - Efficient multi-value transfer  
✅ **Clean integration** - Minimal boilerplate  
✅ **Compile-time safety** - Type-checked getters/setters  
✅ **Embedded-first** - no_std, minimal RAM usage  

**Memory cost**: ~70 bytes Flash per entity, ~200 bytes RAM total  
**Build overhead**: Proc macro (compile-time only)  
**Runtime overhead**: Zero for telemetry, minimal for settings  
