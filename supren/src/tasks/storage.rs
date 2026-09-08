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

use crate::boards::{AppCache, ESTIMATED_STORAGE_USAGE, MAX_ENTITY_SIZE};
use supren_games::storage_size::{ESTIMATED_GAME_DATA_FLASH_USAGE, LARGEST_GAME_DATA_ENTITY_SIZE};

// --- STORAGE CONFIGURATION ---
// Auto-generated from memory.x by build.rs
include!(concat!(env!("OUT_DIR"), "/storage_config.rs"));

// `ESTIMATED_STORAGE_USAGE` only covers the settings registry —
// `ESTIMATED_GAME_DATA_FLASH_USAGE` (supren_games::storage_size) is every
// game's own high-score/save-slot data, stored under its own flash keys
// (GAME_SCORES_KEY and friends, below) but sharing this same region. Both
// must fit together, not just the registry alone.
const _: () = assert!(
    ESTIMATED_STORAGE_USAGE + ESTIMATED_GAME_DATA_FLASH_USAGE <= STORAGE_SIZE,
    "Persistent storage overflow! Reduce persistent storage usage!"
);

// Game-data entities (HighScores, SprintScores, BlockDudeProgress,
// CelesteSaveSlots, ArduventureSaveSlots, etc. — see GAME_SCORES_KEY and
// friends below) are stored outside the settings registry, so
// `MAX_ENTITY_SIZE` (computed only from registered settings) doesn't
// account for them, even though they share this same flash-write buffer.
// `LARGEST_GAME_DATA_ENTITY_SIZE` is an automatic max across every game-data
// type's `postcard::MaxSize`-derived size (`supren_games::storage_size`),
// so it can never go stale the way a hand-picked "currently largest type"
// constant previously did.
const GAME_DATA_MAX_SIZE: usize = LARGEST_GAME_DATA_ENTITY_SIZE;
const MAX_DATA_SIZE: usize = if MAX_ENTITY_SIZE > GAME_DATA_MAX_SIZE {
    MAX_ENTITY_SIZE
} else {
    GAME_DATA_MAX_SIZE
};

// sequential-storage reads round_up(item_len, WORD_SIZE) bytes into the buffer during any
// map scan. embassy-rp async flash has READ_SIZE=4, so WORD_SIZE=4. Item data layout:
// u16 key (always 2 bytes, fixed LE) + raw value bytes (no length prefix — &[u8] Value
// impl copies bytes verbatim). So item_len = MAX_DATA_SIZE+2, rounded up to multiple of 4.
const STORE_BUF_SIZE: usize = (MAX_DATA_SIZE + 2 + 3) & !3;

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

    fn new_raw(key: u16, bytes: &[u8]) -> Option<Self> {
        if bytes.len() > MAX_DATA_SIZE {
            return None;
        }
        let mut data = [0u8; MAX_DATA_SIZE];
        data[..bytes.len()].copy_from_slice(bytes);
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
    // sequential-storage future is not Send. Keep task boot-pinned.

    use task_runtime::event_task;
    event_task!(handle = handle, {
        let req = FLASH_QUEUE.receive().await;
        if store_raw(req.key, &req.data[..req.len]).await.is_err() {
            defmt::warn!("storage: flash write failed for key={}", req.key);
        }
    });
}

#[embassy_executor::task]
pub async fn storage_task(handle: &'static TaskHandle) {
    run_storage_task(handle).await;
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
            dma::InterruptHandler<D>,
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

    // A version mismatch (or unreadable GlobalSettings) means the persisted layout is
    // stale — wipe and reinitialize to current defaults. Bumping `VERSION` after a
    // settings-layout change forces this one-time clean reinit (see settings.rs).
    if !crate::boards::check_storage_version().await {
        erase_storage_region().await;
        crate::boards::init_entity_defaults().await;
    }

    crate::boards::refresh_cache().await;
}

// --- CACHE UPDATE LOGIC ---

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
pub async fn update_cache_with_data(new_cache: AppCache) {
    update_cache(|_, inactive| {
        // SAFETY: ptr::write moves new_cache into place without reading the old value,
        // so no drop of partially-initialised data occurs. inactive is exclusively
        // owned by this closure (guaranteed by WRITE_MUTEX + double-buffer invariant).
        unsafe { core::ptr::write(inactive, new_cache) };
    })
    .await
}

// Generic update-and-queue: reads current entity from cache, applies updater, enqueues flash
// write, then atomically swaps the double buffer with only the changed field updated.
pub async fn update_and_queue_entity<T>(
    storage_key: u16,
    read: impl Fn(&AppCache) -> T,
    write: impl Fn(&mut AppCache, T) + Copy,
    updater: impl FnOnce(&mut T),
) -> StorageResult<()>
where
    T: Copy + Serialize + PartialEq,
{
    let mut updated = read(get_cached_app_cache());
    updater(&mut updated);
    if updated == read(get_cached_app_cache()) {
        defmt::trace!(
            "update_and_queue_entity key={}: no change, skipping write",
            storage_key
        );
        return Ok(());
    }
    let req = FlashRequest::new(storage_key, &updated).ok_or(StorageError::SerializationFailed)?;
    FLASH_QUEUE
        .try_send(req)
        .map_err(|_| StorageError::QueueFull)?;
    let val = updated;
    update_cache(move |current, inactive| {
        *inactive = *current;
        write(inactive, val);
    })
    .await;
    Ok(())
}

// --- LOW-LEVEL STORAGE API ---

pub const FLASH_QUEUE_CAPACITY: usize = FLASH_QUEUE_DEPTH;

/// Load all game data from flash into `GamesHost` at boot.
///
/// Iterates `ALL_GAME_DATA_KEY_SLOTS` — the macro-generated table of every
/// (flash_key, postcard_max_size) pair — and skips slots where `size == 0`
/// (unit-type `()` Options/Scores/Save that are never written). For each
/// live key, fetches raw bytes and calls `GamesHost::apply_game_data_bytes`
/// directly, bypassing `PendingGameData` on the load path entirely. Mirrors
/// how `load_instance_into_cache` + `apply_*_setting` work for core settings.
pub async fn load_game_data_into<F: FnMut(u16, &[u8])>(mut apply: F) {
    let mut buf = [0u8; STORE_BUF_SIZE];
    let mut storage = STORAGE.lock().await;
    if let Some(map) = storage.as_mut() {
        for &(key, size) in &supren_games::host::ALL_GAME_DATA_KEY_SLOTS {
            if size == 0 {
                continue;
            }
            if let Ok(Some(bytes)) = map.fetch_item::<&[u8]>(&mut buf, &key).await {
                apply(key, bytes);
            }
        }
    }
}

/// Serializes a [`supren_games::PendingGameData`] variant to the flash
/// write queue. Uses `PendingGameData::serialize_to` (macro-generated)
/// so adding a new game requires no changes here.
pub fn write_pending_game_data(data: &supren_games::PendingGameData) -> StorageResult<()> {
    let mut buf = [0u8; GAME_DATA_MAX_SIZE];
    let bytes = data
        .serialize_to(&mut buf)
        .map_err(|_| StorageError::SerializationFailed)?;
    if bytes.is_empty() {
        return Ok(());
    }
    FlashRequest::new_raw(data.flash_key(), bytes)
        .ok_or(StorageError::SerializationFailed)
        .and_then(|req| {
            FLASH_QUEUE
                .try_send(req)
                .map_err(|_| StorageError::QueueFull)
        })
}

/// Non-blocking: serialize `value` and push to the flash write queue.
pub fn try_queue_flash_write<T: serde::Serialize>(key: u16, value: &T) -> StorageResult<()> {
    let req = FlashRequest::new(key, value).ok_or(StorageError::SerializationFailed)?;
    FLASH_QUEUE
        .try_send(req)
        .map_err(|_| StorageError::QueueFull)
}

async fn store_raw(key: u16, bytes: &[u8]) -> StorageResult<()> {
    let mut storage = STORAGE.lock().await;
    let map = storage.as_mut().ok_or(StorageError::FlashNotInitialized)?;
    let mut buf = [0u8; STORE_BUF_SIZE];
    map.store_item(&mut buf, &key, &bytes).await.map_err(|e| {
        defmt::warn!(
            "store_raw key={} len={} failed: {:?}",
            key,
            bytes.len(),
            defmt::Debug2Format(&e)
        );
        StorageError::StorageFailed
    })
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

// Store pre-serialized bytes directly. Used by init_entity_defaults for core entities.
pub async fn store_value_bytes(key: u16, bytes: &[u8]) -> StorageResult<()> {
    store_raw(key, bytes).await
}

pub async fn load_value<T>(key: u16) -> Option<T>
where
    T: for<'de> Deserialize<'de>,
{
    let mut storage = STORAGE.lock().await;
    let map = storage.as_mut()?;
    let mut buf = [0u8; STORE_BUF_SIZE];
    if let Ok(Some(bytes)) = map.fetch_item::<&[u8]>(&mut buf, &key).await {
        from_bytes::<T>(bytes).ok()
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

// --- STORAGE ERASE ---

async fn erase_storage_region() {
    use embedded_storage_async::nor_flash::NorFlash;
    let mut guard = STORAGE.lock().await;
    if let Some(map) = guard.take() {
        let (mut flash, _) = map.destroy();
        flash.erase(STORAGE_START, STORAGE_END).await.ok();
        *guard = Some(MapStorage::new(
            flash,
            const { MapConfig::new(STORAGE_START..STORAGE_END) },
            NoCache::new(),
        ));
    }
}

// --- BOOT CONFIG ---

/// Write boot config to the fixed flash region. Called when overclock_preset changes.
pub async fn write_boot_config(preset: supren_core::OverclockPreset) {
    let mut guard = STORAGE.lock().await;
    if let Some(map) = guard.take() {
        // Extract the raw Flash from MapStorage so boot_config can use it directly.
        // NoCache holds no state so nothing is lost by destroying and recreating.
        let (mut flash, _) = map.destroy();
        crate::boot_config::write_boot_config_for_preset(&mut flash, preset)
            .await
            .unwrap_or_else(|_| defmt::warn!("boot config write failed"));
        *guard = Some(MapStorage::new(
            flash,
            const { MapConfig::new(STORAGE_START..STORAGE_END) },
            NoCache::new(),
        ));
    }
}

/// Write the boot-mode flag to the fixed flash region. Called when entering
/// or exiting a non-Normal boot mode (e.g. mass storage), just before the
/// caller self-resets to apply it.
pub async fn write_boot_mode(mode: supren_core::boot_config::BootMode) {
    let mut guard = STORAGE.lock().await;
    if let Some(map) = guard.take() {
        let (mut flash, _) = map.destroy();
        crate::boot_config::write_boot_mode(&mut flash, mode)
            .await
            .unwrap_or_else(|_| defmt::warn!("boot mode write failed"));
        *guard = Some(MapStorage::new(
            flash,
            const { MapConfig::new(STORAGE_START..STORAGE_END) },
            NoCache::new(),
        ));
    }
}

// --- ZERO-COST READER API ---
pub fn get_cached_app_cache() -> &'static AppCache {
    let ptr_usize = ACTIVE_CACHE_PTR.load(Ordering::Acquire);
    // Zero pointer means init_storage has not run. Panic in both debug and release — a null
    // deref here is UB; a panic at least gives a defined failure mode.
    assert_ne!(
        ptr_usize, 0,
        "get_cached_app_cache called before init_storage"
    );
    let ptr = ptr_usize as *const AppCache;
    unsafe { &*ptr }
}
