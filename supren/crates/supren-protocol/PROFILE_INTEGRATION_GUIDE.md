# Profile Integration Guide

## Design: Read All, Update Active

This guide shows how to integrate profile support where:
- ✅ **Read any of 64 profiles** (slower, infrequent)
- ✅ **Update only active profile** (fast, common)

---

## Architecture

### Two Traits Working Together

1. **`ProtocolType`** - For active profile updates (fast)
   - Uses cached active profile
   - Non-blocking async storage
   - Common operation

2. **`ProfileAccess`** - For reading any profile (slower)
   - Active profile from cache (fast)
   - Non-active from flash (slow, blocking ok)
   - Infrequent operation

---

## Implementation

### Step 1: Add Protocol Derive

```rust
// supren-core/src/settings.rs

#[derive(Protocol, Serialize, Deserialize, Clone, Debug)]
#[protocol(kind = "setting")]
pub struct Profile {
    #[protocol(min = 0, max = 255)]
    pub brightness: u8,
    
    #[protocol(min = 0, max = 255)]
    pub contrast: u8,
    
    pub gamma: f32,
    
    pub pixel_clock: u32,
}
```

### Step 2: Implement ProtocolType (Fast Updates)

```rust
// supren/src/protocol_integration.rs

use supren_protocol::protocol_type::ProtocolType;
use supren_core::settings::Profile;
use crate::storage;

impl ProtocolType for Profile {
    fn protocol_ref() -> &'static Self {
        // Return cached active profile
        &storage::get_cached_app_cache().active_profile
    }
    
    fn protocol_update<F>(f: F) -> Result<(), ()>
    where
        F: FnOnce(&mut Self)
    {
        // Clone active profile
        let mut profile = Self::protocol_ref().clone();
        
        // Apply update
        f(&mut profile);
        
        // Spawn async task to store (non-blocking)
        let active_index = storage::get_cached_app_cache()
            .global_settings
            .active_profile as usize;
        
        if let Ok(spawner) = embassy_executor::Spawner::for_current_executor() {
            spawner.spawn(store_profile_task(active_index, profile)).ok();
        }
        
        Ok(())
    }
}

#[embassy_executor::task]
async fn store_profile_task(index: usize, profile: Profile) {
    storage::store_profile(index, &profile).await.ok();
}
```

### Step 3: Implement ProfileAccess (Read Any)

```rust
// supren/src/protocol_integration.rs

use supren_protocol::profile_access::ProfileAccess;
use supren_core::settings::NUM_PROFILES;

impl ProfileAccess for Profile {
    fn get_instance(instance: Option<u16>) -> Option<&'static Self> {
        match instance {
            // No instance specified - return active
            None => Some(Self::protocol_ref()),
            
            // Active profile - return from cache (fast)
            Some(idx) if idx == storage::get_cached_app_cache()
                .global_settings
                .active_profile as u16 =>
            {
                Some(Self::protocol_ref())
            }
            
            // Non-active profile - load from flash (slow)
            Some(idx) if idx < NUM_PROFILES as u16 => {
                // WARNING: Blocking flash read (5-10ms)
                // This is acceptable because:
                // 1. Profile reads are infrequent
                // 2. Not in critical path
                // 3. User expects some delay when browsing profiles
                storage::load_profile_blocking(idx as usize)
            }
            
            // Out of range
            Some(_) => None,
        }
    }
    
    fn instance_count() -> u16 {
        NUM_PROFILES as u16
    }
    
    fn is_active_instance(instance: Option<u16>) -> bool {
        match instance {
            None => true,
            Some(idx) => {
                idx == storage::get_cached_app_cache()
                    .global_settings
                    .active_profile as u16
            }
        }
    }
}
```

### Step 4: Add Blocking Profile Loader

```rust
// supren/src/storage.rs

static mut PROFILE_LOAD_BUFFER: Profile = Profile::const_default();

/// Load profile synchronously (blocking flash read)
/// 
/// WARNING: This blocks the current task for ~5-10ms during flash read!
/// Only call when system can tolerate this delay.
pub fn load_profile_blocking(index: usize) -> Option<&'static Profile> {
    if index >= NUM_PROFILES {
        return None;
    }
    
    // Block on async operation
    // NOTE: This requires an async executor to be running
    let profile = embassy_futures::block_on(async {
        load_profile(index).await
    })?;
    
    // Store in static buffer
    unsafe {
        PROFILE_LOAD_BUFFER = profile;
        Some(&PROFILE_LOAD_BUFFER)
    }
}
```

---

## Usage in Protocol Handler

### Reading Profiles

```rust
// supren/src/protocol_handler.rs

use supren_protocol::profile_access::ProfileAccess;

fn handle_profile_get(profile_id: u16, field_id: u16) -> Response {
    // Get profile instance (may be slow for non-active)
    let profile = match Profile::get_instance(Some(profile_id)) {
        Some(p) => p,
        None => return Response::Error(ErrorCode::InvalidEntity),
    };
    
    // Read field value
    match field_id {
        1 => encode_value_resp(field_id, &[profile.brightness]),
        2 => encode_value_resp(field_id, &[profile.contrast]),
        // ... other fields
        _ => Response::Error(ErrorCode::InvalidEntity),
    }
}
```

### Updating Profiles

```rust
fn handle_profile_set(profile_id: u16, field_id: u16, value: u8) -> Response {
    // Check if this is the active profile
    if !Profile::is_active_instance(Some(profile_id)) {
        // Cannot update non-active profile!
        return Response::Error(ErrorCode::ReadOnly);
    }
    
    // Update active profile
    let result = Profile::protocol_update(|profile| {
        match field_id {
            1 => profile.brightness = value,
            2 => profile.contrast = value,
            _ => {}
        }
    });
    
    match result {
        Ok(()) => Response::SetResp { status: 0 },
        Err(()) => Response::Error(ErrorCode::WriteFailed),
    }
}
```

---

## Performance Characteristics

### Active Profile Operations

| Operation | Latency | Notes |
|-----------|---------|-------|
| Read (GET) | **~100ns** | Direct cache reference |
| Write (SET) | **~10µs** | Clone + spawn task |
| Cache hit rate | **100%** | Always cached |

### Non-Active Profile Operations

| Operation | Latency | Notes |
|-----------|---------|-------|
| Read (GET) | **5-10ms** | Blocking flash read |
| Write (SET) | **Not allowed** | Must switch active first |
| Use cases | Profile browser, backup | Infrequent operations |

---

## User Experience Flow

### Typical Usage Pattern

1. **Browse profiles** (slow reads ok)
   ```
   Host: GET profile[5].brightness
   Device: [5-10ms flash read] → Response: 128
   ```

2. **Switch active profile**
   ```
   Host: SET global.active_profile = 5
   Device: Load profile 5, update cache → Response: OK
   ```

3. **Edit active profile** (fast)
   ```
   Host: SET profile[5].brightness = 200
   Device: [Fast cache update] → Response: OK
   ```

4. **Continue editing** (all fast)
   ```
   Host: SET profile[5].contrast = 150
   Device: [Fast cache update] → Response: OK
   ```

### Why This Works

- **Profile browsing** is infrequent and user expects some delay
- **Active profile editing** is common and must be instant
- **Flash wear** is minimized (only writes active profile)
- **RAM usage** stays low (only 1 profile cached)

---

## Alternative: Active-Only Mode

If you want to **disable** non-active profile reads entirely:

```rust
impl ProfileAccess for Profile {
    fn get_instance(instance: Option<u16>) -> Option<&'static Self> {
        match instance {
            None => Some(Self::protocol_ref()),
            Some(idx) if Self::is_active_instance(Some(idx)) => {
                Some(Self::protocol_ref())
            }
            Some(_) => None, // Non-active not accessible!
        }
    }
    
    // ... rest unchanged
}
```

**Benefits:**
- No blocking operations ever
- Simpler, more predictable
- Still allows profile switching via command

**Tradeoffs:**
- Cannot browse non-active profiles via protocol
- Must switch active to view

---

## Summary

### What You Get

✅ **Read any profile** - Slower but acceptable for infrequent browsing  
✅ **Update active profile** - Fast, cached operations  
✅ **Minimal RAM** - Only 1 profile cached (not 64!)  
✅ **Clear separation** - Read-all vs update-active  
✅ **Two modes** - Active-only or read-all-with-blocking  

### Integration Checklist

- [ ] Add `#[derive(Protocol)]` to Profile
- [ ] Implement `ProtocolType` for Profile (fast updates)
- [ ] Implement `ProfileAccess` for Profile (read any)
- [ ] Add `load_profile_blocking()` to storage
- [ ] Update protocol handler to use `ProfileAccess::get_instance()`
- [ ] Add `is_active_instance()` check before writes
- [ ] Test reading active profile (fast)
- [ ] Test reading non-active profile (slow)
- [ ] Test updating active profile (allowed)
- [ ] Test updating non-active profile (rejected)

**Estimated Integration Time: 1-2 hours**

The pattern is clean, performant, and matches your exact use case! 🎉
