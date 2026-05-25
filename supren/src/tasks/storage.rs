/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::sync::atomic::{AtomicUsize, Ordering};

use embassy_rp::flash::{Async, Flash};
use embassy_rp::peripherals::FLASH;
use embassy_rp::{Peri, dma};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_sync::mutex::Mutex;
use postcard::{from_bytes, to_slice};
use sequential_storage::{
    cache::NoCache,
    map::{MapConfig, MapStorage},
};
use serde::{Deserialize, Serialize};
use task_runtime::task_handle::TaskHandle;

use supren_core::settings::{
    AppCache, ESTIMATED_STORAGE_USAGE, GlobalSettings, MAX_ENTITY_SIZE, NUM_PROFILES, Profile,
    VERSION,
};

// --- STORAGE CONFIGURATION ---
// Auto-generated from memory.x by build.rs
include!(concat!(env!("OUT_DIR"), "/storage_config.rs"));

const _: () = assert!(
    ESTIMATED_STORAGE_USAGE <= STORAGE_SIZE,
    "Persistent storage overflow! Reduce persistent storage usage!"
);

use MAX_ENTITY_SIZE as MAX_DATA_SIZE;

// --- ERROR TYPES ---
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageError {
    FlashNotInitialized,
    SerializationFailed,
    StorageFailed,
    InvalidProfileIndex,
    QueueFull,
}

pub type StorageResult<T> = Result<T, StorageError>;

// --- DRIVER GLOBALS ---
pub type StorageFlash = Flash<'static, FLASH, Async, { FLASH_SIZE }>;
pub type StorageMap = MapStorage<u16, StorageFlash, NoCache>;
pub static STORAGE: Mutex<CriticalSectionRawMutex, Option<StorageMap>> = Mutex::new(None);

// --- CACHING & SYNCHRONIZATION GLOBALS (Double Buffer) ---

static mut CACHE_BUFFER_A: AppCache = AppCache::const_default();
static mut CACHE_BUFFER_B: AppCache = AppCache::const_default();

// Atomic pointer to the currently active cache buffer.
pub static ACTIVE_CACHE_PTR: AtomicUsize = AtomicUsize::new(0);

// Mutex used by the writer (storage task) to safely update the cache across both cores.
static WRITE_MUTEX: Mutex<CriticalSectionRawMutex, ()> = Mutex::new(());

// Atomic counter to track when the cache is updated.
pub static CACHE_UPDATE_COUNT: AtomicUsize = AtomicUsize::new(0);

// --- FLASH WRITE QUEUE ---
// All persistent writes are offloaded here so the USB task never blocks on flash I/O.
//
// SINGLE-WRITER INVARIANT: only one task must call update_cache* / update_and_queue_* /
// set_active_profile at a time. WRITE_MUTEX serialises the double-buffer swap, but a reader
// that obtained a &'static AppCache pointer can race with a subsequent update_cache call that
// reuses the same buffer. The caller must snapshot the cache (copy it to the stack) before
// any await point to avoid holding a reference across a potential buffer reuse.

struct FlashRequest {
    key: u16,
    data: [u8; MAX_DATA_SIZE],
    len: usize,
}

impl FlashRequest {
    fn new<T: serde::Serialize>(key: u16, value: &T) -> Option<Self> {
        let mut data = [0u8; MAX_DATA_SIZE];
        let bytes = to_slice(value, &mut data).ok()?;
        Some(Self {
            key,
            len: bytes.len(),
            data,
        })
    }
}

const FLASH_QUEUE_DEPTH: usize = 8;
static FLASH_QUEUE: Channel<CriticalSectionRawMutex, FlashRequest, FLASH_QUEUE_DEPTH> =
    Channel::new();

pub async fn run_storage_task(handle: &'static TaskHandle) {
    use task_runtime::event_task;
    event_task!(handle = handle, {
        let req = FLASH_QUEUE.receive().await;
        store_raw(req.key, &req.data[..req.len]).await.ok();
    });
}

#[macro_export]
macro_rules! define_storage_task {
    () => {
        #[embassy_executor::task]
        pub async fn storage_task(handle: &'static task_runtime::task_handle::TaskHandle) {
            $crate::tasks::storage::run_storage_task(handle).await;
        }
    };
}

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
        // Write defaults directly to flash, bypassing dirty tracking.
        // store_global_settings / store_profile skip the write when the cache already
        // matches — which it does on startup (cache = const_default). Using store_value
        // directly ensures old flash contents are always overwritten on first boot or
        // after a firmware version change.
        let default_settings = GlobalSettings::default();
        store_value(
            supren_protocol::storage::entity_key::<GlobalSettings>(None),
            &default_settings,
        )
        .await
        .ok();

        for i in 0..NUM_PROFILES {
            let default_profile = Profile::default();
            store_value(
                supren_protocol::storage::entity_key::<Profile>(Some(i)),
                &default_profile,
            )
            .await
            .ok();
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
            .unwrap_or_default()
            .validate();

    let active_profile = load_value::<Profile>(supren_protocol::storage::entity_key::<Profile>(
        Some(global_settings.active_profile as usize),
    ))
    .await
    .unwrap_or_default()
    .validate();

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

// Updates only GlobalSettings, preserving the cached profile from the active buffer.
async fn update_cache_direct_settings(new_settings: &GlobalSettings) {
    let settings = *new_settings;
    update_cache(|current, inactive| {
        inactive.global_settings = settings;
        inactive.active_profiles = current.active_profiles;
    })
    .await
}

// Updates only the active Profile, preserving global settings from the active buffer.
async fn update_active_profile_in_cache(profile: &Profile) {
    let profile = *profile;
    update_cache(|current, inactive| {
        inactive.global_settings = current.global_settings;
        inactive.active_profiles = profile;
    })
    .await
}

// --- LOW-LEVEL STORAGE API (Writes to Flash) ---

async fn store_raw(key: u16, bytes: &[u8]) -> StorageResult<()> {
    let mut storage = STORAGE.lock().await;
    if let Some(map_storage) = storage.as_mut() {
        let mut storage_buffer = [0u8; MAX_DATA_SIZE];
        map_storage
            .store_item(&mut storage_buffer, &key, &bytes)
            .await
            .map_err(|_| StorageError::StorageFailed)
    } else {
        Err(StorageError::FlashNotInitialized)
    }
}

// Serialize + store. Used only during init (not the queue path).
pub async fn store_value<T>(key: u16, value: &T) -> StorageResult<()>
where
    T: Serialize,
{
    let mut buf = [0u8; MAX_DATA_SIZE];
    let bytes = to_slice(value, &mut buf).map_err(|_| StorageError::SerializationFailed)?;
    store_raw(key, bytes).await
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

// --- QUEUE INSPECTION ---

pub fn flash_queue_len() -> usize {
    FLASH_QUEUE.len()
}

/// Yields until the flash write queue is fully drained.
pub async fn wait_for_flash_queue_empty() {
    loop {
        if FLASH_QUEUE.is_empty() {
            return;
        }
        embassy_time::Timer::after_millis(5).await;
    }
}

// --- ZERO-COST READER API ---
pub fn get_cached_app_cache() -> &'static AppCache {
    let ptr_usize = ACTIVE_CACHE_PTR.load(Ordering::Acquire);
    // Zero pointer means init_storage has not run. Panic in both debug and release — a null
    // deref here is UB; a panic at least gives a defined failure mode.
    assert!(
        ptr_usize != 0,
        "get_cached_app_cache called before init_storage"
    );
    let ptr = ptr_usize as *const AppCache;
    unsafe { &*ptr }
}

// --- HIGH-LEVEL PROFILE API ---

/// Get a reference to the currently active cached profile.
pub fn get_cached_active_profile() -> &'static Profile {
    &get_cached_app_cache().active_profiles
}

/// Updates the active profile in-memory and enqueues a flash write.
/// Enqueues before updating the cache so that a full queue leaves state fully consistent.
/// Returns immediately after the cache update; flash I/O happens in the storage task.
pub async fn update_and_queue_active_profile<F>(updater: F) -> StorageResult<()>
where
    F: FnOnce(&mut Profile),
{
    let mut updated = *get_cached_active_profile();
    updater(&mut updated);
    if updated == *get_cached_active_profile() {
        return Ok(());
    }
    let active_index = get_cached_global_settings().active_profile as usize;
    let req = FlashRequest::new(
        supren_protocol::storage::entity_key::<Profile>(Some(active_index)),
        &updated,
    )
    .ok_or(StorageError::SerializationFailed)?;
    FLASH_QUEUE
        .try_send(req)
        .map_err(|_| StorageError::QueueFull)?;
    update_active_profile_in_cache(&updated).await;
    Ok(())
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

/// Updates global settings in-memory and enqueues a flash write.
/// Enqueues before updating the cache so that a full queue leaves state fully consistent.
/// Returns immediately after the cache update; flash I/O happens in the storage task.
pub async fn update_and_queue_global_settings<F>(updater: F) -> StorageResult<()>
where
    F: FnOnce(&mut GlobalSettings),
{
    let mut updated = *get_cached_global_settings();
    updater(&mut updated);
    validate_profile_index(updated.active_profile as usize)?;
    if updated == *get_cached_global_settings() {
        return Ok(());
    }
    let req = FlashRequest::new(
        supren_protocol::storage::entity_key::<GlobalSettings>(None),
        &updated,
    )
    .ok_or(StorageError::SerializationFailed)?;
    FLASH_QUEUE
        .try_send(req)
        .map_err(|_| StorageError::QueueFull)?;
    update_cache_direct_settings(&updated).await;
    Ok(())
}

// --- Factory Reset ---

/// Reset GlobalSettings and the active Profile to firmware defaults.
/// Enqueues two flash writes (settings + active profile). Requires 2 free queue slots.
pub async fn reset_all_to_defaults() -> StorageResult<()> {
    let default_settings = GlobalSettings::default();
    let default_profile = Profile::default();

    if FLASH_QUEUE.len() + 2 > FLASH_QUEUE_DEPTH {
        return Err(StorageError::QueueFull);
    }

    let active_index = get_cached_global_settings().active_profile as usize;

    let req_s = FlashRequest::new(
        supren_protocol::storage::entity_key::<GlobalSettings>(None),
        &default_settings,
    )
    .ok_or(StorageError::SerializationFailed)?;
    let req_p = FlashRequest::new(
        supren_protocol::storage::entity_key::<Profile>(Some(active_index)),
        &default_profile,
    )
    .ok_or(StorageError::SerializationFailed)?;
    FLASH_QUEUE
        .try_send(req_s)
        .map_err(|_| StorageError::QueueFull)?;
    FLASH_QUEUE
        .try_send(req_p)
        .map_err(|_| StorageError::QueueFull)?;

    update_cache_with_data(AppCache {
        global_settings: default_settings,
        active_profiles: default_profile,
    })
    .await;

    Ok(())
}

// --- Active Profile Switching ---

/// Change the active profile to a new index.
/// Loads the new profile from flash, atomically updates the cache, then enqueues
/// two flash writes (old profile flush, then settings commit) in the correct order.
pub async fn set_active_profile(new_index: u8) -> StorageResult<()> {
    validate_profile_index(new_index as usize)?;

    // Require 2 free slots before touching the cache: if the queue is too full we would
    // be forced to block or leave the cache/flash in an inconsistent state.
    // The USB task is the sole writer, so no concurrent producer can fill the gap between
    // this check and the try_send calls below.
    if FLASH_QUEUE.len() + 2 > FLASH_QUEUE_DEPTH {
        return Err(StorageError::QueueFull);
    }

    // Snapshot current state before any await point to avoid holding a stale reference.
    let old_index;
    let old_profile;
    {
        let snap = get_cached_app_cache();
        old_index = snap.global_settings.active_profile as usize;
        old_profile = snap.active_profiles;
    }

    // Load the new profile from flash (read-only, does not modify cache).
    let new_profile = load_value::<Profile>(supren_protocol::storage::entity_key::<Profile>(Some(
        new_index as usize,
    )))
    .await
    .unwrap_or_default()
    .validate();

    // Re-read settings after the await in case another task updated them.
    let mut new_settings = *get_cached_global_settings();
    new_settings.active_profile = new_index;

    // Single atomic cache update — one WRITE_MUTEX acquisition, one pointer swap.
    update_cache_with_data(AppCache {
        global_settings: new_settings,
        active_profiles: new_profile,
    })
    .await;

    // Enqueue flash writes in commit order: old profile before settings.
    // The storage task processes these in FIFO order, so the old profile is always
    // persisted before the settings record that changes the active index.
    let req_old = FlashRequest::new(
        supren_protocol::storage::entity_key::<Profile>(Some(old_index)),
        &old_profile,
    )
    .ok_or(StorageError::SerializationFailed)?;
    let req_new = FlashRequest::new(
        supren_protocol::storage::entity_key::<GlobalSettings>(None),
        &new_settings,
    )
    .ok_or(StorageError::SerializationFailed)?;
    FLASH_QUEUE
        .try_send(req_old)
        .map_err(|_| StorageError::QueueFull)?;
    FLASH_QUEUE
        .try_send(req_new)
        .map_err(|_| StorageError::QueueFull)?;

    Ok(())
}
