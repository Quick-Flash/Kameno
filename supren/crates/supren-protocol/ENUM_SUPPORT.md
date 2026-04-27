# Enum Support - Complete! ✅

## Overview

The protocol system now **fully supports enums** with automatic variant name extraction!

## How It Works

### Step 1: Derive Protocol on Your Enum

```rust
use supren_protocol::{Protocol, ProtocolEnum};

#[derive(Protocol)]
#[repr(u8)]  // Required! Must have integer representation
enum OutputMode {
    Off = 0,
    Dim = 1,
    Bright = 2,
    Pulse = 3,
}
```

**What this generates:**
- A `PROTOCOL_VARIANTS` const array
- Implementation of `ProtocolEnum` trait
- Automatic extraction of variant names and values

### Step 2: Use Enum in Your Settings

```rust
#[derive(Protocol)]
#[protocol(kind = "setting")]
struct DeviceSettings {
    #[protocol(enum_type = "OutputMode")]
    pub mode: u8,  // Stored as u8, but exposed as enum in protocol
    
    pub brightness: u8,
}
```

**What this generates:**
```rust
SettingDescriptor::Enum {
    info: EntityInfo { id: 1, name: "mode", ... },
    variants: &OutputMode::PROTOCOL_VARIANTS,  // Reference to enum's variants
    default: 0,
    getter: ...,
    setter: ...,
}
```

## Features

### ✅ Automatic Variant Detection
Enum values are **automatically extracted**:

```rust
#[derive(Protocol)]
#[repr(u8)]
enum Status {
    Idle = 0,      // Automatically becomes variant { value: 0, name: "Idle" }
    Running = 1,   // Automatically becomes variant { value: 1, name: "Running" }
    Error = 99,    // Automatically becomes variant { value: 99, name: "Error" }
}

// Access variants
let variants = Status::variants();
assert_eq!(variants[0].name, "Idle");
assert_eq!(variants[0].value, 0);
```

### ✅ Hidden Variants
Exclude debug/internal variants from the protocol:

```rust
#[derive(Protocol)]
#[repr(u8)]
enum Mode {
    Normal = 0,
    Advanced = 1,
    
    #[protocol(hidden)]  // Won't appear in protocol
    Debug = 255,
}

let variants = Mode::variants();
assert_eq!(variants.len(), 2);  // Only Normal and Advanced
```

### ✅ Explicit Discriminants
Both explicit and implicit values work:

```rust
#[derive(Protocol)]
#[repr(u8)]
enum Priority {
    Low = 1,
    Medium = 5,
    High = 10,
    Critical = 100,
}

#[derive(Protocol)]
#[repr(u8)]
enum SimpleEnum {
    First,    // 0
    Second,   // 1
    Third,    // 2
}
```

### ✅ Multiple Enums in One Struct
Use as many enums as you need:

```rust
#[derive(Protocol)]
#[repr(u8)]
enum OutputMode { Off = 0, Dim = 1, Bright = 2 }

#[derive(Protocol)]
#[repr(u8)]
enum InputSource { USB = 0, BLE = 1, UART = 2 }

#[derive(Protocol)]
struct Settings {
    #[protocol(enum_type = "OutputMode")]
    pub display: u8,
    
    #[protocol(enum_type = "InputSource")]
    pub source: u8,
    
    pub volume: u8,  // Regular u8
}
```

## Protocol Wire Format

### Enum Descriptor
When host requests schema, enum settings include the full variant list:

```
ENTITY_INFO {
    id: 1,
    type: Enum,
    name: "mode",
    variants: [
        { value: 0, name: "Off" },
        { value: 1, name: "Dim" },
        { value: 2, name: "Bright" },
        { value: 3, name: "Pulse" },
    ]
}
```

### Setting/Getting Values
Values are transmitted as simple bytes (u8):

```
SET_REQ(id=1, value=[2])   // Set mode to Bright (value 2)
GET_RESP(id=1, value=[2])  // Current mode is Bright
```

The host uses the variant list to map values to names for the UI.

## Complete Example

```rust
use supren_protocol::{Protocol, ProtocolEnum, ProtocolSettings};

// Define your enums
#[derive(Protocol, Clone, Copy, PartialEq)]
#[repr(u8)]
enum PowerMode {
    Off = 0,
    Eco = 1,
    Normal = 2,
    Performance = 3,
}

#[derive(Protocol, Clone, Copy, PartialEq)]
#[repr(u8)]
enum DisplayTheme {
    Dark = 0,
    Light = 1,
    Auto = 2,
}

// Use in settings
#[derive(Protocol)]
#[protocol(kind = "setting")]
struct SystemSettings {
    #[protocol(enum_type = "PowerMode")]
    pub power_mode: u8,
    
    #[protocol(enum_type = "DisplayTheme")]
    pub theme: u8,
    
    #[protocol(min = 0, max = 100)]
    pub brightness: u8,
    
    pub auto_save: bool,
}

// In your code, convert between enum and u8
impl SystemSettings {
    pub fn get_power_mode(&self) -> Option<PowerMode> {
        match self.power_mode {
            0 => Some(PowerMode::Off),
            1 => Some(PowerMode::Eco),
            2 => Some(PowerMode::Normal),
            3 => Some(PowerMode::Performance),
            _ => None,
        }
    }
    
    pub fn set_power_mode(&mut self, mode: PowerMode) {
        self.power_mode = mode as u8;
    }
}

// Access protocol information
fn main() {
    // Get all settings
    let settings = SystemSettings::settings();
    
    // Check the enum descriptor
    if let SettingDescriptor::Enum { info, variants, .. } = &settings[0] {
        println!("Power mode options:");
        for variant in *variants {
            println!("  {} = {}", variant.name, variant.value);
        }
    }
    
    // Get enum variants directly
    let modes = PowerMode::variants();
    println!("Available power modes: {}", modes.len());
}
```

## Benefits

✅ **Type-safe in your code** - Use real Rust enums  
✅ **Automatic schema** - Variant names extracted automatically  
✅ **No manual maintenance** - Add/remove variants, it just works  
✅ **Network efficient** - Only u8 transmitted over wire  
✅ **UI friendly** - Host gets human-readable names for dropdowns  
✅ **Validation ready** - Setter can validate against variant list  

## Storage Format

**Important**: The enum is stored as a simple u8 in your struct:

```rust
struct Settings {
    pub mode: u8,  // Just a u8, no extra data
}

// Serialized size = 1 byte
// No overhead from protocol metadata
```

The variant information lives **only in the protocol descriptors** (in flash), not in your data.

## Comparison with Other Approaches

| Approach | Type Safety | Auto Schema | Network Overhead | Maintenance |
|----------|-------------|-------------|------------------|-------------|
| **Protocol Enum** | ✅ Yes | ✅ Automatic | ✅ 1 byte | ✅ Zero |
| Manual `u8` with comments | ❌ No | ❌ Manual docs | ✅ 1 byte | ❌ High |
| String enum | ❌ No | ⚠️ Manual | ❌ N bytes | ❌ High |
| Separate variant list | ⚠️ Partial | ⚠️ Separate | ✅ 1 byte | ⚠️ Medium |

## Limitations

- Enum must be `#[repr(u8)]` or similar integer type
- Only C-style enums supported (no tuple/struct variants)
- Discriminant values must fit in u8 (0-255)
- Enum type name must be specified with `#[protocol(enum_type = "TypeName")]`

Future: Automatic enum detection without manual annotation (needs type resolution in proc macro).

---

## Summary

✅ **Enum support is COMPLETE**!  
✅ Variant names are **automatically extracted**!  
✅ Use `#[derive(Protocol)]` on enums, then `#[protocol(enum_type = "...")]` on fields!  
✅ Works with profile replication, nested groups, telemetry, everything!
