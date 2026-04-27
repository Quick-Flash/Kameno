# Groups and Querying - Protocol System

## Overview

The protocol system supports **grouping** and **querying** to work with settings, telemetry, and commands efficiently.

## Querying by Group

### Get All Settings in a Group

```rust
use supren_protocol::ProtocolSettings;

// Get only settings in a specific group
let io_settings = MySettings::settings_in_group("io");
for setting in io_settings {
    println!("{}: {}", setting.info().name, setting.info().id);
}
```

### Get Settings by Prefix (Nested Groups)

```rust
// Get all settings in "io" and its subgroups ("io.uart", "io.spi", etc.)
let all_io = MySettings::settings_with_prefix("io");
for setting in all_io {
    println!("{} in group {}", setting.info().name, setting.info().group);
}
```

### Get by ID

```rust
if let Some(setting) = MySettings::setting_by_id(42) {
    println!("Found: {}", setting.info().name);
}
```

### Get All Settings

```rust
// Get everything
let all = MySettings::settings();
println!("Total settings: {}", all.len());
```

## Group Structure

### How Groups Are Created

Groups are created from **nested structs**:

```rust
// Future: When nested struct traversal is implemented
#[derive(Protocol)]
struct RadioConfig {
    pub frequency: u32,  // Would be in group "radio"
    pub power: u8,       // Would be in group "radio"
}

#[derive(Protocol)]
struct GlobalSettings {
    pub version: u16,    // Group: "" (root level)
    pub volume: u8,      // Group: "" (root level)
    // pub radio: RadioConfig,  // Creates "radio" group
}
```

**Current Status**: The proc macro **detects** nested structs but doesn't yet **traverse** them.
The infrastructure is in place, but automatic nested struct expansion needs to be implemented.

## Profile Replication with Groups

### Current Behavior

```rust
#[derive(Protocol)]
#[protocol(replicate = 4)]
struct Profile {
    pub brightness: u8,
    pub contrast: u8,
}
```

This creates:
- Instance 0: `brightness` (ID 1), `contrast` (ID 2) — both in group ""
- Instance 1: `brightness` (ID 1001), `contrast` (ID 1002) — both in group ""
- Instance 2: `brightness` (ID 2001), `contrast` (ID 2002) — both in group ""
- Instance 3: `brightness` (ID 3001), `contrast` (ID 3002) — both in group ""

### Future: Nested Groups in Profiles

When nested struct traversal is implemented:

```rust
#[derive(Protocol)]
struct IOConfig {
    pub mode: u8,
    pub rate: u16,
}

#[derive(Protocol)]
#[protocol(replicate = 4)]
struct Profile {
    pub name: [u8; 16],
    pub io: IOConfig,  // Will create nested group
}
```

Would create:
- Instance 0:
  - `name` (ID 1) in group ""
  - `mode` (ID 2) in group "io"
  - `rate` (ID 3) in group "io"
- Instance 1:
  - `name` (ID 1001) in group ""
  - `mode` (ID 1002) in group "io"
  - `rate` (ID 1003) in group "io"
- etc.

### Multi-Level Nesting

**Design supports** (not yet implemented):

```rust
struct UARTConfig {
    pub baud: u32,      // Group: "io.uart"
}

struct IOConfig {
    pub uart: UARTConfig,  // Creates "io.uart" subgroup
}

struct GlobalSettings {
    pub io: IOConfig,   // Creates "io" group
}
```

Groups would be: `""`, `"io"`, `"io.uart"`

## Protocol Messages for Bulk Operations

### Proposed: GET_GROUP Request

```rust
// Request all settings in a group
Request::GetGroup { group: "io" }

// Device responds with multiple GET_RESP messages
Response::GetValue { id: 10, value: [...] }
Response::GetValue { id: 11, value: [...] }
Response::GroupDone
```

### Proposed: SET_GROUP Request

```rust
// Set multiple settings at once
Request::SetGroup {
    group: "io",
    values: [
        (id: 10, value: [0x05]),
        (id: 11, value: [0x42, 0x00]),
    ]
}

// Device responds with status
Response::SetGroupResp { success: 2, failed: 0 }
```

### Proposed: SUBSCRIBE_GROUP Request

```rust
// Subscribe to all telemetry in a group
Request::SubscribeGroup {
    group: "cpu",
    rate_hz: 10,
}

// Device streams all telemetry in that group
Event { id: 50, value: [...] }
Event { id: 51, value: [...] }
```

## Implementation Status

### ✅ Implemented
- Separate descriptor types (Settings/Telemetry/Commands)
- Query by ID (`setting_by_id`)
- Query by exact group (`settings_in_group`)
- Query by prefix (`settings_with_prefix`)
- Profile replication (multiple instances)
- Group string storage in EntityInfo

### 🚧 Partially Implemented
- Group detection (proc macro sees nested structs)
- Group path tracking (code exists but not used)

### ❌ Not Yet Implemented
- **Nested struct traversal** - Proc macro doesn't expand nested structs
- **Automatic group assignment** - Groups are always empty strings currently
- Bulk protocol messages (GET_GROUP, SET_GROUP, etc.)
- Type resolution for nested structs in proc macro

## Example Usage (Current)

```rust
use supren_protocol::{Protocol, ProtocolSettings};

#[derive(Protocol)]
#[protocol(kind = "setting")]
struct MySettings {
    pub enabled: bool,
    pub volume: u8,
    pub brightness: u16,
}

// Get all settings
let all = MySettings::settings();
println!("Total: {}", all.len());  // 3

// Get by ID
if let Some(s) = MySettings::setting_by_id(2) {
    println!("Setting 2: {}", s.info().name);  // "volume"
}

// Get by group (currently all in root)
let root = MySettings::settings_in_group("");
println!("Root settings: {}", root.count());  // 3
```

## Example Usage (Future - with nested struct support)

```rust
#[derive(Protocol)]
struct RadioConfig {
    pub frequency: u32,
    pub power: u8,
}

#[derive(Protocol)]
struct GlobalSettings {
    pub version: u16,
    pub radio: RadioConfig,  // Creates "radio" group
}

// Get only radio settings
let radio_settings = GlobalSettings::settings_in_group("radio");
for s in radio_settings {
    // s.info().group == "radio"
    // s.info().name == "frequency" or "power"
}

// Get everything (root + radio)
let all = GlobalSettings::settings();
// Returns: version (group ""), frequency (group "radio"), power (group "radio")
```

## Next Steps

To fully implement nested groups:

1. **Proc macro enhancement** - Actually traverse nested struct fields
2. **Type resolution** - Look up nested struct types and their fields
3. **Group path construction** - Build "parent.child" style group names
4. **Protocol messages** - Add bulk GET/SET/SUBSCRIBE by group
5. **Testing** - Comprehensive tests for multi-level nesting

## Design Benefits

- **Efficient bulk operations** - Get/set entire subsystems at once
- **Logical organization** - Settings grouped by purpose
- **Profile isolation** - Each profile can have its own "io", "display", etc.
- **Namespace safety** - No ID collisions between groups
- **Discovery** - Host can explore the hierarchy

---

**Bottom Line**: The infrastructure for groups is **ready**, but nested struct traversal in the proc macro needs to be implemented to make it fully functional.
