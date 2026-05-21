# Supren Protocol Integration Guide

This guide shows how to integrate your existing `GlobalSettings` and `Profile` structs with the supren-protocol system for USB/serial communication while maintaining your current storage system.

---

## Current System Overview

### Settings Storage
- **Serialization**: `serde` + `postcard` for flash storage
- **Cache**: Double-buffer atomic cache system
- **Storage**: Sequential storage on RP2350 flash
- **Structures**: `GlobalSettings` and `Profile` (64 profiles)

### What You Need
Add protocol support for **dynamic runtime access** via USB/serial while keeping your existing storage system unchanged.

---

## Integration Steps

### Step 1: Add Dependency

Add `supren-protocol` to `supren-core/Cargo.toml`:

```toml
[dependencies]
supren-protocol = { path = "../supren-protocol" }
# ... existing dependencies
```

### Step 2: Update GlobalSettings

Add `#[derive(Protocol)]` alongside existing derives:

```rust
use supren_protocol::Protocol;

#[derive(Serialize, Deserialize, Debug, Clone, MaxSize, Protocol)]
#[repr(C)]  // Required for protocol
#[protocol(kind = "setting")]
pub struct GlobalSettings {
    pub version: u16,
    
    #[protocol(min = 0, max = 63)]  // NUM_PROFILES - 1
    pub active_profile: u8,
    
    #[protocol(min = 0, max = 60)]  // Reasonable range
    pub auto_save_interval: u8,
    
    #[protocol(min = 10, max = 240)]
    pub target_fps: u16,
    
    #[protocol(min = 0, max = 100)]
    pub volume: u8,
    
    pub startup_time_ms: u16,
    pub animation_time_ms: u16,
    
    // Nested struct - protocol will create a "io_config" group
    pub io_config: RadioIOConfig,
}
```

**Changes:**
- ✅ Added `#[derive(Protocol)]`
- ✅ Added `#[repr(C)]` (required for predictable layout)
- ✅ Added `#[protocol(min, max)]` constraints for validation
- ✅ Nested `RadioIOConfig` will automatically create a group

### Step 3: Update Profile

```rust
#[derive(Serialize, Deserialize, Debug, Clone, MaxSize, PartialEq, Protocol)]
#[repr(C)]
#[protocol(kind = "setting")]
pub struct Profile {
    pub name: [u8; 16],  // Protocol will recognize as Bytes type
    pub counter: u32,
    
    #[protocol(min = 0, max = 255)]
    pub brightness: u8,
    
    #[protocol(min = 0, max = 255)]
    pub contrast: u8,
    
    #[protocol(min = 0.0, max = 5.0)]
    pub gamma: f32,
    
    pub pixel_clock: u32,
}
```

**Changes:**
- ✅ Added `#[derive(Protocol)]`
- ✅ Added `#[repr(C)]`
- ✅ Added constraints for brightness, contrast, gamma
- ✅ `name: [u8; 16]` automatically recognized as `DataType::Bytes`

### Step 4: Update Nested Structs (RadioIOConfig, etc.)

Each nested struct needs `Protocol` derive:

```rust
#[derive(Serialize, Deserialize, MaxSize, Copy, Clone, Debug, Protocol)]
#[repr(C)]
#[protocol(kind = "setting")]
pub struct RadioIOConfig {
    pub ui: UIButtonsConfig,
    pub encoder: EncoderConfig,
    pub trims: TrimButtonsConfig,
    pub switches: SwitchesConfig,
}

#[derive(Serialize, Deserialize, MaxSize, Copy, Clone, Debug, Protocol)]
#[repr(C)]
#[protocol(kind = "setting")]
pub struct UIButtonsConfig {
    pub left: InputConfig,
    pub up: InputConfig,
    pub right: InputConfig,
    pub down: InputConfig,
    pub center: InputConfig,
}

#[derive(Serialize, Deserialize, MaxSize, Copy, Clone, Debug, Protocol)]
#[repr(C)]
#[protocol(kind = "setting")]
pub struct InputConfig {
    pub pin: u8,
    
    #[protocol(enum_type = "Active")]
    pub active: u8,  // Was: Active enum
}

// Continue for all nested structs...
```

**Important Notes:**
- Each struct must have `#[repr(C)]` and `#[derive(Protocol)]`
- Enums need to be converted to `u8` with `#[protocol(enum_type = "EnumName")]`
- Arrays like `[TwoPosSwitchConfig; 4]` need `#[protocol(replicated = 4)]`

### Step 5: Handle Enums

Protocol doesn't support Rust enums directly. Convert to `u8`:

```rust
// Keep the enum for internal use
#[repr(u8)]
#[derive(Serialize, Deserialize, Copy, Clone, Debug, PartialEq)]
pub enum Active {
    Low = 0,
    High = 1,
}

// In structs that use it, store as u8 with annotation:
#[protocol(enum_type = "Active", min = 0, max = 1)]
pub active: u8,
```

Then add conversion helpers:

```rust
impl InputConfig {
    pub fn active_enum(&self) -> Active {
        match self.active {
            0 => Active::Low,
            1 => Active::High,
            _ => Active::Low,
        }
    }
    
    pub fn set_active(&mut self, value: Active) {
        self.active = value as u8;
    }
}
```

---

## Protocol API Usage

### Discovery (USB Host)

```rust
use supren_protocol::ProtocolSettings;

// Get all descriptors
let global_descriptors = GlobalSettings::settings();
let global_groups = GlobalSettings::groups();

let profile_descriptors = Profile::settings();
let profile_groups = Profile::groups();

// Discovery message would include:
// - GlobalSettings fields: version, active_profile, auto_save_interval, target_fps, volume, ...
// - Profile fields: name, counter, brightness, contrast, gamma, pixel_clock
// - Nested groups: io_config, io_config.ui, io_config.encoder, etc.
```

### Get Setting (via Protocol)

```rust
use supren_protocol::entity::get_setting;
use crate::storage::get_cached_global_settings;

// Get current volume from cache
let settings = get_cached_global_settings();
let descriptors = GlobalSettings::settings();
let groups = GlobalSettings::groups();

// Find the volume descriptor
let volume_desc = descriptors.iter()
    .find(|d| d.name() == "volume")
    .unwrap();

let volume: u8 = unsafe {
    get_setting(
        settings as *const _ as *const u8,
        volume_desc,
        groups,
        None,  // Not instanced
    )
};

// Send volume value over USB
```

### Set Setting (via Protocol)

```rust
use supren_protocol::entity::set_setting;
use crate::storage::update_and_store_global_settings;

// Receive SET command from USB: set volume to 75
let new_volume: u8 = 75;

// Update via storage system (validates + saves to flash + updates cache)
update_and_store_global_settings(|settings| {
    let descriptors = GlobalSettings::settings();
    let groups = GlobalSettings::groups();
    let validators = GlobalSettings::validators();
    
    let volume_desc = descriptors.iter()
        .find(|d| d.name() == "volume")
        .unwrap();
    
    // Protocol validates constraints (0-100)
    if let Ok(()) = unsafe {
        set_setting(
            settings as *mut _ as *mut u8,
            volume_desc,
            groups,
            validators,
            None,
            new_volume,
        )
    } {
        // Value was validated and set
        // Storage system will handle flash write + cache update
    }
}).await?;
```

### Profile Access (Instanced)

For profile arrays, you'd typically want:

```rust
// Wrapper struct with instanced profiles
#[derive(Protocol)]
#[repr(C)]
#[protocol(kind = "setting")]
pub struct ProfileBank {
    #[protocol(replicated = 64)]  // NUM_PROFILES
    pub profiles: [Profile; 64],
}
```

But since you're loading profiles individually from flash, you might instead:

1. **Option A**: Expose only the active profile via protocol
2. **Option B**: Create a virtual array that loads on-demand
3. **Option C**: Keep profiles in protocol discovery but handle get/set specially

---

## Integration Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                      USB/Serial Host                         │
│  (Discovery, Get, Set commands via supren-protocol)          │
└────────────────────────┬────────────────────────────────────┘
                         │
                         ▼
┌─────────────────────────────────────────────────────────────┐
│              Protocol Handler Task (NEW)                     │
│  - Receives USB messages                                     │
│  - Uses GlobalSettings::settings() / Profile::settings()     │
│  - Calls get_setting() / set_setting() for field access     │
│  - Integrates with storage API for persistence              │
└────────────────────────┬────────────────────────────────────┘
                         │
                         ▼
┌─────────────────────────────────────────────────────────────┐
│                   Storage System (EXISTING)                  │
│  - update_and_store_global_settings()                        │
│  - update_and_store_active_profile()                         │
│  - Double-buffer cache                                       │
│  - Flash persistence via postcard                            │
└─────────────────────────────────────────────────────────────┘
```

---

## Example Protocol Handler Task

```rust
#[embassy_executor::task]
pub async fn protocol_handler_task() {
    loop {
        // Receive message from USB
        let message = usb_receive().await;
        
        match message {
            Message::GetSchema => {
                // Send discovery info
                let descriptors = GlobalSettings::settings();
                for desc in descriptors {
                    usb_send_descriptor(desc).await;
                }
            }
            
            Message::Get { id } => {
                // Get field value by ID
                let settings = get_cached_global_settings();
                let value = protocol_get_by_id(settings, id);
                usb_send_value(id, value).await;
            }
            
            Message::Set { id, value } => {
                // Set field value by ID
                let result = update_and_store_global_settings(|settings| {
                    protocol_set_by_id(settings, id, value);
                }).await;
                
                usb_send_result(result).await;
            }
        }
    }
}
```

---

## Benefits of This Integration

### ✅ What You Get
1. **Dynamic runtime access** to all settings via USB/serial
2. **Type-safe validation** (min/max constraints enforced by protocol)
3. **Discovery protocol** - host can query all available settings
4. **Efficient encoding** - binary protocol, not JSON
5. **Backward compatible** - storage system unchanged

### ✅ What Stays the Same
1. **Flash storage** - still uses postcard + sequential_storage
2. **Cache system** - double-buffer cache unchanged
3. **Internal access** - `get_cached_global_settings()` still works
4. **Validation** - existing `validate()` methods still work

### ✅ No Breaking Changes
- Serde derives still present (for storage)
- Protocol derives are additive (don't break existing code)
- Both systems coexist peacefully

---

## Struct Size Limits

Protocol has a **255-byte offset limit** (u8). Check your struct sizes:

```rust
// Add to build.rs or a test:
const _: () = assert!(
    core::mem::size_of::<GlobalSettings>() <= 255,
    "GlobalSettings too large for protocol"
);

const _: () = assert!(
    core::mem::size_of::<Profile>() <= 255,
    "Profile too large for protocol"
);
```

If structs exceed 255 bytes, you'll need to split them into smaller sub-structs.

---

## Testing Integration

```rust
#[test]
fn test_protocol_generation() {
    use supren_protocol::ProtocolSettings;
    
    let descriptors = GlobalSettings::settings();
    let groups = GlobalSettings::groups();
    
    // Should have descriptors for all fields
    assert!(descriptors.len() > 0);
    
    // Root group should exist
    assert!(groups.iter().any(|g| g.name == ""));
    
    // io_config group should exist
    assert!(groups.iter().any(|g| g.name == "io_config"));
}

#[test]
fn test_protocol_get_set() {
    use supren_protocol::entity::{get_setting, set_setting};
    
    let mut settings = GlobalSettings::default();
    let descriptors = GlobalSettings::settings();
    let groups = GlobalSettings::groups();
    let validators = GlobalSettings::validators();
    
    // Find volume descriptor
    let volume_desc = descriptors.iter()
        .find(|d| d.name() == "volume")
        .unwrap();
    
    // Set volume to 75
    unsafe {
        set_setting(
            &mut settings as *mut _ as *mut u8,
            volume_desc,
            groups,
            validators,
            None,
            75u8,
        ).unwrap();
    }
    
    assert_eq!(settings.volume, 75);
    
    // Get volume back
    let volume: u8 = unsafe {
        get_setting(
            &settings as *const _ as *const u8,
            volume_desc,
            groups,
            None,
        )
    };
    
    assert_eq!(volume, 75);
}
```

---

## Summary: What Needs to Change

### Minimal Changes Required

1. **Add dependency**: `supren-protocol = { path = "../supren-protocol" }` to `supren-core/Cargo.toml`

2. **Add derives to structs**:
   - `#[derive(Protocol)]` to `GlobalSettings`, `Profile`, and all nested structs
   - `#[repr(C)]` to each struct

3. **Add protocol attributes**:
   - `#[protocol(min = X, max = Y)]` for fields with constraints
   - `#[protocol(enum_type = "Name")]` for enum fields (convert to u8)
   - `#[protocol(replicated = N)]` for arrays

4. **Create protocol handler task** to handle USB messages

5. **Test** that struct sizes are ≤255 bytes

### Storage System: No Changes
- Keep all existing serde derives
- Keep postcard serialization
- Keep double-buffer cache
- Keep flash storage API

---

## Next Steps

Would you like me to:
1. **Show the exact edits** to `settings.rs` with protocol derives added?
2. **Create a protocol handler task** template?
3. **Add protocol support to your nested IO config structs**?
4. **Show how to handle the profile array** (64 profiles)?
