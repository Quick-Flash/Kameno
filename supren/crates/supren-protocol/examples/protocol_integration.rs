/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Example integration module for Supren protocol system
//!
//! Copy this to your main application crate and adapt to your needs.
//! This implements Phase 1 items 2-4:
//! - ProtocolType impl for GlobalSettings
//! - ProtocolType impl for Profile (active only)
//! - Storage task spawning for async updates

use supren_protocol::protocol_type::ProtocolType;

// Mock types for example - replace with your actual types
mod mock {
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct GlobalSettings {
        pub version: u16,
        pub target_fps: u16,
        pub volume: u8,
    }

    impl GlobalSettings {
        pub fn validate(&self) -> Self {
            let mut validated = self.clone();
            if validated.target_fps < 10 || validated.target_fps > 240 {
                validated.target_fps = 60;
            }
            if validated.volume > 100 {
                validated.volume = 100;
            }
            validated
        }
    }

    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct Profile {
        pub brightness: u8,
        pub contrast: u8,
        pub gamma: f32,
    }

    #[derive(Clone, Debug)]
    pub struct AppCache {
        pub global_settings: GlobalSettings,
        pub active_profile: Profile,
    }

    // Mock storage functions
    static mut MOCK_CACHE: Option<AppCache> = None;

    pub fn get_cached_app_cache() -> &'static AppCache {
        unsafe { (*core::ptr::addr_of!(MOCK_CACHE)).as_ref().unwrap() }
    }

    pub fn init_mock_cache() {
        unsafe {
            MOCK_CACHE = Some(AppCache {
                global_settings: GlobalSettings {
                    version: 1,
                    target_fps: 60,
                    volume: 50,
                },
                active_profile: Profile {
                    brightness: 128,
                    contrast: 128,
                    gamma: 2.2,
                },
            });
        }
    }
}

use mock::*;

// ============================================================================
// Phase 1.2: ProtocolType Implementation for GlobalSettings
// ============================================================================

impl ProtocolType for GlobalSettings {
    fn protocol_ref() -> &'static Self {
        // Return reference to cached global settings
        &get_cached_app_cache().global_settings
    }

    fn protocol_update<F>(f: F) -> Result<(), ()>
    where
        F: FnOnce(&mut Self),
    {
        // Clone current cached settings
        let mut settings = Self::protocol_ref().clone();

        // Apply the update
        f(&mut settings);

        // Validate settings
        let settings = settings.validate();

        // Spawn async storage task (non-blocking)
        spawn_store_global_settings(settings);

        Ok(())
    }
}

// ============================================================================
// Phase 1.3: ProtocolType Implementation for Profile (Active Only)
// ============================================================================

impl ProtocolType for Profile {
    fn protocol_ref() -> &'static Self {
        // Return reference to active profile only
        &get_cached_app_cache().active_profile
    }

    fn protocol_update<F>(f: F) -> Result<(), ()>
    where
        F: FnOnce(&mut Self),
    {
        // Clone active profile
        let mut profile = Self::protocol_ref().clone();

        // Apply the update
        f(&mut profile);

        // Spawn async storage task (non-blocking)
        let active_index = get_cached_app_cache().global_settings.version as usize; // Mock
        spawn_store_profile(active_index, profile);

        Ok(())
    }
}

// ============================================================================
// Phase 1.4: Storage Task Spawning (Async Updates)
// ============================================================================

/// Spawn async task to store global settings
///
/// In real implementation, use embassy_executor::Spawner or your task spawner
fn spawn_store_global_settings(settings: GlobalSettings) {
    // Mock implementation - replace with actual task spawning
    println!("Would spawn task to store settings: {:?}", settings);

    /* Real implementation with Embassy:
    if let Ok(spawner) = embassy_executor::Spawner::for_current_executor() {
        spawner.spawn(store_global_settings_task(settings)).ok();
    }
    */
}

/// Spawn async task to store profile
fn spawn_store_profile(index: usize, profile: Profile) {
    // Mock implementation - replace with actual task spawning
    println!("Would spawn task to store profile {}: {:?}", index, profile);

    /* Real implementation with Embassy:
    if let Ok(spawner) = embassy_executor::Spawner::for_current_executor() {
        spawner.spawn(store_profile_task(index, profile)).ok();
    }
    */
}

/* Real Embassy tasks would look like:

#[embassy_executor::task]
async fn store_global_settings_task(settings: GlobalSettings) {
    use crate::storage;
    storage::store_global_settings(&settings).await.ok();
}

#[embassy_executor::task]
async fn store_profile_task(index: usize, profile: Profile) {
    use crate::storage;
    storage::store_profile(index, &profile).await.ok();
}
*/

// ============================================================================
// Integration Notes
// ============================================================================

/*
To integrate into your Supren project:

1. Add Protocol derives to settings.rs:

   #[derive(Protocol, Serialize, Deserialize, Clone)]
   #[protocol(kind = "setting")]
   pub struct GlobalSettings {
       #[protocol(min = 10, max = 240)]
       pub target_fps: u16,

       #[protocol(min = 0, max = 100)]
       pub volume: u8,

       // ... other fields
   }

   #[derive(Protocol, Serialize, Deserialize, Clone)]
   #[protocol(kind = "setting")]
   pub struct Profile {
       #[protocol(min = 0, max = 255)]
       pub brightness: u8,

       // ... other fields
   }

2. Copy the ProtocolType implementations above to your application crate

3. Replace mock storage functions with your actual storage functions:
   - get_cached_app_cache() - your double-buffered cache accessor
   - spawn_store_global_settings() - spawn your storage task
   - spawn_store_profile() - spawn your profile storage task

4. Create Embassy tasks for async storage (see commented examples above)

5. Use in protocol handler:

   let settings = GlobalSettings::settings();

   match request {
       Request::Get { id } => {
           if let Some(desc) = settings.iter().find(|d| d.info().id == id) {
               // Call getter with None for non-replicated
               let value = (desc.getter)(None);
               // ... encode and return
           }
       }
       Request::Set { id, value } => {
           if let Some(desc) = settings.iter().find(|d| d.info().id == id) {
               // Call setter with None for non-replicated
               (desc.setter)(None, value)?;
               // ... return success
           }
       }
   }

This approach gives you:
- ✅ Zero-cost reads from cached data
- ✅ Non-blocking async writes to flash
- ✅ Validation before storing
- ✅ Clean separation between protocol and storage
- ✅ Only active profile exposed (no RAM bloat)
*/

fn main() {
    init_mock_cache();

    // Example: Read via protocol
    let settings_ref = GlobalSettings::protocol_ref();
    println!("Current FPS: {}", settings_ref.target_fps);

    // Example: Update via protocol
    GlobalSettings::protocol_update(|settings| {
        settings.target_fps = 120;
    })
    .ok();

    println!("Protocol integration example complete!");
}
