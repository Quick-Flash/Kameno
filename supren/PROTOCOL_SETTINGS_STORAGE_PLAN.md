# Protocol-Settings-Storage Integration Plan

## Current State Analysis

### What Works
- ✅ Protocol system generates compact descriptors for USB/serial communication
- ✅ Storage uses key-value flash with wear leveling (sequential-storage)
- ✅ Cache system keeps active settings in RAM with lock-free reads
- ✅ Separate storage keys for GlobalSettings (key 1) and Profiles (keys 2-65)

### What's Problematic
- ❌ Manual `StorageEntity` trait implementations (should be auto-generated)
- ❌ Constraint duplication (attributes + const_default() + validate())
- ❌ Three separate concepts that should be unified
- ❌ Protocol attributes verbose and error-prone
- ❌ No clear single source of truth for defaults/min/max

### Three Systems That Need Unification

**1. Protocol System (supren-protocol)**
- Generates compile-time descriptors for field introspection
- Provides USB/serial communication protocol
- Needs: storage keys, defaults, constraints

**2. Settings System (supren-core/settings.rs)**
- Defines GlobalSettings and Profile structs
- Provides const_default() and validate()
- Needs: to expose via protocol, store in flash

**3. Storage System (supren/storage.rs)**
- Flash persistence with wear leveling
- Cache management for fast access
- Needs: automatic key assignment, protocol integration

---

## Design Goals

### 1. Single Source of Truth
All settings metadata (defaults, min, max, storage keys) defined **once** in one place.
All settings are stored in a seperate location in persistent flash.

### 2. Automatic Code Generation
- StorageEntity trait implementations auto-generated from protocol attributes
- Protocol descriptors auto-generated from constraint definitions
- Cache management code auto-generated for instanced types

### 3. Type-Safe API
```rust
// MCU code (only current profile in RAM)
// needs to be automatically set and created
// profiles should live inside of the global settings
let settings = get_cached_global_settings();
let profile = get_cached_active_profile();

// Change active profile (explicit, safe)
set_active_profile(5).await?;

// Protocol/USB code (can access any instance)
protocol.set_field::<Profile>(Some(5), "brightness", 200)?;
```

### 4. Intuitive Constraint Definition
If all settings are not fully defined the code will fail to compile.
```rust
#[protocol_defaults]
struct GlobalSettings {
    version: readOnly!(u16, 1),
    active_profile: constraint!(u8, 0, 0, 63),
    target_fps: constraint!(u8, 60, 10, 60),
    volume: constraint!(u8, 25, 0, 100),
    startup_time: constraint!(u16, 3000, 0, 10000),
    animation_time: constraint!(u16, 2000, 0, 5000),
    io_config: RadioIOConfig {
        UIButtonsConfig {
            left: InputConfig {
                pin: constraint!(u8, 0, 0, 31),
                active: enumDefault!(Active, Active::Low),
            },
            up: InputConfig {
                pin: constraint!(u8, 1, 0, 31),
                active: enumDefault!(Active, Active::Low),
            },
            right: InputConfig {
                pin: constraint!(u8, 2, 0, 31),
                active: enumDefault!(Active, Active::Low),
            },
            down: InputConfig {
                pin: constraint!(u8, 3, 0, 31),
                active: enumDefault!(Active, Active::Low),
            },
            center: InputConfig {
                pin: constraint!(u8, 4, 0, 31),
                active: enumDefault!(Active, Active::Low),
            },
        },
        EncoderConfig {
            a: InputConfig {
                pin: constraint!(u8, 5, 0, 31),
                active: enumDefault!(Active, Active::Low),
            },
            b: InputConfig {
                pin: constraint!(u8, 6, 0, 31),
                active: enumDefault!(Active, Active::Low),
            },
        },
        TrimButtonsConfig {
            roll_up: InputConfig {
                pin: constraint!(u8, 7, 0, 31),
                active: enumDefault!(Active, Active::Low),
            },
            roll_down: InputConfig {
                pin: constraint!(u8, 8, 0, 31),
                active: enumDefault!(Active, Active::Low),
            },
            pitch_up: InputConfig {
                pin: constraint!(u8, 9, 0, 31),
                active: enumDefault!(Active, Active::Low),
            },
            pitch_down: InputConfig {
                pin: constraint!(u8, 10, 0, 31),
                active: enumDefault!(Active, Active::Low),
            },
            yaw_up: InputConfig {
                pin: constraint!(u8, 11, 0, 31),
                active: enumDefault!(Active, Active::Low),
            },
            yaw_down: InputConfig {
                pin: constraint!(u8, 12, 0, 31),
                active: enumDefault!(Active, Active::Low),
            },
            throttle_up: InputConfig {
                pin: constraint!(u8, 13, 0, 31),
                active: enumDefault!(Active, Active::Low),
            },
            throttle_down: InputConfig {
                pin: constraint!(u8, 14, 0, 31),
                active: enumDefault!(Active, Active::Low),
            },
        },
        SwitchesConfig {
            two_pos: [
                TwoPosSwitchConfig {
                    pin: InputConfig {
                        pin: constraint!(u8, 15, 0, 31),
                        active: enumDefault!(Active, Active::Low),
                    },
                },
                TwoPosSwitchConfig {
                    pin: InputConfig {
                        pin: constraint!(u8, 16, 0, 31),
                        active: enumDefault!(Active, Active::Low),
                    },
                },
                TwoPosSwitchConfig {
                    pin: InputConfig {
                        pin: constraint!(u8, 17, 0, 31),
                        active: enumDefault!(Active, Active::Low),
                    },
                },
                TwoPosSwitchConfig {
                    pin: InputConfig {
                        pin: constraint!(u8, 18, 0, 31),
                        active: enumDefault!(Active, Active::Low),
                    },
                },
            ],
            three_pos: [
                ThreePosSwitchConfig {
                    high: InputConfig {
                        pin: constraint!(u8, 19, 0, 31),
                        active: enumDefault!(Active, Active::Low),
                    },
                    low: InputConfig {
                        pin: constraint!(u8, 20, 0, 31),
                        active: enumDefault!(Active, Active::Low),
                    },
                },
                ThreePosSwitchConfig {
                    high: InputConfig {
                        pin: constraint!(u8, 21, 0, 31),
                        active: enumDefault!(Active, Active::Low),
                    },
                    low: InputConfig {
                        pin: constraint!(u8, 22, 0, 31),
                        active: enumDefault!(Active, Active::Low),
                    },
                },
                ThreePosSwitchConfig {
                    high: InputConfig {
                        pin: constraint!(u8, 23, 0, 31),
                        active: enumDefault!(Active, Active::Low),
                    },
                    low: InputConfig {
                        pin: constraint!(u8, 24, 0, 31),
                        active: enumDefault!(Active, Active::Low),
                    },
                },
                ThreePosSwitchConfig {
                    high: InputConfig {
                        pin: constraint!(u8, 25, 0, 31),
                        active: enumDefault!(Active, Active::Low),
                    },
                    low: InputConfig {
                        pin: constraint!(u8, 26, 0, 31),
                        active: enumDefault!(Active, Active::Low),
                    },
                },
            ],
        },
    },
}

#[protocol_defaults]
struct Profile {
    name: textDefault!([u8; 16], ""),
    counter: constraint!(u32, 0, 0, 4294967295),
    brightness: constraint!(u8, 128, 0, 255),
    contrast: constraint!(u8, 128, 0, 255),
    gamma: constraint!(f32, 2.2, 0.5, 5.0),
    pixel_clock: constraint!(u32, 25000000, 0, 100000000),
}

#[protocol_settings]
struct Settings {
    #[protocol(instances = 1)]
    global: GlobalSettings,
    #[protocol(instances = NUM_PROFILES)]
    profiles: Profile,
}
```

### 5. Minimal Code Size
- Constraint metadata in descriptors, not duplicated strings
- Zero-cost abstractions for storage access
- Compile-time validation where possible

---

**Auto-Generated:**
Storage keys, instance, and instance count are all magically handled under the hood at compile time.
Storage just works.

### Layer 2: Storage Backend (How)

```rust
// In supren/src/storage.rs

// Flash storage with automatic key management
pub async fn load_entity<T: StorageEntity>() -> Option<T>
where T: for<'de> Deserialize<'de> 
{
    let key = entity_key::<T>(None);
    load_value(key).await
}

pub async fn load_entity_instance<T: StorageEntity>(instance: usize) -> Option<T>
where T: for<'de> Deserialize<'de>
{
    let key = entity_key::<T>(Some(instance));
    load_value(key).await
}

pub async fn store_entity<T: StorageEntity>(entity: &T) -> StorageResult<()>
where T: Serialize
{
    let key = entity_key::<T>(None);
    store_value(key, entity).await
}

pub async fn store_entity_instance<T: StorageEntity>(instance: usize, entity: &T) -> StorageResult<()>
where T: Serialize
{
    let key = entity_key::<T>(Some(instance));
    store_value(key, entity).await
}
```

### Layer 3: Cache Management (Fast Access)
Cache structures are automatically generated, one for each struct with `#[protocol(...)]` inside of the `#[protocol_settings]` struct.
```rust
// Current cache structure (good, keep it)
pub struct AppCache {
    pub global_settings: GlobalSettings,
    pub active_profile: Profile,  // Only ONE profile in RAM
}

// High-level API (current, keep it)
pub fn get_cached_global_settings() -> &'static GlobalSettings;
pub fn get_cached_active_profile() -> &'static Profile;
pub async fn set_active_profile(new_index: u8) -> StorageResult<()>;
pub async fn update_and_store_active_profile<F>(updater: F) -> StorageResult<()>;
pub async fn store_global_settings(settings: &GlobalSettings) -> StorageResult<()>;
```

### Layer 4: Protocol Communication (External Access)

```rust
// USB/Serial protocol can access any profile directly
// This bypasses the cache for host-side tools

// Get field from any profile instance
protocol.get_field::<Profile>(Some(5), "brightness")?;

// Set field in any profile instance (writes to flash)
protocol.set_field::<Profile>(Some(5), "brightness", 200)?;

// Get global setting
protocol.get_field::<GlobalSettings>(None, "volume")?;
```

---

