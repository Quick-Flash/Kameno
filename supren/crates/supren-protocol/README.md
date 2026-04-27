# Supren Protocol

Binary communication protocol for embedded devices with automatic schema generation.

## Features

- **no_std compatible** - Works on embedded systems with no allocator
- **Zero-overhead telemetry** - Direct memory reads with no copies
- **Automatic ID assignment** - IDs computed at compile-time via derive macro
- **COBS framing** - Reliable byte-stuffing with zero delimiter
- **Nested struct support** - Automatic group hierarchy from struct nesting
- **Profile replication** - Replicate entity trees for multi-profile systems

## Usage Example

```rust
use supren_protocol::Protocol;

// Settings - can have overhead for flash writes
#[derive(Protocol)]
#[protocol(kind = "setting")]
pub struct GlobalSettings {
    #[protocol(range(10..=240))]
    pub target_fps: u16,
    
    #[protocol(range(0..=100))]
    pub volume: u8,
    
    // Nested struct becomes a group automatically
    pub display: DisplayConfig,
}

#[derive(Protocol)]
pub struct DisplayConfig {
    pub brightness: u8,
    pub contrast: u8,
}

// Telemetry - ZERO overhead, direct pointer reads
#[derive(Protocol)]
#[protocol(kind = "telemetry")]
pub struct CpuStats {
    pub core0_usage: f32,
    pub core1_usage: f32,
    pub uptime_ms: u64,
}

// Profile with automatic replication
#[derive(Protocol)]
#[protocol(kind = "setting", replicate = 64)]
pub struct Profile {
    pub name: [u8; 16],
    pub brightness: u8,
}
```

## Generated Schema

```
ID Assignment (automatic depth-first traversal):
1  → target_fps (u16, group="", name="target_fps")
2  → volume (u8, group="", name="volume")
3  → brightness (u8, group="display", name="brightness")
4  → contrast (u8, group="display", name="contrast")

1000 → core0_usage (f32, group="", kind=telemetry)
1001 → core1_usage (f32, group="", kind=telemetry)
1002 → uptime_ms (u64, group="", kind=telemetry)

2000 → name (bytes, group="profile.0", instance=0)
2001 → brightness (u8, group="profile.0", instance=0)
2002 → name (bytes, group="profile.1", instance=1)
2003 → brightness (u8, group="profile.1", instance=1)
...
```

## Telemetry Zero-Overhead Design

For telemetry entities, the getter is a direct pointer cast:

```rust
// Generated getter (zero-cost)
fn get_cpu_core0_usage() -> EntityValue<'static> {
    let stats: &'static CpuStats = get_cpu_stats();
    // Direct borrow - no copy!
    EntityValue::F32(stats.core0_usage)
}
```

For settings, getters can clone since flash writes are already expensive.

## Protocol Flow

```
Host → HELLO_REQ
Device → HELLO_RESP {device_id, fw_version, schema_hash}

Host → GET_SCHEMA_REQ
Device → ENTITY_INFO {id=1, name="target_fps", ...}
Device → ENTITY_INFO {id=2, name="volume", ...}
Device → SCHEMA_DONE

Host → GET_REQ(id=1)
Device → GET_RESP(id=1, value=[60, 0])  // 60 fps

Host → SUB_REQ(id=1000, rate_hz=10)  // Subscribe to CPU stats
Device → EVENT(id=1000, value=[0.25, 0, 0, 0])  // 25% CPU
Device → EVENT(id=1000, value=[0.32, 0, 0, 0])  // 32% CPU
...
```

## Size Constraints

- Max frame size: 256 bytes
- Max entity name: 64 bytes
- Max group path: 128 bytes
- No heap allocations

## Compile-Time Schema Hash

Schema hash is computed from all entity descriptors:
```rust
const SCHEMA_HASH: u32 = hash_entities(&[
    GlobalSettings::entities(),
    Profile::entities(),
    CpuStats::entities(),
]);
```

Host caches schema by (device_id, fw_version, schema_hash).
