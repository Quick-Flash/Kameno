/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![allow(dead_code)]
// TODO, Remove this ^

use core::ptr;
use core::sync::atomic::{AtomicUsize, Ordering};

use embassy_rp::flash::{Async, Flash};
use embassy_rp::peripherals::FLASH;
use embassy_rp::{Peri, dma};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::mutex::Mutex;
use postcard::experimental::max_size::MaxSize;
use postcard::{from_bytes, to_slice};
use sequential_storage::{cache::NoCache, map};
use serde::{Deserialize, Serialize};

use supren_core::settings::{AppCache, GlobalSettings, NUM_PROFILES, Profile, StorageKey, VERSION};

// --- CONSTANTS AND CONFIGURATION ---
const FLASH_SIZE: usize = 8 * 1024 * 1024;
const STORAGE_SIZE: usize = 16 * 1024;
const STORAGE_START: u32 = (FLASH_SIZE - STORAGE_SIZE) as u32;
const STORAGE_END: u32 = FLASH_SIZE as u32;

const ESTIMATED_FLASH_USAGE: usize = {
    const ITEM_OVERHEAD: usize = 8; // Header + CRC
    const ALIGNMENT: usize = 4;

    // Calculate aligned size for each item
    const fn aligned_size(data_size: usize) -> usize {
        let total = data_size + ITEM_OVERHEAD;
        total.div_ceil(ALIGNMENT) * ALIGNMENT
    }

    let global_settings_size = aligned_size(GlobalSettings::POSTCARD_MAX_SIZE);
    let single_profile_size = aligned_size(Profile::POSTCARD_MAX_SIZE);

    global_settings_size + (single_profile_size * NUM_PROFILES)
};

const _: () = assert!(
    ESTIMATED_FLASH_USAGE <= STORAGE_SIZE,
    "Persistent storage overflow! Reduce persistent storage usage!"
);

// Maximum data size is the larger of GlobalSettings or a single Profile
const MAX_DATA_SIZE: usize = const {
    let global = GlobalSettings::POSTCARD_MAX_SIZE;
    let profile = Profile::POSTCARD_MAX_SIZE;
    if global > profile { global } else { profile }
};

// --- ERROR TYPES ---
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageError {
    FlashNotInitialized,
    SerializationFailed,
    StorageFailed,
    InvalidProfileIndex,
}

pub type StorageResult<T> = Result<T, StorageError>;

// --- DRIVER GLOBALS ---
pub type StorageFlash = Flash<'static, FLASH, Async, { FLASH_SIZE }>;
pub static STORAGE: Mutex<CriticalSectionRawMutex, Option<StorageFlash>> = Mutex::new(None);

// Helper trait for flash storage
pub trait CachedData: Serialize + for<'de> Deserialize<'de> + Sized + Default {
    const KEY: u16;
}

impl CachedData for GlobalSettings {
    const KEY: u16 = StorageKey::GlobalSettings as u16;
}

impl CachedData for Profile {
    const KEY: u16 = 0; // Key determined at runtime for profiles
}

// --- CACHING & SYNCHRONIZATION GLOBALS (Double Buffer) ---

static mut CACHE_BUFFER_A: AppCache = AppCache::const_default();
static mut CACHE_BUFFER_B: AppCache = AppCache::const_default();

// Atomic pointer to the currently active cache buffer.
pub static ACTIVE_CACHE_PTR: AtomicUsize = AtomicUsize::new(0);

// Mutex used by the writer (storage task) to safely update the cache across both cores.
static WRITE_MUTEX: Mutex<CriticalSectionRawMutex, ()> = Mutex::new(());

// Atomic counter to track when the cache is updated.
pub static CACHE_UPDATE_COUNT: AtomicUsize = AtomicUsize::new(0);

// --- INITIALIZATION ---
pub async fn init_storage<D>(flash_peripheral: Peri<'static, FLASH>, dma: Peri<'static, D>)
where
    D: dma::Channel + 'static,
{
    let flash = Flash::<_, Async, { FLASH_SIZE }>::new(flash_peripheral, dma);
    *STORAGE.lock().await = Some(flash);

    ACTIVE_CACHE_PTR.store(
        &raw const CACHE_BUFFER_A as *const _ as usize,
        Ordering::Relaxed,
    );

    // Check if storage has correct version
    let has_correct_version = if let Some(settings) =
        load_value::<GlobalSettings>(StorageKey::GlobalSettings as u16).await
    {
        settings.version == VERSION
    } else {
        false
    };

    if !has_correct_version {
        // First boot - initialize with defaults
        // Store default global settings
        let default_settings = GlobalSettings::default();
        store_global_settings(&default_settings).await.ok();

        // Store default profiles
        for i in 0..NUM_PROFILES {
            let default_profile = Profile::default();
            store_profile(i, &default_profile).await.ok();
        }
    }

    refresh_cache().await;
}

// --- CACHE UPDATE LOGIC ---

// Loads the profile based on the index in GlobalSettings
async fn load_active_profile(settings: &GlobalSettings) -> Profile {
    let index = settings.active_profile as usize;

    if index >= NUM_PROFILES {
        // If the index is invalid, load profile 0
        load_value::<Profile>(StorageKey::profile(0))
            .await
            .unwrap_or_default()
    } else {
        load_value::<Profile>(StorageKey::profile(index))
            .await
            .unwrap_or_default()
    }
}

// Initial refresh (loads settings, then loads the profile)
pub async fn refresh_cache() {
    let global_settings = load_value::<GlobalSettings>(StorageKey::GlobalSettings as u16)
        .await
        .unwrap_or_default();

    // Load each profile individually
    let active_profile =
        load_value::<Profile>(StorageKey::profile(global_settings.active_profile as usize))
            .await
            .unwrap_or_default();

    let new_cache = AppCache {
        global_settings,
        active_profile,
    };

    update_cache_with_data(new_cache).await;
}

// Internal helper to perform the actual cache update with proper memory ordering
async fn update_cache_with_data(new_cache: AppCache) {
    let _guard = WRITE_MUTEX.lock().await;

    // SAFETY: We hold WRITE_MUTEX ensuring exclusive access to the inactive buffer.
    // The pointer arithmetic is valid because we're alternating between two static buffers.
    // Release ordering ensures writes are visible before pointer swap.
    unsafe {
        let current_ptr = ACTIVE_CACHE_PTR.load(Ordering::Acquire);
        let inactive_ptr = if current_ptr == (&raw const CACHE_BUFFER_A as *const _ as usize) {
            &raw mut CACHE_BUFFER_B
        } else {
            &raw mut CACHE_BUFFER_A
        };

        ptr::write(inactive_ptr, new_cache);
        ACTIVE_CACHE_PTR.store(inactive_ptr as usize, Ordering::Release);
    }

    CACHE_UPDATE_COUNT.fetch_add(1, Ordering::Relaxed);
}

// Internal cache update for GlobalSettings only
async fn update_cache_direct_settings(new_settings: &GlobalSettings) {
    let _guard = WRITE_MUTEX.lock().await;

    // SAFETY: We hold WRITE_MUTEX ensuring exclusive access to the inactive buffer.
    // The pointer arithmetic is valid because we're alternating between two static buffers.
    // We only copy the active_profile field and update global_settings to avoid unnecessary cloning.
    // Release ordering ensures writes are visible before pointer swap.
    unsafe {
        let current_ptr = ACTIVE_CACHE_PTR.load(Ordering::Acquire);
        let inactive_ptr = if current_ptr == (&raw const CACHE_BUFFER_A as *const _ as usize) {
            &raw mut CACHE_BUFFER_B
        } else {
            &raw mut CACHE_BUFFER_A
        };

        // Copy only the active_profile field from current cache
        (*inactive_ptr).active_profile = (*(current_ptr as *const AppCache)).active_profile.clone();

        // Update just the global settings
        (*inactive_ptr).global_settings = new_settings.clone();

        ACTIVE_CACHE_PTR.store(inactive_ptr as usize, Ordering::Release);
    }

    CACHE_UPDATE_COUNT.fetch_add(1, Ordering::Relaxed);
}

// Internal cache update for the ACTIVE profile only
async fn update_active_profile_in_cache(profile: &Profile) {
    let _guard = WRITE_MUTEX.lock().await;

    // SAFETY: We hold WRITE_MUTEX ensuring exclusive access to the inactive buffer.
    // The pointer arithmetic is valid because we're alternating between two static buffers.
    // We only copy the global_settings field and update active_profile to avoid unnecessary cloning.
    // Release ordering ensures writes are visible before pointer swap.
    unsafe {
        let current_ptr = ACTIVE_CACHE_PTR.load(Ordering::Acquire);
        let inactive_ptr = if current_ptr == (&raw const CACHE_BUFFER_A as *const _ as usize) {
            &raw mut CACHE_BUFFER_B
        } else {
            &raw mut CACHE_BUFFER_A
        };

        // Copy only the global_settings field from current cache
        (*inactive_ptr).global_settings =
            (*(current_ptr as *const AppCache)).global_settings.clone();

        // Update just the active profile
        (*inactive_ptr).active_profile = profile.clone();

        ACTIVE_CACHE_PTR.store(inactive_ptr as usize, Ordering::Release);
    }

    CACHE_UPDATE_COUNT.fetch_add(1, Ordering::Relaxed);
}

// --- LOW-LEVEL STORAGE API (Writes to Flash) ---

// Generic store function, but does not handle cache updates
pub async fn store_value<T>(key: u16, value: &T) -> StorageResult<()>
where
    T: Serialize,
{
    let mut storage = STORAGE.lock().await;
    if let Some(flash) = storage.as_mut() {
        let mut buffer = [0u8; MAX_DATA_SIZE];
        let bytes: &[u8] =
            to_slice(value, &mut buffer).map_err(|_| StorageError::SerializationFailed)?;

        let mut workspace_buffer = [0u8; MAX_DATA_SIZE];
        let mut cache = NoCache::new();

        map::store_item(
            flash,
            STORAGE_START..STORAGE_END,
            &mut cache,
            &mut workspace_buffer,
            &key,
            &bytes,
        )
        .await
        .map_err(|_| StorageError::StorageFailed)
    } else {
        Err(StorageError::FlashNotInitialized)
    }
}

pub async fn load_value<T>(key: u16) -> Option<T>
where
    T: for<'de> Deserialize<'de>,
{
    let mut storage = STORAGE.lock().await;
    if let Some(flash) = storage.as_mut() {
        let mut buffer = [0u8; MAX_DATA_SIZE];
        let mut cache = NoCache::new();

        if let Ok(Some(bytes)) = map::fetch_item::<u16, &[u8], _>(
            flash,
            STORAGE_START..STORAGE_END,
            &mut cache,
            &mut buffer,
            &key,
        )
        .await
        {
            from_bytes::<T>(bytes).ok()
        } else {
            None
        }
    } else {
        None
    }
}

// --- ZERO-COST READER API ---
pub fn get_cached_app_cache() -> &'static AppCache {
    let ptr_usize = ACTIVE_CACHE_PTR.load(Ordering::Acquire);
    let ptr = ptr_usize as *const AppCache;
    unsafe { &*ptr }
}

pub fn cache_version() -> usize {
    CACHE_UPDATE_COUNT.load(Ordering::Relaxed)
}

// --- HIGH-LEVEL PROFILE API ---

/// Get a reference to the currently active cached profile
pub fn get_cached_active_profile() -> &'static Profile {
    &get_cached_app_cache().active_profile
}

/// Stores a single profile to flash at the given index.
/// If the index is the active one, it also updates the cache.
pub async fn store_profile(index: usize, profile: &Profile) -> StorageResult<()> {
    if index >= NUM_PROFILES {
        return Err(StorageError::InvalidProfileIndex);
    }

    let key = StorageKey::profile(index);

    // Store profile to flash
    let result = store_value(key, profile).await;

    if result.is_ok() {
        // If the stored profile is the active one, update the cache
        let active_index = get_cached_app_cache().global_settings.active_profile as usize;
        if index == active_index {
            update_active_profile_in_cache(profile).await;
        }
    }
    result
}

/// Updates the current active profile by applying a modification function,
/// updates the in-memory cache, and then saves the result to flash.
/// This uses the single necessary clone internally for thread-safe mutation.
pub async fn update_and_store_active_profile<F>(updater: F) -> StorageResult<()>
where
    F: FnOnce(&mut Profile),
{
    // 1. Get a mutable copy of the current active profile (single necessary clone).
    let mut updated_profile = get_cached_active_profile().clone();

    // 2. Apply the modification
    updater(&mut updated_profile);

    let active_index = get_cached_global_settings().active_profile as usize;

    // 3. Store the modified profile. store_profile handles both flash write and cache update.
    store_profile(active_index, &updated_profile).await
}

// --- HIGH-LEVEL GLOBAL SETTINGS API ---

/// Get a reference to cached global settings
pub fn get_cached_global_settings() -> &'static GlobalSettings {
    &get_cached_app_cache().global_settings
}

/// Stores global settings to flash. Triggers cache update on success.
pub async fn store_global_settings(settings: &GlobalSettings) -> StorageResult<()> {
    // Validate before storing
    if settings.active_profile as usize >= NUM_PROFILES {
        return Err(StorageError::InvalidProfileIndex);
    }

    // Store settings to flash
    let result = store_value(StorageKey::GlobalSettings as u16, settings).await;

    if result.is_ok() {
        // Always update the cache immediately after successful flash write
        update_cache_direct_settings(settings).await;
    }
    result
}

/// Updates global settings by applying a modification function,
/// updates the in-memory cache, and then saves the result to flash.
/// This uses the single necessary clone internally for thread-safe mutation.
pub async fn update_and_store_global_settings<F>(updater: F) -> StorageResult<()>
where
    F: FnOnce(&mut GlobalSettings),
{
    // 1. Get a mutable copy of the current settings (single necessary clone).
    let mut updated_settings = get_cached_global_settings().clone();

    // 2. Apply the modification
    updater(&mut updated_settings);

    // 3. Store the modified settings. store_global_settings handles both flash write and cache update.
    store_global_settings(&updated_settings).await
}

// --- Active Profile Switching (Fixed race condition) ---

/// Change the active profile to a new index.
/// This will:
/// 1. Save the current active profile (from cache) to flash.
/// 2. Load the new profile from flash.
/// 3. Update GlobalSettings with the new index and save to flash.
/// 4. Atomically update the cache with both new settings and new profile.
pub async fn set_active_profile(new_index: u8) -> StorageResult<()> {
    if new_index as usize >= NUM_PROFILES {
        return Err(StorageError::InvalidProfileIndex);
    }

    let current_cache = get_cached_app_cache();
    let old_index = current_cache.global_settings.active_profile;

    // 1. Save the current active profile back to flash.
    store_profile(old_index as usize, &current_cache.active_profile).await?;

    // 2. Load the new profile BEFORE updating settings (avoids race condition)
    let new_profile = load_value::<Profile>(StorageKey::profile(new_index as usize))
        .await
        .unwrap_or_default();

    // 3. Create new settings with updated index
    let mut new_settings = current_cache.global_settings.clone();
    new_settings.active_profile = new_index;

    // 4. Store new settings to flash
    store_value(StorageKey::GlobalSettings as u16, &new_settings).await?;

    // 5. Create complete new cache with both updated settings and new profile
    let new_cache = AppCache {
        global_settings: new_settings,
        active_profile: new_profile,
    };

    // 6. Update cache atomically (no window where index and profile are mismatched)
    update_cache_with_data(new_cache).await;

    Ok(())
}
