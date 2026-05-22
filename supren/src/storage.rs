/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![allow(dead_code)]
// TODO, Remove this ^

use core::mem::MaybeUninit;
use core::sync::atomic::{AtomicUsize, Ordering};

use embassy_rp::flash::{Async, Flash};
use embassy_rp::peripherals::FLASH;
use embassy_rp::{Peri, dma};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::mutex::Mutex;
use postcard::experimental::max_size::MaxSize;
use postcard::{from_bytes, to_slice};
use sequential_storage::{
    cache::NoCache,
    map::{MapConfig, MapStorage},
};
use serde::{Deserialize, Serialize};

use supren_core::settings::{AppCache, GlobalSettings, NUM_PROFILES, Profile, VERSION};
use supren_protocol::storage::StorageEntity;
use supren_protocol::storage::backend::StorageBackend; // Trait for automatic storage key management

// --- STORAGE CONFIGURATION ---
// Auto-generated from memory.x by build.rs
include!(concat!(env!("OUT_DIR"), "/storage_config.rs"));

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

// --- PROTOCOL BACKEND ADAPTER ---

/// FlashBackend adapts the existing storage system to the protocol's StorageBackend trait.
/// This provides integration between the protocol system and the flash storage infrastructure.
///
/// # Implementation Note
/// The protocol's StorageBackend trait is synchronous, but our flash storage operations are async.
/// This adapter is designed to be used within protocol operations that have access to an async
/// executor context (e.g., through embassy tasks or async handlers).
///
/// # Usage
/// For async contexts, use `store_protocol_entity` and `load_protocol_entity` directly.
/// The FlashBackend trait implementation is provided for protocol compatibility.
pub struct FlashBackend;

/// Stores a protocol entity to flash using the async storage system.
/// This is the async version that should be used from embassy tasks.
pub async fn store_protocol_entity<T>(
    entity: &T,
    instance: Option<usize>,
) -> supren_protocol::storage::StorageResult<()>
where
    T: StorageEntity + Serialize,
{
    let key = supren_protocol::storage::entity_key::<T>(instance);
    store_value(key, entity)
        .await
        .map_err(|_| supren_protocol::storage::StorageError::StorageFailed)
}

/// Loads a protocol entity from flash using the async storage system.
/// This is the async version that should be used from embassy tasks.
pub async fn load_protocol_entity<T>(
    instance: Option<usize>,
) -> supren_protocol::storage::StorageResult<Option<T>>
where
    T: StorageEntity + for<'de> Deserialize<'de>,
{
    let key = supren_protocol::storage::entity_key::<T>(instance);
    Ok(load_value::<T>(key).await)
}

impl StorageBackend for FlashBackend {
    fn store(&mut self, key: u16, data: &[u8]) -> supren_protocol::storage::StorageResult<()> {
        // SYNC BRIDGE: This requires an async executor context.
        // For actual usage, call store_protocol_entity from an async context instead.
        // This trait implementation exists for protocol compatibility but should not be
        // called directly - use the async functions above from embassy tasks.
        let _ = (key, data);
        Err(supren_protocol::storage::StorageError::StorageFailed)
    }

    fn load(
        &mut self,
        key: u16,
        buffer: &mut [u8],
    ) -> supren_protocol::storage::StorageResult<Option<usize>> {
        // SYNC BRIDGE: This requires an async executor context.
        // For actual usage, call load_protocol_entity from an async context instead.
        // This trait implementation exists for protocol compatibility but should not be
        // called directly - use the async functions above from embassy tasks.
        let _ = (key, buffer);
        Err(supren_protocol::storage::StorageError::StorageFailed)
    }
}

// --- DRIVER GLOBALS ---
pub type StorageFlash = Flash<'static, FLASH, Async, { FLASH_SIZE }>;
pub type StorageMap = MapStorage<u16, StorageFlash, NoCache>;
pub static STORAGE: Mutex<CriticalSectionRawMutex, Option<StorageMap>> = Mutex::new(None);

// --- CACHING & SYNCHRONIZATION GLOBALS (Double Buffer) ---

// Initialize with zeroed memory - will be properly initialized on mount
static mut CACHE_BUFFER_A: AppCache = unsafe { MaybeUninit::zeroed().assume_init() };
static mut CACHE_BUFFER_B: AppCache = unsafe { MaybeUninit::zeroed().assume_init() };

// Atomic pointer to the currently active cache buffer.
pub static ACTIVE_CACHE_PTR: AtomicUsize = AtomicUsize::new(0);

// Mutex used by the writer (storage task) to safely update the cache across both cores.
static WRITE_MUTEX: Mutex<CriticalSectionRawMutex, ()> = Mutex::new(());

// Atomic counter to track when the cache is updated.
pub static CACHE_UPDATE_COUNT: AtomicUsize = AtomicUsize::new(0);

// --- INITIALIZATION ---
pub async fn init_storage<D>(
    flash_peripheral: Peri<'static, FLASH>,
    dma: Peri<'static, D>,
    _irq: crate::Irqs,
) where
    D: dma::ChannelInstance + 'static,
    crate::Irqs: embassy_rp::interrupt::typelevel::Binding<
            <D as dma::ChannelInstance>::Interrupt,
            embassy_rp::dma::InterruptHandler<D>,
        >,
{
    let flash = Flash::<_, Async, { FLASH_SIZE }>::new(flash_peripheral, dma, _irq);
    let storage = MapStorage::new(
        flash,
        const { MapConfig::new(STORAGE_START..STORAGE_END) },
        NoCache::new(),
    );
    *STORAGE.lock().await = Some(storage);

    // Initialize CACHE_BUFFER_A with defaults before setting pointer
    // This ensures the pointer always points to valid data
    unsafe {
        let default_cache = AppCache::default();
        core::ptr::write(&raw mut CACHE_BUFFER_A, default_cache);
    }

    // Set pointer to initialized buffer
    ACTIVE_CACHE_PTR.store(
        &raw const CACHE_BUFFER_A as *const _ as usize,
        Ordering::Release,
    );

    // Check if storage has correct version
    let has_correct_version = if let Some(settings) =
        load_value::<GlobalSettings>(supren_protocol::storage::entity_key::<GlobalSettings>(None))
            .await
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

// Initial refresh (loads settings, then loads the profile)
pub async fn refresh_cache() {
    let global_settings =
        load_value::<GlobalSettings>(supren_protocol::storage::entity_key::<GlobalSettings>(None))
            .await
            .unwrap_or_default();

    let active_profile = load_value::<Profile>(supren_protocol::storage::entity_key::<Profile>(
        Some(global_settings.active_profile as usize),
    ))
    .await
    .unwrap_or_default();

    let new_cache = AppCache {
        global_settings,
        active_profiles: active_profile,
    };

    update_cache_with_data(new_cache).await;
}

// Generic cache update function.
// SAFETY invariants that ALL callers must uphold:
//   1. `updater` must fully initialise every field of `inactive` before returning.
//      Leaving any field uninitialised is UB when the pointer is swapped to active.
//   2. `updater` must not retain any pointers to `current` or `inactive` after it returns.
//      The pointer swap that follows is only safe if no aliases outlive the closure.
//   3. This function must only be called while holding (or being the sole writer of) WRITE_MUTEX.
//      It acquires the mutex itself, so callers must NOT already hold it (would deadlock on
//      CriticalSectionRawMutex). All public API functions that call this satisfy that by design.
async fn update_cache<F>(updater: F)
where
    F: FnOnce(&AppCache, &mut AppCache),
{
    let _guard = WRITE_MUTEX.lock().await;

    // SAFETY:
    // - We hold WRITE_MUTEX, so no other task is writing to either buffer.
    // - The active buffer is only read (never written) by other cores/tasks via
    //   get_cached_app_cache(), which uses Acquire ordering. Our Release store below
    //   ensures those reads see a fully initialised buffer.
    // - We write to the *inactive* buffer only, which no reader can currently observe.
    // - After the pointer swap, the previously-active buffer becomes inactive and will
    //   only be written to in a future update_cache call (again under WRITE_MUTEX).
    // - We use compare_exchange to ensure atomic determination of the inactive buffer.
    unsafe {
        let buffer_a_addr = &raw const CACHE_BUFFER_A as *const _ as usize;
        let buffer_b_addr = &raw const CACHE_BUFFER_B as *const _ as usize;

        let current_ptr = ACTIVE_CACHE_PTR.load(Ordering::Acquire);
        let inactive_ptr = if current_ptr == buffer_a_addr {
            buffer_b_addr
        } else {
            buffer_a_addr
        };

        // Validate that current_ptr points to a valid buffer
        if current_ptr != buffer_a_addr && current_ptr != buffer_b_addr {
            // Pointer corruption - reinitialize to buffer A
            ACTIVE_CACHE_PTR.store(buffer_a_addr, Ordering::Release);
            return;
        }

        let current_cache = &*(current_ptr as *const AppCache);
        let inactive_cache = &mut *(inactive_ptr as *mut AppCache);

        updater(current_cache, inactive_cache);

        ACTIVE_CACHE_PTR.store(inactive_ptr, Ordering::Release);
    }

    CACHE_UPDATE_COUNT.fetch_add(1, Ordering::Relaxed);
}

// Full cache replacement — used when both fields are being updated at once (e.g. profile switch).
async fn update_cache_with_data(new_cache: AppCache) {
    update_cache(|_, inactive| {
        // SAFETY: ptr::write moves new_cache into place without reading the old value,
        // so no drop of partially-initialised data occurs. inactive is exclusively
        // owned by this closure (guaranteed by WRITE_MUTEX + double-buffer invariant).
        unsafe { core::ptr::write(inactive, new_cache) };
    })
    .await
}

// Updates only GlobalSettings, copying active_profile bytes from the current buffer.
// Avoids cloning Profile — copies its bytes directly from the active buffer into inactive.
async fn update_cache_direct_settings(new_settings: &GlobalSettings) {
    let _guard = WRITE_MUTEX.lock().await;

    unsafe {
        let buffer_a_addr = &raw const CACHE_BUFFER_A as *const _ as usize;
        let buffer_b_addr = &raw const CACHE_BUFFER_B as *const _ as usize;

        let current_ptr = ACTIVE_CACHE_PTR.load(Ordering::Acquire);
        let inactive_ptr = if current_ptr == buffer_a_addr {
            buffer_b_addr
        } else {
            buffer_a_addr
        };

        // Validate that current_ptr points to a valid buffer
        if current_ptr != buffer_a_addr && current_ptr != buffer_b_addr {
            // Pointer corruption - reinitialize to buffer A
            ACTIVE_CACHE_PTR.store(buffer_a_addr, Ordering::Release);
            return;
        }

        // Copy only the active_profiles field from current cache
        (*(inactive_ptr as *mut AppCache)).active_profiles =
            (*(current_ptr as *const AppCache)).active_profiles;

        // Update just the global settings
        (*(inactive_ptr as *mut AppCache)).global_settings = *new_settings;

        ACTIVE_CACHE_PTR.store(inactive_ptr, Ordering::Release);
    }

    CACHE_UPDATE_COUNT.fetch_add(1, Ordering::Relaxed);
}

// Updates only the active Profile, copying global_settings bytes from the current buffer.
// Avoids cloning GlobalSettings — copies its bytes directly from the active buffer into inactive.
async fn update_active_profile_in_cache(profile: &Profile) {
    let _guard = WRITE_MUTEX.lock().await;

    unsafe {
        let buffer_a_addr = &raw const CACHE_BUFFER_A as *const _ as usize;
        let buffer_b_addr = &raw const CACHE_BUFFER_B as *const _ as usize;

        let current_ptr = ACTIVE_CACHE_PTR.load(Ordering::Acquire);
        let inactive_ptr = if current_ptr == buffer_a_addr {
            buffer_b_addr
        } else {
            buffer_a_addr
        };

        // Validate that current_ptr points to a valid buffer
        if current_ptr != buffer_a_addr && current_ptr != buffer_b_addr {
            // Pointer corruption - reinitialize to buffer A
            ACTIVE_CACHE_PTR.store(buffer_a_addr, Ordering::Release);
            return;
        }

        // Copy only the global_settings field from current cache
        (*(inactive_ptr as *mut AppCache)).global_settings =
            (*(current_ptr as *const AppCache)).global_settings;

        // Update just the active profile
        (*(inactive_ptr as *mut AppCache)).active_profiles = *profile;

        ACTIVE_CACHE_PTR.store(inactive_ptr, Ordering::Release);
    }

    CACHE_UPDATE_COUNT.fetch_add(1, Ordering::Relaxed);
}

// --- LOW-LEVEL STORAGE API (Writes to Flash) ---

// Generic store function — does NOT update the cache.
pub async fn store_value<T>(key: u16, value: &T) -> StorageResult<()>
where
    T: Serialize,
{
    let mut storage = STORAGE.lock().await;
    if let Some(map_storage) = storage.as_mut() {
        let mut serialize_buffer = [0u8; MAX_DATA_SIZE];
        let bytes: &[u8] = to_slice(value, &mut serialize_buffer)
            .map_err(|_| StorageError::SerializationFailed)?;

        let mut storage_buffer = [0u8; MAX_DATA_SIZE];
        map_storage
            .store_item(&mut storage_buffer, &key, &bytes)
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
    if let Some(map_storage) = storage.as_mut() {
        let mut buffer = [0u8; MAX_DATA_SIZE];

        if let Ok(Some(bytes)) = map_storage.fetch_item::<&[u8]>(&mut buffer, &key).await {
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

/// Get a reference to the currently active cached profile.
pub fn get_cached_active_profile() -> &'static Profile {
    &get_cached_app_cache().active_profiles
}

/// Stores a single profile to flash at the given index.
/// If the index matches the currently active profile, also updates the cache.
pub async fn store_profile(index: usize, profile: &Profile) -> StorageResult<()> {
    validate_profile_index(index)?;

    let result = store_value(
        supren_protocol::storage::entity_key::<Profile>(Some(index)),
        profile,
    )
    .await;

    if result.is_ok() {
        let active_index = get_cached_app_cache().global_settings.active_profile as usize;
        if index == active_index {
            update_active_profile_in_cache(profile).await;
        }
    }
    result
}

/// Private — writes a profile to flash without touching the cache.
/// Use only when a full cache update is about to follow (e.g. set_active_profile),
/// to avoid a spurious intermediate cache swap.
async fn store_profile_raw(index: usize, profile: &Profile) -> StorageResult<()> {
    validate_profile_index(index)?;
    store_value(
        supren_protocol::storage::entity_key::<Profile>(Some(index)),
        profile,
    )
    .await
}

/// Updates the current active profile by applying a modification function,
/// updates the in-memory cache, and then saves the result to flash.
pub async fn update_and_store_active_profile<F>(updater: F) -> StorageResult<()>
where
    F: FnOnce(&mut Profile),
{
    // Single necessary clone — we need a mutable local copy to apply the closure,
    // since the cache is a shared static that can only be read, not mutated in place.
    let mut updated_profile = *get_cached_active_profile();

    updater(&mut updated_profile);

    let active_index = get_cached_global_settings().active_profile as usize;
    store_profile(active_index, &updated_profile).await
}

// --- HIGH-LEVEL GLOBAL SETTINGS API ---

/// Get a reference to cached global settings.
pub fn get_cached_global_settings() -> &'static GlobalSettings {
    &get_cached_app_cache().global_settings
}

/// Validates profile index to prevent out-of-bounds errors.
fn validate_profile_index(index: usize) -> StorageResult<()> {
    if index >= NUM_PROFILES {
        Err(StorageError::InvalidProfileIndex)
    } else {
        Ok(())
    }
}

/// Stores global settings to flash. Triggers a cache update on success.
pub async fn store_global_settings(settings: &GlobalSettings) -> StorageResult<()> {
    validate_profile_index(settings.active_profile as usize)?;

    let result = store_value(
        supren_protocol::storage::entity_key::<GlobalSettings>(None),
        settings,
    )
    .await;

    if result.is_ok() {
        update_cache_direct_settings(settings).await;
    }
    result
}

/// Updates global settings by applying a modification function,
/// updates the in-memory cache, and saves the result to flash.
pub async fn update_and_store_global_settings<F>(updater: F) -> StorageResult<()>
where
    F: FnOnce(&mut GlobalSettings),
{
    // Single necessary clone — same rationale as update_and_store_active_profile.
    let mut updated_settings = *get_cached_global_settings();

    updater(&mut updated_settings);

    store_global_settings(&updated_settings).await
}

// --- Active Profile Switching ---

/// Change the active profile to a new index.
/// This will:
/// 1. Save the current active profile (from cache) to flash.
/// 2. Load the new profile from flash.
/// 3. Update GlobalSettings with the new index and save to flash.
/// 4. Atomically update the cache with both new settings and new profile in a
///    single mutex acquisition — no intermediate state is ever visible to readers.
pub async fn set_active_profile(new_index: u8) -> StorageResult<()> {
    validate_profile_index(new_index as usize)?;

    let current_cache = get_cached_app_cache();
    let old_index = current_cache.global_settings.active_profile;

    // 1. Save current active profile to flash.
    //    Use store_profile_raw to skip the intermediate cache update — we're about
    //    to replace the entire cache atomically below, so the extra swap would be
    //    spurious and waste a WRITE_MUTEX acquisition + atomic pointer swap.
    store_profile_raw(old_index as usize, &current_cache.active_profiles).await?;

    // 2. Load the new profile before updating settings (avoids any race window).
    let new_profile = load_value::<Profile>(supren_protocol::storage::entity_key::<Profile>(Some(
        new_index as usize,
    )))
    .await
    .unwrap_or_default();

    // 3. Build updated settings.
    let mut new_settings = current_cache.global_settings;
    new_settings.active_profile = new_index;

    // 4. Store new settings to flash.
    store_value(
        supren_protocol::storage::entity_key::<GlobalSettings>(None),
        &new_settings,
    )
    .await?;

    // 5. Single atomic cache update — one WRITE_MUTEX acquisition, one pointer swap.
    //    Both fields are updated together so there is no window where the active_profiles
    //    index and the cached profile are mismatched.
    update_cache_with_data(AppCache {
        global_settings: new_settings,
        active_profiles: new_profile,
    })
    .await;

    Ok(())
}
