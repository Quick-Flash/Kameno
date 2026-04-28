# Protocol Integration Issues & Solutions

## Current State Analysis

### What Works ✅
1. **Core protocol types** - Messages, frames, COBS encoding
2. **Bulk operations** - Chunked value transfer
3. **ProtocolType trait** - Clean abstraction for integration
4. **Proc macro skeleton** - Generates descriptors with real getters/setters

### Critical Missing Pieces ❌

---

## Issue 1: Profile Replication Not Implemented in Proc Macro

### Problem
Created `replicated.rs` with template system, but **proc macro doesn't generate replicated templates yet**.

Current proc macro for `#[protocol(replicate = 64)]`:
```rust
// Generates 64 SEPARATE full descriptors (wasteful)
for instance in 0..replicate {
    let mut builder = EntityBuilder::new(base_id + (instance * 1000));
    // ... creates full descriptor for each instance
}
```

### Solution Needed
Proc macro should detect `replicate > 1` and generate:

```rust
// ONE template descriptor
static BRIGHTNESS_TEMPLATE: SettingDescriptor = SettingDescriptor::U8 {
    min: Some(0),
    max: Some(100),
    default: 50,
    getter: |instance| { get_profile(instance).brightness },
    setter: |instance, value| { update_profile(instance, |p| p.brightness = value) },
};

// Metadata for iteration
static BRIGHTNESS_INFO: ReplicatedSettingTemplate = ReplicatedSettingTemplate {
    base_id: 1,
    name: "brightness",
    instance_count: 64,
    descriptor_template: &BRIGHTNESS_TEMPLATE,
};

// Trait impl returns iterator
impl ProtocolSettings for Profile {
    fn settings() -> &'static [SettingDescriptor] {
        // Return on-the-fly generated descriptors
    }
}
```

**Flash savings:** 64 instances × 5 fields = **14 KB → 350 bytes**

---

## Issue 2: Getter/Setter Closures Can't Access Instance

### Problem
Current generated getters/setters:

```rust
getter: || { protocol_ref!(Profile).brightness }
//          ^^^^^^^^^^^^^^^^^^^^^^^^ 
//          Which profile instance???
```

For replicated settings, we need **instance-aware functions**.

### Solution
Change descriptor signature to include instance parameter:

```rust
// Current (wrong for replicated)
pub getter: fn() -> T,
pub setter: fn(T) -> Result<(), ()>,

// Should be (for replicated)
pub getter: fn(instance: u16) -> T,
pub setter: fn(instance: u16, T) -> Result<(), ()>,
```

But this breaks non-replicated settings! Need **two different descriptor types**:

**Option A: Separate descriptor enums**
```rust
enum SettingDescriptor {
    // ... existing variants for non-replicated
}

enum ReplicatedSettingDescriptor {
    U8 {
        info: ReplicatedInfo,
        min: Option<u8>,
        max: Option<u8>,
        default: u8,
        getter: fn(u16) -> u8,
        setter: fn(u16, u8) -> Result<(), ()>,
        instance_count: u16,
    },
    // ...
}
```

**Option B: Optional instance parameter** (cleaner)
```rust
pub getter: fn(Option<u16>) -> T,
pub setter: fn(Option<u16>, T) -> Result<(), ()>,

// Non-replicated: pass None
getter(None)

// Replicated: pass Some(instance_id)
getter(Some(3))
```

**Recommendation: Option B** - Single descriptor type, simpler API.

---

## Issue 3: Storage Integration - Can't Access Cached Settings

### Problem
Storage uses **double-buffered cache with atomic pointer**:

```rust
static mut CACHE_BUFFER_A: AppCache = ...;
static mut CACHE_BUFFER_B: AppCache = ...;
pub static ACTIVE_CACHE_PTR: AtomicUsize = ...;

pub fn get_cached_app_cache() -> &'static AppCache {
    let ptr = ACTIVE_CACHE_PTR.load(Ordering::Acquire);
    unsafe { &*(ptr as *const AppCache) }
}
```

But `ProtocolType::protocol_ref()` is defined in **supren-protocol crate** which can't directly call `get_cached_app_cache()` from **supren binary crate**.

### Solution
**Application implements `ProtocolType`** in the binary crate:

```rust
// In supren/src/protocol_integration.rs

use supren_protocol::protocol_type::ProtocolType;
use supren_core::settings::{GlobalSettings, Profile};
use crate::storage::{get_cached_app_cache, store_global_settings, store_profile};

impl ProtocolType for GlobalSettings {
    fn protocol_ref() -> &'static Self {
        &get_cached_app_cache().global_settings
    }
    
    fn protocol_update<F>(f: F) -> Result<(), ()>
    where
        F: FnOnce(&mut Self)
    {
        let mut settings = get_cached_app_cache().global_settings.clone();
        f(&mut settings);
        
        // Validate
        let settings = settings.validate();
        
        // Store to flash (async, but return immediately)
        spawn_storage_task(async move {
            store_global_settings(&settings).await.ok();
        });
        
        Ok(())
    }
}

// Replicated settings implementation
impl ReplicatedStorage<Profile> for Profile {
    fn get_instance(instance: u16) -> Option<&'static Self> {
        if instance == 0 {
            // Active profile is cached
            Some(&get_cached_app_cache().active_profile)
        } else {
            // Others must be loaded from flash (not ideal for getters!)
            None
        }
    }
    
    fn update_instance<F>(instance: u16, f: F) -> Result<(), ()>
    where
        F: FnOnce(&mut Self)
    {
        // Load from flash, update, store back
        spawn_storage_task(async move {
            if let Some(mut profile) = load_profile(instance as usize).await {
                f(&mut profile);
                store_profile(instance as usize, &profile).await.ok();
            }
        });
        Ok(())
    }
}
```

**Issue:** Only active profile is cached! Other profiles require **async flash reads** which doesn't work in synchronous getters.

---

## Issue 4: Profile Cache is Only Active Profile

### Problem
```rust
pub struct AppCache {
    pub global_settings: GlobalSettings,
    pub active_profile: Profile,  // Only ONE profile!
}
```

Protocol getters are synchronous:
```rust
getter: fn() -> u8
```

But reading non-active profiles requires:
```rust
async fn load_profile(index: usize) -> Option<Profile>
```

**This is fundamentally incompatible!**

### Solutions

**Option A: Cache All Profiles** (RAM expensive)
```rust
pub struct AppCache {
    pub global_settings: GlobalSettings,
    pub profiles: [Profile; 64],  // ~6-8 KB RAM!
}
```
❌ **Too much RAM for embedded**

**Option B: Lazy Loading with Static Buffer** (complex)
```rust
static PROFILE_CACHE: Mutex<[Option<Profile>; 64]> = ...;
// Populate on-demand, evict LRU
```
❌ **Complex, async in getter, potential deadlocks**

**Option C: Two-Tier Protocol Exposure** (pragmatic) ✅
```rust
// Only expose ACTIVE profile via protocol
#[derive(Protocol)]
#[protocol(kind = "setting")]
pub struct ActiveProfile {
    pub brightness: u8,
    pub contrast: u8,
    // ... fields from Profile
}

impl ProtocolType for ActiveProfile {
    fn protocol_ref() -> &'static Self {
        // Cast cached active_profile to ActiveProfile
        // (Same memory layout)
        unsafe { core::mem::transmute(&get_cached_app_cache().active_profile) }
    }
    
    fn protocol_update<F>(f: F) -> Result<(), ()> {
        // Update active profile only
    }
}

// Profile switching via command
#[derive(Protocol)]
#[protocol(kind = "input")]
pub enum ProfileCommands {
    SwitchProfile { index: u8 },
    CopyProfile { from: u8, to: u8 },
}
```

**Recommendation: Option C** - Only protocol-expose the active profile, switch via command.

---

## Issue 5: Nested Struct Traversal Not Implemented

### Problem
```rust
pub struct GlobalSettings {
    pub target_fps: u16,
    pub io_config: RadioIOConfig,  // Nested!
}
```

Current proc macro detects nested structs but **doesn't expand them**.

### Solution
Proc macro needs to recursively generate descriptors for nested structs:

```rust
// Generated descriptors should include:
SettingDescriptor::U16 {
    info: EntityInfo {
        id: 1,
        name: "target_fps",
        group: "",
    },
    // ...
},
SettingDescriptor::U8 {
    info: EntityInfo {
        id: 2,
        name: "ui_left_pin",
        group: "io_config.ui_buttons",
    },
    getter: || { protocol_ref!(GlobalSettings).io_config.ui_buttons.left.pin },
    setter: |v| { protocol_update!(GlobalSettings, |s| s.io_config.ui_buttons.left.pin = v) },
    // ...
},
```

**Grouping:** Nested path becomes the group name.

---

## Issue 6: Manual const_default() Should Be Replaced

### Problem
```rust
impl GlobalSettings {
    pub const fn const_default() -> Self {
        Self {
            version: VERSION,
            active_profile: 0,
            target_fps: 60,  // Duplicated with protocol default!
            volume: 25,
            // ... lots of manual initialization
        }
    }
}
```

### Solution
Protocol descriptors already store defaults! Generate `Default` impl:

```rust
#[derive(Protocol)]
#[protocol(kind = "setting", generate_default)]
pub struct GlobalSettings {
    #[protocol(default = 1)]
    pub version: u16,
    
    #[protocol(min = 10, max = 240, default = 60)]
    pub target_fps: u16,
    
    // ... nested structs use their own Default impl
}

// Proc macro generates:
impl Default for GlobalSettings {
    fn default() -> Self {
        Self {
            version: 1,
            target_fps: 60,
            io_config: Default::default(),
        }
    }
}
```

**Benefit:** Single source of truth for defaults!

---

## Recommended Implementation Order

### Phase 1: Fix Core Issues (Minimal Changes)
1. **Option instance parameter** in descriptors
2. **Application-side ProtocolType impl** for GlobalSettings
3. **ActiveProfile wrapper** (no replication, just active profile)
4. **Storage task spawning** for async updates

### Phase 2: Enhanced Features
5. **Nested struct traversal** in proc macro
6. **Default generation** from protocol attributes
7. **Profile switching command**

### Phase 3: Advanced (Optional)
8. **Full profile replication** with lazy loading
9. **Group-based queries**
10. **Subscription management**

---

## Minimal Working Example

### Step 1: Add Protocol to Settings

```rust
// supren-core/src/settings.rs

#[derive(Protocol, Serialize, Deserialize, Debug, Clone, MaxSize)]
#[protocol(kind = "setting")]
pub struct GlobalSettings {
    #[protocol(min = 10, max = 240)]
    pub target_fps: u16,
    
    #[protocol(min = 0, max = 100)]
    pub volume: u8,
    
    // ... more fields
}

// Active profile only (no replication yet)
#[derive(Protocol, Serialize, Deserialize, Debug, Clone, MaxSize)]
#[protocol(kind = "setting")]
pub struct ActiveProfileSettings {
    #[protocol(min = 0, max = 255)]
    pub brightness: u8,
    
    #[protocol(min = 0, max = 255)]
    pub contrast: u8,
    
    pub gamma: f32,
}
```

### Step 2: Implement ProtocolType

```rust
// supren/src/protocol_integration.rs

impl ProtocolType for GlobalSettings {
    fn protocol_ref() -> &'static Self {
        &storage::get_cached_app_cache().global_settings
    }
    
    fn protocol_update<F>(f: F) -> Result<(), ()>
    where
        F: FnOnce(&mut Self)
    {
        let mut settings = Self::protocol_ref().clone();
        f(&mut settings);
        let settings = settings.validate();
        
        // Spawn async task to store
        embassy_executor::Spawner::for_current_executor()
            .spawn(store_settings_task(settings))
            .ok();
        
        Ok(())
    }
}
```

### Step 3: Use in Protocol Handler

```rust
// supren/src/protocol_handler.rs

let settings = GlobalSettings::settings();

match request {
    Request::Get { id } => {
        if let Some(descriptor) = settings.iter().find(|d| d.info().id == id) {
            let value = descriptor.get(None);  // None for non-replicated
            encode_value_resp(id, &value, buf)
        }
    }
    Request::Set { id, value } => {
        if let Some(descriptor) = settings.iter().find(|d| d.info().id == id) {
            descriptor.set(None, value)?;  // None for non-replicated
            encode_set_resp(0, buf)
        }
    }
    Request::GetAllSettings => {
        // Use bulk iterator
        let mut iter = BulkValueIterator::new_settings(settings);
        // ...
    }
}
```

---

## Summary

**Must Fix:**
1. ✅ Storage integration (ProtocolType impl in app)
2. ✅ Active-profile-only approach (avoid full replication initially)
3. ❌ Optional instance parameter in descriptors
4. ❌ Async storage task spawning

**Nice to Have:**
5. Nested struct traversal
6. Default generation
7. Full profile replication with template system

**Start with Phase 1 for minimal working integration!**
