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

const VERSION: u16 = 1;

// ---------- Flash configuration and Driver Global ----------
const FLASH_SIZE: usize = 8 * 1024 * 1024;
const STORAGE_SIZE: usize = 16 * 1024;
const STORAGE_START: u32 = (FLASH_SIZE - STORAGE_SIZE) as u32;
const STORAGE_END: u32 = FLASH_SIZE as u32;

pub type StorageFlash = Flash<'static, FLASH, Async, { FLASH_SIZE }>;
pub static STORAGE: Mutex<CriticalSectionRawMutex, Option<StorageFlash>> = Mutex::new(None);

// ---------- Data structures (Unchanged) ----------
#[derive(Serialize, Deserialize, Debug, Clone, MaxSize)]
pub struct GlobalSettings {
    pub version: u16,
    pub active_profile: u8,
    pub auto_save_interval: u8,
    pub target_fps: u16,
    pub volume: u8,
}

impl GlobalSettings {
    pub const fn const_default() -> Self {
        Self {
            version: VERSION,
            active_profile: 0,
            auto_save_interval: 10,
            target_fps: 120,
            volume: 25,
        }
    }
}

impl Default for GlobalSettings {
    fn default() -> Self {
        Self::const_default()
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, MaxSize)]
pub struct Profile {
    pub name: [u8; 16],
    pub counter: u32,
    pub brightness: u8,
    pub contrast: u8,
    pub gamma: f32,
    pub pixel_clock: u32,
}

impl Profile {
    pub const fn const_default() -> Self {
        Self {
            name: [0; 16],
            counter: 0,
            brightness: 0,
            contrast: 0,
            gamma: 0.0,
            pixel_clock: 0,
        }
    }
}

impl Default for Profile {
    fn default() -> Self {
        Self::const_default()
    }
}

pub const NUM_PROFILES: usize = 64;

// The unified, typed cache structure for the reader
#[derive(Debug, Clone)]
pub struct AppCache {
    pub global_settings: GlobalSettings,
    pub active_profile: Profile, // Only the currently active profile is cached
}

impl AppCache {
    pub const fn const_default() -> Self {
        Self {
            global_settings: GlobalSettings::const_default(),
            active_profile: Profile::const_default(),
        }
    }
}

impl Default for AppCache {
    fn default() -> Self {
        AppCache::const_default()
    }
}

#[repr(u16)]
pub enum StorageKey {
    GlobalSettings = 1,
    // Reserve 2-65 for profiles
    ProfilesStart = 2,
    ProfilesEnd = 65,
}

impl StorageKey {
    pub const fn profile(index: usize) -> u16 {
        if index > NUM_PROFILES {
            // Use the end marker key to signal an out-of-bounds index key
            Self::ProfilesEnd as u16
        } else {
            (Self::ProfilesStart as u16) + (index as u16)
        }
    }

    pub const fn is_profile_key(key: u16) -> bool {
        key >= Self::ProfilesStart as u16 && key <= Self::ProfilesEnd as u16
    }

    pub const fn profile_index_from_key(key: u16) -> Option<usize> {
        if Self::is_profile_key(key) {
            Some((key - Self::ProfilesStart as u16) as usize)
        } else {
            None
        }
    }
}

// Maximum data size is the larger of GlobalSettings or a single Profile (Unchanged)
const MAX_DATA_SIZE: usize = const {
    let global = GlobalSettings::POSTCARD_MAX_SIZE;
    let profile = Profile::POSTCARD_MAX_SIZE;
    if global > profile { global } else { profile }
};

// Helper trait for flash storage (Unchanged)
pub trait CachedData: Serialize + for<'de> Deserialize<'de> + Sized + Default {
    const KEY: u16;
}

impl CachedData for GlobalSettings {
    const KEY: u16 = StorageKey::GlobalSettings as u16;
}

impl CachedData for Profile {
    const KEY: u16 = 0; // Key determined at runtime for profiles
}

// ---------- Caching & Synchronization Globals (Double Buffer - Unchanged) ----------

static mut CACHE_BUFFER_A: AppCache = AppCache::const_default();
static mut CACHE_BUFFER_B: AppCache = AppCache::const_default();

pub static ACTIVE_CACHE_PTR: AtomicUsize = AtomicUsize::new(0);
static WRITE_MUTEX: Mutex<CriticalSectionRawMutex, ()> = Mutex::new(());
pub static CACHE_UPDATE_COUNT: AtomicUsize = AtomicUsize::new(0);

// ---------- Initialization ----------
pub async fn init_storage<D>(flash_peripheral: Peri<'static, FLASH>, dma: Peri<'static, D>)
where
    D: dma::Channel + 'static,
{
    // Flash driver with DMA for async operations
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

// Helper function to load the active profile based on a given GlobalSettings
async fn load_active_profile(settings: &GlobalSettings) -> Profile {
    let index = settings.active_profile as usize;

    if index >= NUM_PROFILES {
        // If the index is invalid, load profile 0 and fix the settings
        let mut fixed_settings = settings.clone();
        fixed_settings.active_profile = 0;
        store_global_settings(&fixed_settings).await.ok(); // Fix in flash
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

// Internal helper to perform the actual cache update with proper memory ordering (Unchanged)
async fn update_cache_with_data(new_cache: AppCache) {
    let _guard = WRITE_MUTEX.lock().await;

    unsafe {
        let current_ptr = ACTIVE_CACHE_PTR.load(Ordering::Acquire);

        // Determine the inactive buffer (the one to update)
        let inactive_ptr = if current_ptr == (&raw const CACHE_BUFFER_A as *const _ as usize) {
            &raw mut CACHE_BUFFER_B as *mut AppCache
        } else {
            &raw mut CACHE_BUFFER_A as *mut AppCache
        };

        // Write the new data to the inactive buffer
        ptr::write_volatile(inactive_ptr, new_cache);

        // Swap the atomic pointer to the newly updated buffer with Release ordering
        ACTIVE_CACHE_PTR.store(inactive_ptr as usize, Ordering::Release);
    }

    CACHE_UPDATE_COUNT.fetch_add(1, Ordering::Relaxed);
}

// Direct cache update for global settings - modifies cache without reloading from flash
async fn update_cache_direct_settings(
    new_settings: &GlobalSettings,
    new_profile: Option<&Profile>,
) {
    let _guard = WRITE_MUTEX.lock().await;

    unsafe {
        let current_ptr = ACTIVE_CACHE_PTR.load(Ordering::Acquire);

        // Determine the inactive buffer
        let inactive_ptr = if current_ptr == (&raw const CACHE_BUFFER_A as *const _ as usize) {
            &raw mut CACHE_BUFFER_B as *mut AppCache
        } else {
            &raw mut CACHE_BUFFER_A as *mut AppCache
        };

        // Copy current cache to inactive buffer first
        ptr::copy_nonoverlapping(current_ptr as *const AppCache, inactive_ptr, 1);

        // Update the global settings
        (*inactive_ptr).global_settings = new_settings.clone();

        // Update the profile if one was provided (e.g., when changing the active profile)
        if let Some(profile) = new_profile {
            (*inactive_ptr).active_profile = profile.clone();
        }

        // Swap with Release ordering
        ACTIVE_CACHE_PTR.store(inactive_ptr as usize, Ordering::Release);
    }

    CACHE_UPDATE_COUNT.fetch_add(1, Ordering::Relaxed);
}

// Direct cache update for the ACTIVE profile
async fn update_active_profile_in_cache(profile: &Profile) {
    let _guard = WRITE_MUTEX.lock().await;

    unsafe {
        let current_ptr = ACTIVE_CACHE_PTR.load(Ordering::Acquire);
        let inactive_ptr = if current_ptr == (&raw const CACHE_BUFFER_A as *const _ as usize) {
            &raw mut CACHE_BUFFER_B as *mut AppCache
        } else {
            &raw mut CACHE_BUFFER_A as *mut AppCache
        };

        // Copy entire cache
        ptr::copy_nonoverlapping(current_ptr as *const AppCache, inactive_ptr, 1);

        // Update just the active profile
        (*inactive_ptr).active_profile = profile.clone();

        ACTIVE_CACHE_PTR.store(inactive_ptr as usize, Ordering::Release);
    }

    CACHE_UPDATE_COUNT.fetch_add(1, Ordering::Relaxed);
}

// ---------- Storage API (Unchanged logic, minor fix on T: CachedData) ----------
pub async fn store_value<T>(key: u16, value: &T) -> Result<(), ()>
where
    T: Serialize + CachedData, // Changed to only require Serialize+CachedData
{
    let mut storage = STORAGE.lock().await;
    if let Some(flash) = storage.as_mut() {
        let mut buffer = [0u8; MAX_DATA_SIZE];
        let bytes: &[u8] = to_slice(value, &mut buffer).map_err(|_| ())?;

        // Create a separate workspace buffer to avoid conflicts
        let mut workspace_buffer = [0u8; MAX_DATA_SIZE];
        let mut cache = NoCache::new();

        let result = map::store_item(
            flash,
            STORAGE_START..STORAGE_END,
            &mut cache,
            &mut workspace_buffer,
            &key,
            &bytes,
        )
        .await;

        if result.is_ok() {
            // Direct cache update for global settings
            if key == StorageKey::GlobalSettings as u16 {
                if let Ok(settings) = from_bytes::<GlobalSettings>(bytes) {
                    // Update cache with the new global settings
                    update_cache_direct_settings(&settings, None).await;
                }
            }
        }

        result.map_err(|_| ())
    } else {
        Err(())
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

// --- ZERO-COST READER API (Unchanged) ---
pub fn get_cached_app_cache() -> &'static AppCache {
    let ptr_usize = ACTIVE_CACHE_PTR.load(Ordering::Acquire);
    let ptr = ptr_usize as *const AppCache;
    unsafe { &*ptr }
}

pub fn cache_version() -> usize {
    CACHE_UPDATE_COUNT.load(Ordering::Relaxed)
}

// ---------- Profile helpers (Refactored) ----------

/// Get a reference to the currently active cached profile
pub fn get_cached_active_profile() -> &'static Profile {
    &get_cached_app_cache().active_profile
}

/// Store a single profile at the given index.
/// If the index is the active one, it also updates the cache.
pub async fn store_profile(index: usize, profile: &Profile) -> Result<(), ()> {
    let key = StorageKey::profile(index);

    let mut storage = STORAGE.lock().await;
    if let Some(flash) = storage.as_mut() {
        let mut buffer = [0u8; MAX_DATA_SIZE];
        let bytes: &[u8] = to_slice(profile, &mut buffer).map_err(|_| ())?;

        let mut workspace = [0u8; MAX_DATA_SIZE];
        let mut cache = NoCache::new();

        let result = map::store_item(
            flash,
            STORAGE_START..STORAGE_END,
            &mut cache,
            &mut workspace,
            &key,
            &bytes,
        )
        .await;

        if result.is_ok() {
            let active_index = get_cached_app_cache().global_settings.active_profile as usize;
            if index == active_index {
                // Only update the in-memory cache if the stored profile is the active one
                update_active_profile_in_cache(profile).await;
            }
        }

        result.map_err(|_| ())
    } else {
        Err(())
    }
}

/// Change the active profile to a new index.
/// This will:
/// 1. Save the current active profile (if it was modified).
/// 2. Update `GlobalSettings` with the new `active_profile` index and save it to flash.
/// 3. Load the new profile from flash.
/// 4. Update the in-memory cache with the new settings and new active profile.
pub async fn set_active_profile(new_index: u8) -> Result<(), ()> {
    if new_index as usize >= NUM_PROFILES {
        return Err(()); // Invalid profile index
    }

    let current_cache = get_cached_app_cache();
    let old_index = current_cache.global_settings.active_profile;

    // 1. Save the current active profile back to flash (if needed)
    // NOTE: This assumes consumers handle dirty state logic. For simplicity here, we always save.
    // If you add a 'dirty' flag to AppCache, you can save conditionally.
    // For now, let's just save whatever is in the cache as the old profile.
    store_profile(old_index as usize, &current_cache.active_profile).await?;

    // 2. Create and store new global settings
    let mut new_settings = current_cache.global_settings.clone();
    new_settings.active_profile = new_index;

    // 3. Load the new profile from flash
    let new_profile = load_value::<Profile>(StorageKey::profile(new_index as usize))
        .await
        .unwrap_or_default();

    // 4. Store the new settings to flash. This will trigger the cache update logic.
    // The cache update logic for GlobalSettings (in store_value) is modified
    // to also include the new profile in the cache update if provided.
    // To do this right, we need a dedicated function. Let's use `update_cache_direct_settings`
    // with the new profile.

    let key = StorageKey::GlobalSettings as u16;

    let mut storage = STORAGE.lock().await;
    if let Some(flash) = storage.as_mut() {
        let mut buffer = [0u8; MAX_DATA_SIZE];
        let bytes: &[u8] = to_slice(&new_settings, &mut buffer).map_err(|_| ())?;

        let mut workspace_buffer = [0u8; MAX_DATA_SIZE];
        let mut cache = NoCache::new();

        let result = map::store_item(
            flash,
            STORAGE_START..STORAGE_END,
            &mut cache,
            &mut workspace_buffer,
            &key,
            &bytes,
        )
        .await;

        if result.is_ok() {
            // Update cache with the new global settings AND the new active profile
            update_cache_direct_settings(&new_settings, Some(&new_profile)).await;
        }

        result.map_err(|_| ())
    } else {
        Err(())
    }
}

// ---------- Global settings helpers (Unchanged) ----------
pub fn get_cached_global_settings() -> &'static GlobalSettings {
    &get_cached_app_cache().global_settings
}

/// Store global settings (now uses the single-setting update logic)
pub async fn store_global_settings(settings: &GlobalSettings) -> Result<(), ()> {
    store_value(StorageKey::GlobalSettings as u16, settings).await
}

// The old `update_profiles` is now obsolete since we only deal with one at a time.
// Instead, use `set_active_profile` to switch, and `store_profile` to save the active one.
// You might want an `update_active_profile` that modifies the cached one and calls `store_profile`.
