/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Example: Profile Access with Read-All, Update-Active
//!
//! This shows how to implement a profile system where:
//! - You can READ any of the 64 profiles (slow flash operation)
//! - You can only UPDATE the active profile (fast cache operation)

use supren_protocol::profile_access::ProfileAccess;
use supren_protocol::protocol_type::ProtocolType;

// Mock types
#[derive(Clone, Debug)]
struct Profile {
    brightness: u8,
    contrast: u8,
    gamma: f32,
}

#[derive(Clone, Debug)]
struct GlobalSettings {
    active_profile: u8,
}

// Mock storage
static mut ACTIVE_PROFILE_CACHE: Option<Profile> = None;
static mut ACTIVE_INDEX: u8 = 0;

fn get_active_profile_index() -> u8 {
    unsafe { ACTIVE_INDEX }
}

fn get_active_profile() -> &'static Profile {
    unsafe { (*core::ptr::addr_of!(ACTIVE_PROFILE_CACHE)).as_ref().unwrap() }
}

// Blocking profile loader (for non-active profiles)
fn load_profile_blocking(instance: u16) -> Option<&'static Profile> {
    // In real implementation, this would:
    // 1. Read from flash (blocking, 5-10ms)
    // 2. Store in temporary static buffer
    // 3. Return reference to buffer

    println!("WARNING: Blocking flash read for profile {}", instance);

    // For demo, just return None for non-active
    None
}

// ============================================================================
// Approach 1: Active-Only (Fast, No Blocking)
// ============================================================================

impl ProtocolType for Profile {
    fn protocol_ref() -> &'static Self {
        get_active_profile()
    }

    fn protocol_update<F>(f: F) -> Result<(), ()>
    where
        F: FnOnce(&mut Self),
    {
        let mut profile = Self::protocol_ref().clone();
        f(&mut profile);

        // Store active profile only
        spawn_store_active_profile(profile);
        Ok(())
    }
}

// Simple implementation: Only active profile accessible
impl ProfileAccess for Profile {
    fn get_instance(instance: Option<u16>) -> Option<&'static Self> {
        match instance {
            None => Some(Self::protocol_ref()),
            Some(idx) if idx == get_active_profile_index() as u16 => Some(Self::protocol_ref()),
            Some(_) => {
                // Non-active profiles not accessible
                None
            }
        }
    }

    fn instance_count() -> u16 {
        64
    }

    fn is_active_instance(instance: Option<u16>) -> bool {
        match instance {
            None => true,
            Some(idx) => idx == get_active_profile_index() as u16,
        }
    }
}

// ============================================================================
// Approach 2: Read-All with Blocking (Slower, Complete Access)
// ============================================================================
// 
// NOTE: This would be a second implementation of ProfileAccess for Profile
// In practice, you'd choose one strategy per type. Commented out to avoid
// conflicting implementations.

// Alternative ProfileAccess implementation that supports blocking reads:
//
// impl ProfileAccess for Profile {
//     fn get_instance(instance: Option<u16>) -> Option<&'static Self> {
//         match instance {
//             // Active profile - fast path (from cache)
//             None => Some(Self::protocol_ref()),
//             Some(idx) if idx == get_active_profile_index() as u16 => Some(Self::protocol_ref()),
//
//             // Non-active profile - slow path (blocking flash read)
//             Some(idx) if idx < 64 => {
//                 // WARNING: This blocks! Only call when:
//                 // - Not in critical path
//                 // - System can tolerate 5-10ms delay
//                 load_profile_blocking(idx)
//             }
//
//             Some(_) => None, // Out of range
//         }
//     }
//
//     fn instance_count() -> u16 {
//         64
//     }
//
//     fn is_active_instance(instance: Option<u16>) -> bool {
//         match instance {
//             None => true,
//             Some(idx) => idx == get_active_profile_index() as u16,
//         }
//     }
// }

// ============================================================================
// Usage in Protocol Handler
// ============================================================================

fn handle_profile_get_request(profile_id: u16) -> Result<Profile, ()> {
    // Approach 1: Active-only (returns None for non-active)
    if let Some(profile) = Profile::get_instance(Some(profile_id)) {
        return Ok(profile.clone());
    }

    // Approach 2: With blocking reads (see commented implementation above)
    // WARNING: This may block for 5-10ms on flash read!
    // if let Some(profile) = Profile::get_instance(Some(profile_id)) {
    //     return Ok(profile.clone());
    // }

    Err(()) // Profile not found
}

fn handle_profile_set_request(profile_id: u16, brightness: u8) -> Result<(), ()> {
    // Check if this is the active profile
    if !Profile::is_active_instance(Some(profile_id)) {
        // Cannot update non-active profile!
        return Err(());
    }

    // Update active profile (fast, cached)
    Profile::protocol_update(|profile| {
        profile.brightness = brightness;
    })
}

// ============================================================================
// Real-World Integration with Supren Storage
// ============================================================================

/*
In your actual Supren implementation:

impl ProfileAccess for Profile {
    fn get_instance(instance: Option<u16>) -> Option<&'static Self> {
        match instance {
            None => Some(&storage::get_cached_app_cache().active_profile),
            Some(idx) if idx == storage::get_cached_app_cache().global_settings.active_profile as u16 => {
                Some(&storage::get_cached_app_cache().active_profile)
            }
            Some(idx) if idx < NUM_PROFILES as u16 => {
                // WARNING: Blocking flash read!
                // This is acceptable because profile queries are infrequent
                // and not in critical paths
                storage::load_profile_blocking(idx as usize)
            }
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
                idx == storage::get_cached_app_cache().global_settings.active_profile as u16
            }
        }
    }
}

// Add blocking profile loader to storage.rs
impl storage {
    pub fn load_profile_blocking(index: usize) -> Option<&'static Profile> {
        static mut PROFILE_LOAD_BUFFER: Profile = Profile::const_default();

        // Block on async load (requires async executor)
        if let Some(profile) = block_on(load_profile(index)) {
            unsafe {
                PROFILE_LOAD_BUFFER = profile;
                Some(&PROFILE_LOAD_BUFFER)
            }
        } else {
            None
        }
    }
}
*/

// ============================================================================
// Protocol Handler Usage
// ============================================================================

fn protocol_handler_example() {
    println!("\n=== Protocol Handler with ProfileAccess ===\n");

    // GET request for active profile (fast)
    println!("GET active profile (fast):");
    if let Some(profile) = Profile::get_instance(Some(0)) {
        println!("  brightness: {}", profile.brightness);
    }

    // GET request for non-active profile (slow or error)
    println!("\nGET non-active profile (slow):");
    match Profile::get_instance(Some(5)) {
        Some(profile) => println!("  brightness: {}", profile.brightness),
        None => println!("  Not accessible (active-only mode)"),
    }

    // SET request for active profile (fast, allowed)
    println!("\nSET active profile (allowed):");
    if Profile::is_active_instance(Some(0)) {
        Profile::protocol_update(|p| p.brightness = 200).ok();
        println!("  Updated!");
    }

    // SET request for non-active profile (rejected)
    println!("\nSET non-active profile (rejected):");
    if Profile::is_active_instance(Some(5)) {
        println!("  Would update");
    } else {
        println!("  Cannot update non-active profile!");
    }
}

// Mock storage function
fn spawn_store_active_profile(_profile: Profile) {
    println!("Spawning async task to store active profile");
}

fn main() {
    // Initialize mock storage
    unsafe {
        ACTIVE_PROFILE_CACHE = Some(Profile {
            brightness: 128,
            contrast: 128,
            gamma: 2.2,
        });
        ACTIVE_INDEX = 0;
    }

    protocol_handler_example();

    println!("\n=== Summary ===");
    println!("✅ Active profile reads: Fast (cached)");
    println!("⚠️  Non-active profile reads: Slow (blocking flash) or disabled");
    println!("✅ Active profile writes: Fast (cached + async store)");
    println!("❌ Non-active profile writes: Not allowed");
}
