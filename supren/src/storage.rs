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
use supren_core::io::{
    Active, EncoderConfig, InputConfig, RadioIOConfig, SwitchesConfig, ThreePosSwitchConfig,
    TrimButtonsConfig, TwoPosSwitchConfig, UIButtonsConfig,
};

// --- CONSTANTS AND CONFIGURATION ---
const VERSION: u16 = 1;
const FLASH_SIZE: usize = 8 * 1024 * 1024;
const STORAGE_SIZE: usize = 16 * 1024;
const STORAGE_START: u32 = (FLASH_SIZE - STORAGE_SIZE) as u32;
const STORAGE_END: u32 = FLASH_SIZE as u32;
pub const NUM_PROFILES: usize = 64;

// Maximum data size is the larger of GlobalSettings or a single Profile
const MAX_DATA_SIZE: usize = const {
    let global = GlobalSettings::POSTCARD_MAX_SIZE;
    let profile = Profile::POSTCARD_MAX_SIZE;
    if global > profile { global } else { profile }
};

// --- DRIVER GLOBALS ---
pub type StorageFlash = Flash<'static, FLASH, Async, { FLASH_SIZE }>;
pub static STORAGE: Mutex<CriticalSectionRawMutex, Option<StorageFlash>> = Mutex::new(None);

// --- DATA STRUCTURES ---
#[derive(Serialize, Deserialize, Debug, Clone, MaxSize)]
#[repr(C)]
pub struct GlobalSettings {
    pub version: u16,
    pub active_profile: u8,
    pub auto_save_interval: u8,
    pub target_fps: u16,
    pub volume: u8,
    pub startup_time_ms: u16,
    pub animation_time_ms: u16,
    pub io_config: RadioIOConfig,
}

impl GlobalSettings {
    pub const fn const_default() -> Self {
        Self {
            version: VERSION,
            active_profile: 0,
            auto_save_interval: 10,
            target_fps: 120,
            volume: 25,
            startup_time_ms: 3000,
            animation_time_ms: 2000,
            io_config: RadioIOConfig::new(
                UIButtonsConfig {
                    left: InputConfig {
                        pin: 0,
                        active: Active::Low,
                    },
                    up: InputConfig {
                        pin: 1,
                        active: Active::Low,
                    },
                    right: InputConfig {
                        pin: 2,
                        active: Active::Low,
                    },
                    down: InputConfig {
                        pin: 3,
                        active: Active::Low,
                    },
                    center: InputConfig {
                        pin: 4,
                        active: Active::Low,
                    },
                },
                EncoderConfig {
                    a: InputConfig {
                        pin: 5,
                        active: Active::Low,
                    },
                    b: InputConfig {
                        pin: 6,
                        active: Active::Low,
                    },
                },
                TrimButtonsConfig {
                    roll_up: InputConfig {
                        pin: 7,
                        active: Active::Low,
                    },
                    roll_down: InputConfig {
                        pin: 8,
                        active: Active::Low,
                    },
                    pitch_up: InputConfig {
                        pin: 9,
                        active: Active::Low,
                    },
                    pitch_down: InputConfig {
                        pin: 10,
                        active: Active::Low,
                    },
                    yaw_up: InputConfig {
                        pin: 11,
                        active: Active::Low,
                    },
                    yaw_down: InputConfig {
                        pin: 12,
                        active: Active::Low,
                    },
                    throttle_up: InputConfig {
                        pin: 13,
                        active: Active::Low,
                    },
                    throttle_down: InputConfig {
                        pin: 14,
                        active: Active::Low,
                    },
                },
                SwitchesConfig {
                    two_pos: [
                        TwoPosSwitchConfig {
                            pin: InputConfig {
                                pin: 15,
                                active: Active::Low,
                            },
                        },
                        TwoPosSwitchConfig {
                            pin: InputConfig {
                                pin: 16,
                                active: Active::Low,
                            },
                        },
                        TwoPosSwitchConfig {
                            pin: InputConfig {
                                pin: 17,
                                active: Active::Low,
                            },
                        },
                        TwoPosSwitchConfig {
                            pin: InputConfig {
                                pin: 18,
                                active: Active::Low,
                            },
                        },
                    ],
                    three_pos: [
                        ThreePosSwitchConfig {
                            high: InputConfig {
                                pin: 19,
                                active: Active::Low,
                            },
                            low: InputConfig {
                                pin: 20,
                                active: Active::Low,
                            },
                        },
                        ThreePosSwitchConfig {
                            high: InputConfig {
                                pin: 21,
                                active: Active::Low,
                            },
                            low: InputConfig {
                                pin: 22,
                                active: Active::Low,
                            },
                        },
                        ThreePosSwitchConfig {
                            high: InputConfig {
                                pin: 23,
                                active: Active::Low,
                            },
                            low: InputConfig {
                                pin: 24,
                                active: Active::Low,
                            },
                        },
                        ThreePosSwitchConfig {
                            high: InputConfig {
                                pin: 25,
                                active: Active::Low,
                            },
                            low: InputConfig {
                                pin: 26,
                                active: Active::Low,
                            },
                        },
                    ],
                },
            ),
        }
    }
}

impl Default for GlobalSettings {
    fn default() -> Self {
        Self::const_default()
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, MaxSize)]
#[repr(C)]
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

// The unified, typed cache structure (Only active profile is loaded)
#[derive(Debug, Clone)]
pub struct AppCache {
    pub global_settings: GlobalSettings,
    pub active_profile: Profile,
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

// --- STORAGE KEYS ---
#[repr(u16)]
pub enum StorageKey {
    GlobalSettings = 1,
    ProfilesStart = 2,
    ProfilesEnd = 65,
}

impl StorageKey {
    pub const fn profile(index: usize) -> u16 {
        if index >= NUM_PROFILES {
            Self::ProfilesEnd as u16
        } else {
            (Self::ProfilesStart as u16) + (index as u16)
        }
    }
    // Other StorageKey methods omitted for brevity...
}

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

    unsafe {
        let current_ptr = ACTIVE_CACHE_PTR.load(Ordering::Acquire);
        let inactive_ptr = if current_ptr == (&raw const CACHE_BUFFER_A as *const _ as usize) {
            &raw mut CACHE_BUFFER_B as *mut AppCache
        } else {
            &raw mut CACHE_BUFFER_A as *mut AppCache
        };

        ptr::write_volatile(inactive_ptr, new_cache);
        ACTIVE_CACHE_PTR.store(inactive_ptr as usize, Ordering::Release);
    }

    CACHE_UPDATE_COUNT.fetch_add(1, Ordering::Relaxed);
}

// Internal cache update for GlobalSettings only
async fn update_cache_direct_settings(new_settings: &GlobalSettings) {
    let _guard = WRITE_MUTEX.lock().await;

    unsafe {
        let current_ptr = ACTIVE_CACHE_PTR.load(Ordering::Acquire);
        let inactive_ptr = if current_ptr == (&raw const CACHE_BUFFER_A as *const _ as usize) {
            &raw mut CACHE_BUFFER_B as *mut AppCache
        } else {
            &raw mut CACHE_BUFFER_A as *mut AppCache
        };

        // Copy current cache to inactive buffer first
        ptr::copy_nonoverlapping(current_ptr as *const AppCache, inactive_ptr, 1);

        // Update just the global settings
        (*inactive_ptr).global_settings = new_settings.clone();

        ACTIVE_CACHE_PTR.store(inactive_ptr as usize, Ordering::Release);
    }

    CACHE_UPDATE_COUNT.fetch_add(1, Ordering::Relaxed);
}

// Internal cache update for the ACTIVE profile only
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

// --- LOW-LEVEL STORAGE API (Writes to Flash) ---

// Generic store function, but does not handle cache updates
pub async fn store_value<T>(key: u16, value: &T) -> Result<(), ()>
where
    T: Serialize,
{
    let mut storage = STORAGE.lock().await;
    if let Some(flash) = storage.as_mut() {
        let mut buffer = [0u8; MAX_DATA_SIZE];
        let bytes: &[u8] = to_slice(value, &mut buffer).map_err(|_| ())?;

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
        .map_err(|_| ())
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
pub async fn store_profile(index: usize, profile: &Profile) -> Result<(), ()> {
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
pub async fn update_and_store_active_profile<F>(updater: F) -> Result<(), ()>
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
pub async fn store_global_settings(settings: &GlobalSettings) -> Result<(), ()> {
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
pub async fn update_and_store_global_settings<F>(updater: F) -> Result<(), ()>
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

// --- Active Profile Switching (Uses the new helpers) ---

/// Change the active profile to a new index.
/// This will:
/// 1. Save the current active profile (from cache) to flash.
/// 2. Update and save GlobalSettings with the new index.
/// 3. Load the new profile and refresh the AppCache.
pub async fn set_active_profile(new_index: u8) -> Result<(), ()> {
    if new_index as usize >= NUM_PROFILES {
        return Err(()); // Invalid profile index
    }

    let current_cache = get_cached_app_cache();
    let old_index = current_cache.global_settings.active_profile;

    // 1. Save the current active profile back to flash.
    store_profile(old_index as usize, &current_cache.active_profile).await?;

    // 2. Update and save new global settings (this updates the cache with the new index)
    update_and_store_global_settings(|settings| {
        settings.active_profile = new_index;
    })
    .await?;

    // 3. Load the new profile and refresh the cache completely to swap the profile in.
    refresh_cache().await;

    Ok(())
}
