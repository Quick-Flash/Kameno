# Dynamic Protocol-Driven Storage System

## Vision

Instead of hardcoding `GlobalSettings` and `Profile`, create a **flexible storage system** that automatically works with any `#[derive(Protocol)]` struct. The protocol metadata drives the storage layout, caching, and serialization.

---

## Key Concepts

### 1. Storage Registry

Register any Protocol-derived struct for storage:

```rust
pub trait StorageEntity: Protocol + Serialize + Deserialize {
    /// Unique storage key for this entity type
    const STORAGE_KEY: u16;
    
    /// Whether this entity has multiple instances (like profiles)
    const IS_INSTANCED: bool = false;
    
    /// Number of instances (if instanced)
    const INSTANCE_COUNT: usize = 1;
}

// Example registration
impl StorageEntity for GlobalSettings {
    const STORAGE_KEY: u16 = 1;
    const IS_INSTANCED: bool = false;
}

impl StorageEntity for Profile {
    const STORAGE_KEY: u16 = 100;  // Base key
    const IS_INSTANCED: bool = true;
    const INSTANCE_COUNT: usize = 64;
}

impl StorageEntity for RadioSettings {
    const STORAGE_KEY: u16 = 200;
}
```

### 2. Generic Storage API

Single API works for any entity:

```rust
/// Load any registered entity from storage
pub async fn load_entity<T: StorageEntity>(instance: Option<usize>) -> Option<T> {
    let key = if T::IS_INSTANCED {
        T::STORAGE_KEY + instance.unwrap_or(0) as u16
    } else {
        T::STORAGE_KEY
    };
    
    load_value::<T>(key).await
}

/// Store any registered entity to storage
pub async fn store_entity<T: StorageEntity>(value: &T, instance: Option<usize>) -> StorageResult<()> {
    let key = if T::IS_INSTANCED {
        T::STORAGE_KEY + instance.unwrap_or(0) as u16
    } else {
        T::STORAGE_KEY
    };
    
    store_value(key, value).await
}
```

### 3. Dynamic Cache System

Instead of hardcoded `AppCache`, use a type-erased cache:

```rust
use core::any::{Any, TypeId};
use heapless::FnvIndexMap;

pub struct DynamicCache {
    // Type-erased cache entries
    entries: FnvIndexMap<TypeId, Box<dyn Any + Send + Sync>, 16>,
}

impl DynamicCache {
    /// Get cached value of any type
    pub fn get<T: StorageEntity + 'static>(&self) -> Option<&T> {
        self.entries
            .get(&TypeId::of::<T>())
            .and_then(|boxed| boxed.downcast_ref::<T>())
    }
    
    /// Update cached value
    pub fn set<T: StorageEntity + 'static>(&mut self, value: T) {
        self.entries.insert(TypeId::of::<T>(), Box::new(value)).ok();
    }
}
```

**Problem**: `Box` requires allocator, not `no_std` friendly.

### 4. Better Approach: Typed Cache Registry

Use compile-time registration instead:

```rust
use core::sync::atomic::AtomicPtr;

pub struct CacheSlot<T> {
    buffer_a: T,
    buffer_b: T,
    active_ptr: AtomicPtr<T>,
}

// Global cache slots - registered at compile time
static GLOBAL_SETTINGS_CACHE: CacheSlot<GlobalSettings> = /* ... */;
static ACTIVE_PROFILE_CACHE: CacheSlot<Profile> = /* ... */;

// Macro to generate cache access
macro_rules! cached_entity {
    ($ty:ty, $cache:ident) => {
        pub fn $cache() -> &'static $ty {
            unsafe { &*$cache.active_ptr.load(Ordering::Acquire) }
        }
    };
}

cached_entity!(GlobalSettings, get_cached_global_settings);
cached_entity!(Profile, get_cached_active_profile);
```

---

## Proposed New Architecture

### Storage Layer

```rust
// supren/src/storage.rs

/// Trait for any struct that can be stored
pub trait StorageEntity: 
    Protocol + 
    Serialize + 
    for<'de> Deserialize<'de> + 
    Clone + 
    'static 
{
    const STORAGE_KEY: u16;
    const IS_INSTANCED: bool = false;
    const INSTANCE_COUNT: usize = 1;
}

/// Generic load/store operations
pub async fn load_entity<T: StorageEntity>(instance: Option<usize>) -> Option<T> {
    let key = entity_key::<T>(instance);
    load_value::<T>(key).await
}

pub async fn store_entity<T: StorageEntity>(
    value: &T, 
    instance: Option<usize>
) -> StorageResult<()> {
    let key = entity_key::<T>(instance);
    store_value(key, value).await
}

fn entity_key<T: StorageEntity>(instance: Option<usize>) -> u16 {
    if T::IS_INSTANCED {
        let idx = instance.unwrap_or(0);
        if idx >= T::INSTANCE_COUNT {
            panic!("Instance index out of bounds");
        }
        T::STORAGE_KEY + idx as u16
    } else {
        T::STORAGE_KEY
    }
}
```

### Settings Definition

```rust
// supren-core/src/settings.rs

#[derive(Protocol, Serialize, Deserialize, Clone, Debug)]
#[repr(C)]
#[protocol(kind = "setting")]
pub struct GlobalSettings {
    pub version: u16,
    
    #[protocol(min = 0, max = 63)]
    pub active_profile: u8,
    
    #[protocol(min = 10, max = 240)]
    pub target_fps: u16,
    
    #[protocol(min = 0, max = 100)]
    pub volume: u8,
    
    // Nested config
    pub io_config: RadioIOConfig,
}

impl StorageEntity for GlobalSettings {
    const STORAGE_KEY: u16 = 1;
}

#[derive(Protocol, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[repr(C)]
#[protocol(kind = "setting")]
pub struct Profile {
    pub name: [u8; 16],
    pub counter: u32,
    
    #[protocol(min = 0, max = 255)]
    pub brightness: u8,
    
    #[protocol(min = 0, max = 255)]
    pub contrast: u8,
    
    #[protocol(min = 0.0, max = 5.0)]
    pub gamma: f32,
    
    pub pixel_clock: u32,
}

impl StorageEntity for Profile {
    const STORAGE_KEY: u16 = 100;  // Profiles start at key 100
    const IS_INSTANCED: bool = true;
    const INSTANCE_COUNT: usize = 64;
}
```

### Cache System (Simplified)

Keep your existing double-buffer approach but make it more composable:

```rust
// Macro to declare a cached entity
macro_rules! declare_cache {
    ($name:ident, $ty:ty) => {
        static mut CACHE_BUFFER_A_$name: $ty = <$ty>::CONST_DEFAULT;
        static mut CACHE_BUFFER_B_$name: $ty = <$ty>::CONST_DEFAULT;
        static ACTIVE_PTR_$name: AtomicPtr<$ty> = AtomicPtr::new(core::ptr::null_mut());
        
        paste::paste! {
            pub fn [<get_cached_ $name:snake>]() -> &'static $ty {
                let ptr = ACTIVE_PTR_$name.load(Ordering::Acquire);
                unsafe { &*ptr }
            }
            
            pub async fn [<update_cached_ $name:snake>](value: &$ty) {
                // Double-buffer swap logic...
            }
        }
    };
}

// Usage
declare_cache!(global_settings, GlobalSettings);
declare_cache!(active_profile, Profile);

// Generates:
// - get_cached_global_settings() -> &'static GlobalSettings
// - update_cached_global_settings(value: &GlobalSettings)
// - get_cached_active_profile() -> &'static Profile
// - update_cached_active_profile(value: &Profile)
```

---

## Protocol Integration

With this system, protocol handler becomes generic:

```rust
pub async fn handle_protocol_get<T: StorageEntity>(
    entity_id: u16,
    instance: Option<usize>,
) -> Result<Vec<u8>, ProtocolError> {
    // Load entity (from cache or storage)
    let entity = load_entity::<T>(instance).await?;
    
    // Use protocol to extract field
    let descriptors = T::settings();
    let groups = T::groups();
    
    let descriptor = descriptors.iter()
        .find(|d| d.id() == entity_id)
        .ok_or(ProtocolError::InvalidId)?;
    
    let value: Vec<u8> = unsafe {
        get_setting_bytes(
            &entity as *const _ as *const u8,
            descriptor,
            groups,
            instance,
        )
    };
    
    Ok(value)
}

pub async fn handle_protocol_set<T: StorageEntity>(
    entity_id: u16,
    instance: Option<usize>,
    value_bytes: &[u8],
) -> Result<(), ProtocolError> {
    // Load current entity
    let mut entity = load_entity::<T>(instance).await?;
    
    // Use protocol to set field
    let descriptors = T::settings();
    let groups = T::groups();
    let validators = T::validators();
    
    let descriptor = descriptors.iter()
        .find(|d| d.id() == entity_id)
        .ok_or(ProtocolError::InvalidId)?;
    
    unsafe {
        set_setting_bytes(
            &mut entity as *mut _ as *mut u8,
            descriptor,
            groups,
            validators,
            instance,
            value_bytes,
        )?;
    }
    
    // Store back
    store_entity(&entity, instance).await?;
    
    Ok(())
}
```

---

## Benefits

### ✅ Flexibility
- Add new settings structs without touching storage code
- Change structure layout without breaking storage
- Protocol metadata drives everything

### ✅ Type Safety
- Compile-time registration via `StorageEntity` trait
- Generic API with type parameters
- No string-based lookups

### ✅ Protocol Alignment
- Storage keys match protocol IDs
- Discovery automatic via Protocol trait
- Validation automatic via Protocol constraints

### ✅ Maintainability
- Less hardcoded logic
- Single source of truth (Protocol derives)
- Easy to extend

---

## Migration Strategy

### Phase 1: Add Trait System (Non-Breaking)
1. Add `StorageEntity` trait
2. Implement for existing `GlobalSettings` and `Profile`
3. Add generic `load_entity` / `store_entity` functions
4. Keep existing APIs working alongside new ones

### Phase 2: Add Protocol Integration
1. Add Protocol derives to structs
2. Add `#[repr(C)]` to structs
3. Add protocol attributes (`min`, `max`, etc.)
4. Test protocol get/set operations

### Phase 3: Refactor Cache System (Optional)
1. Generate cache slots via macro
2. Add type-safe cache access functions
3. Migrate existing code to use new API

### Phase 4: Remove Old Hardcoded APIs
1. Deprecate old functions
2. Update all callsites to use generic API
3. Remove deprecated code

---

## Code Organization

```
supren/
├── src/
│   ├── storage.rs          # Generic storage API + StorageEntity trait
│   └── protocol_handler.rs # Protocol message handler (uses storage API)
│
supren-core/
├── src/
│   ├── settings.rs         # GlobalSettings + Profile + StorageEntity impls
│   ├── io/
│   │   └── config.rs       # RadioIOConfig etc. with Protocol derives
│   └── lib.rs
│
supren-protocol/
└── (unchanged - just used by settings)
```

---

## Example: Adding New Settings

**Old way**: Edit storage code, add enum variant, update cache struct...

**New way**:
```rust
// 1. Define struct with Protocol
#[derive(Protocol, Serialize, Deserialize, Clone)]
#[repr(C)]
#[protocol(kind = "setting")]
pub struct CalibrationData {
    pub offset_x: f32,
    pub offset_y: f32,
    pub scale: f32,
}

// 2. Register for storage
impl StorageEntity for CalibrationData {
    const STORAGE_KEY: u16 = 300;
}

// 3. Done! Can now:
let calib = load_entity::<CalibrationData>(None).await;
store_entity(&calib, None).await;

// 4. Protocol automatically exposes it:
let descriptors = CalibrationData::settings();
// USB host can now discover and access all fields
```

---

## Questions to Consider

1. **Cache strategy**: Keep double-buffer per entity? Or shared cache with type registry?
2. **Instance management**: Keep hardcoded "active profile" concept? Or make it generic?
3. **Storage keys**: Auto-assign from type hash? Or manual assignment via trait?
4. **no_std**: Can we use `Box` or do we need fixed-size storage?
5. **Migration**: Big refactor at once, or gradual migration?

---

## Recommendation

**Start with Phase 1**: Add the trait system alongside existing code. This gives you:
- Generic `load_entity<T>` / `store_entity<T>` API
- Type-safe storage operations
- No breaking changes to existing code
- Foundation for protocol integration

Then incrementally add Protocol derives and migrate cache system as you go.

This would make your storage system **incredibly flexible** while maintaining type safety and efficiency.
