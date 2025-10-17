// #![allow(incomplete_features)]

use embassy_rp::{dma, Peri};
use embassy_rp::flash::{Async, Flash};
use embassy_rp::peripherals::FLASH;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::mutex::Mutex;
use sequential_storage::{cache::NoCache, map};
use serde::{Serialize, Deserialize};
use postcard::{from_bytes, to_slice};
use core::ptr;
use core::sync::atomic::{AtomicUsize, Ordering};

// ---------- Flash configuration and Driver Global ----------
const FLASH_SIZE: usize = 8 * 1024 * 1024;
const STORAGE_SIZE: usize = 16 * 1024;
const STORAGE_START: u32 = (FLASH_SIZE - STORAGE_SIZE) as u32;
const STORAGE_END: u32 = FLASH_SIZE as u32;

pub type StorageFlash = Flash<'static, FLASH, Async, { FLASH_SIZE }>;
pub static STORAGE: Mutex<CriticalSectionRawMutex, Option<StorageFlash>> = Mutex::new(None);

// ---------- Data structures ----------
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct GlobalSettings {
    pub active_profile: u8,
    pub auto_save_interval: u32,
    pub target_fps: u16,
    pub volume: u8,
}

impl CachedData for GlobalSettings {
    const KEY: u16 = StorageKey::GlobalSettings as u16;
    const SIZE: usize = size_of::<Self>();
    const OFFSET: usize = 0; // Starts at 0
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct Profile {
    pub name: [u8; 16],
    pub brightness: u8,
    pub contrast: u8,
    pub gamma: f32,
    pub pixel_clock: u32,
}

pub const NUM_PROFILES: usize = 4;

pub type Profiles = [Profile; NUM_PROFILES];

impl CachedData for Profiles {
    const KEY: u16 = StorageKey::Profiles as u16;
    const SIZE: usize = size_of::<Self>();
    const OFFSET: usize = GlobalSettings::OFFSET + GlobalSettings::SIZE;
}

#[repr(u16)]
pub enum StorageKey {
    GlobalSettings = 1,
    Profiles = 2,
    LastBootTime = 3,
}

// ---------- Caching & Synchronization Globals ----------
const CACHE_SIZE: usize = Profiles::OFFSET + Profiles::SIZE;

// The static RAM cache for all settings. Only updated while holding WRITE_MUTEX.
static mut CACHE_STORAGE: [u8; CACHE_SIZE] = [0u8; CACHE_SIZE];

// Mutex used by the writer (storage task) to safely update the cache across both cores.
static WRITE_MUTEX: Mutex<CriticalSectionRawMutex, ()> = Mutex::new(());

// Atomic counter to track when the cache is updated. (Zero-cost check for consumers)
pub static CACHE_UPDATE_COUNT: AtomicUsize = AtomicUsize::new(0);

// Helper trait to allow us to pass a size of a struct for use in the cache functions.
pub trait CachedData: Serialize + for<'de> Deserialize<'de> + Sized + Default {
    const KEY: u16;
    const SIZE: usize;
    const OFFSET: usize; // Where this item starts in the CACHE_STORAGE array
}


// ---------- Initialization ----------
pub async fn init_storage<D>(flash_peripheral: Peri<'static, FLASH>, dma: Peri<'static, D>)
where
    D: dma::Channel + 'static,
{
    let flash = Flash::<_, Async, { FLASH_SIZE }>::new(flash_peripheral, dma);
    *STORAGE.lock().await = Some(flash);
    defmt::info!(
        "Storage initialized ({}KB at 0x{:08X})",
        STORAGE_SIZE / 1024,
        STORAGE_START
    );
    refresh_cache().await;
}

// --- CACHE UPDATE LOGIC ---
async fn update_ram_cache<T>() -> Result<(), ()>
where
    T: CachedData,
{
    if let Some(value) = load_value::<T>(T::KEY).await {
        let mut serialization_buffer = [0u8; CACHE_SIZE];
        let bytes: &[u8] = to_slice(&value, &mut serialization_buffer).map_err(|_| ())?;

        let _guard = WRITE_MUTEX.lock().await;

        unsafe {
            // FIX: Use &raw mut to obtain the raw mutable pointer safely
            let base_ptr: *mut u8 = &raw mut CACHE_STORAGE as *mut _ as *mut u8;

            let start_ptr = base_ptr.add(T::OFFSET);

            ptr::copy_nonoverlapping(bytes.as_ptr(), start_ptr, bytes.len());
        }

        CACHE_UPDATE_COUNT.fetch_add(1, Ordering::Relaxed);

        Ok(())
    } else {
        Err(())
    }
}

pub async fn refresh_cache() {
    let _ = update_ram_cache::<GlobalSettings>().await;
    let _ = update_ram_cache::<Profiles>().await;
    defmt::info!("RAM Cache refreshed.");
}


// ---------- Storage API ----------
// FIX: Removed the const generics bound
pub async fn store_value<T>(key: u16, value: &T) -> Result<(), ()>
where
    T: CachedData,
// [u8; T::SIZE]: Sized, // Removed this bound
{
    let mut storage = STORAGE.lock().await;
    if let Some(flash) = storage.as_mut() {
        // Buffer 1: Used by postcard for serialization
        let mut serialization_buffer = [0u8; 256];

        let bytes: &[u8] = to_slice(value, &mut serialization_buffer).map_err(|_| ())?;

        // Buffer 2: The workspace used by sequential-storage's store_item
        let mut workspace_buffer = [0u8; 256];
        let mut cache = NoCache::new();

        let result = map::store_item(
            flash,
            STORAGE_START..STORAGE_END,
            &mut cache,
            &mut workspace_buffer,
            &key,
            &bytes
        )
            .await;

        if result.is_ok() {
            let _ = update_ram_cache::<T>().await;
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
        let mut buffer = [0u8; 256];
        let mut cache = NoCache::new();

        if let Ok(Some(bytes)) =
            map::fetch_item::<u16, &[u8], _>(flash, STORAGE_START..STORAGE_END, &mut cache, &mut buffer, &key)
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
pub fn get_cached_value<T>() -> T
where
    T: CachedData,
{
    let mut temp_buffer = [0u8; CACHE_SIZE];

    unsafe {
        // FIX: Use &raw const to obtain the raw constant pointer safely
        let base_ptr: *const u8 = &raw const CACHE_STORAGE as *const _ as *const u8;

        let src_ptr = base_ptr.add(T::OFFSET);

        ptr::copy_nonoverlapping(src_ptr, temp_buffer.as_mut_ptr(), T::SIZE);
    }

    from_bytes(&temp_buffer[..T::SIZE])
        .unwrap_or_else(|_| T::default())
}

// ---------- Profile helpers (Updated to use cache) ----------
pub fn get_cached_profile(index: usize) -> Profile {
    get_cached_value::<Profiles>()[index].clone()
}

pub async fn store_profile(index: usize, profile: Profile) -> Result<(), ()> {
    let mut profiles = load_value::<Profiles>(StorageKey::Profiles as u16)
        .await
        .unwrap_or_else(|| core::array::from_fn(|_| Profile::default()));
    profiles[index] = profile;
    store_value(StorageKey::Profiles as u16, &profiles).await
}

// ---------- Global settings helpers (Updated to use cache) ----------
pub fn get_cached_global_settings() -> GlobalSettings {
    get_cached_value::<GlobalSettings>()
}

pub async fn store_global_settings(settings: &GlobalSettings) -> Result<(), ()> {
    store_value(StorageKey::GlobalSettings as u16, settings).await
}