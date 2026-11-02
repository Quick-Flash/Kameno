/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::sync::atomic::{AtomicUsize, Ordering};

use embassy_rp::flash::{Async, Flash};
use embassy_rp::peripherals::FLASH;
use embassy_rp::{Peri, dma};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::mutex::Mutex;
use postcard::to_slice;
use sequential_storage::{
    cache::NoCache,
    map::{MapConfig, MapStorage},
};
use serde::{Serialize, de::DeserializeOwned};
use task_runtime::task_handle::TaskHandle;

use crate::board_settings::{AppCache, ESTIMATED_STORAGE_USAGE, MAX_ENTITY_SIZE};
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
const _: () = assert!(MAX_DATA_SIZE <= u16::MAX as usize);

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

// Readers copy under a short cross-core lock; no reference escapes publication.
static CACHE: super::settings_state::SettingsState<AppCache> =
    super::settings_state::SettingsState::new(AppCache::const_default());
pub static CACHE_UPDATE_COUNT: AtomicUsize = AtomicUsize::new(0);

/// Serializes complete settings transactions, including awaited profile loads.
pub struct StorageMutation {
    guard: super::settings_state::Mutation<'static, AppCache>,
}
impl StorageMutation {
    pub async fn new() -> Self {
        Self {
            guard: CACHE.lock().await,
        }
    }
    pub fn replace(&self, cache: AppCache) {
        self.guard.replace(cache);
        CACHE_UPDATE_COUNT.fetch_add(1, Ordering::Release);
    }
}

struct FlashRequest {
    key: u16,
    data: [u8; MAX_DATA_SIZE],
    len: u16,
}

impl FlashRequest {
    fn new<T: serde::Serialize>(key: u16, value: &T) -> Option<Self> {
        let mut data = [0u8; MAX_DATA_SIZE];
        let bytes = to_slice(value, &mut data).ok()?;
        Some(Self {
            key,
            len: bytes.len() as u16,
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
            len: bytes.len() as u16,
            data,
        })
    }
}

const FLASH_QUEUE_DEPTH: usize = 8;
static FLASH_QUEUE: super::settings_state::WriteQueue<FlashRequest, FLASH_QUEUE_DEPTH> =
    super::settings_state::WriteQueue::new();

pub async fn run_storage_task(handle: &'static TaskHandle) {
    // sequential-storage future is not Send. Keep task boot-pinned.

    use task_runtime::event_task;
    event_task!(handle = handle, {
        let req = FLASH_QUEUE.receive().await;
        let result = store_raw(req.key, &req.data[..usize::from(req.len)]).await;
        if result.is_err() {
            defmt::warn!("storage: flash write failed for key={}", req.key);
        }
        FLASH_QUEUE.complete(result.is_ok());
    });
}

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

    // A version mismatch (or unreadable GlobalSettings) means the persisted layout is
    // stale — wipe and reinitialize to current defaults. Fields appended to the end
    // of a settings struct load without this (`from_stored_bytes` gives them their
    // defaults); bump `VERSION` only for other layout changes (see settings.rs).
    if !crate::board_settings::check_storage_version().await {
        erase_storage_region().await;
        crate::board_settings::init_entity_defaults().await;
    }

    crate::board_settings::refresh_cache().await;
}

// Serialize read/modify/enqueue/publish as one settings transaction.
// Queue rejection leaves the published cache unchanged.
pub async fn update_and_queue_entity<T>(
    storage_key: impl FnOnce(&AppCache) -> u16,
    read: impl Fn(&AppCache) -> T,
    write: impl Fn(&mut AppCache, T) + Copy,
    updater: impl FnOnce(&mut T),
) -> StorageResult<()>
where
    T: Copy + Serialize + PartialEq,
{
    let mutation = StorageMutation::new().await;
    let mut cache = get_cached_app_cache();
    let storage_key = storage_key(&cache);
    let mut updated = read(&cache);
    updater(&mut updated);
    if updated == read(&cache) {
        defmt::trace!(
            "update_and_queue_entity key={}: no change, skipping write",
            storage_key
        );
        return Ok(());
    }
    let req = FlashRequest::new(storage_key, &updated).ok_or(StorageError::SerializationFailed)?;
    enqueue_flash(req)?;
    write(&mut cache, updated);
    mutation.replace(cache);
    Ok(())
}

// --- LOW-LEVEL STORAGE API ---

pub const FLASH_QUEUE_CAPACITY: usize = FLASH_QUEUE_DEPTH;

/// Load all game data from flash into `GameDataStore` at boot.
///
/// Iterates `ALL_GAME_DATA_KEY_SLOTS` — the macro-generated table of every
/// (flash_key, postcard_max_size) pair — and skips slots where `size == 0`
/// (unit-type `()` Options/Scores/Save that are never written). For each
/// live key, fetches raw bytes and calls `GameDataStore::apply_game_data_bytes`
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
        .and_then(enqueue_flash)
}

/// Non-blocking: serialize `value` and push to the flash write queue.
pub fn try_queue_flash_write<T: serde::Serialize>(key: u16, value: &T) -> StorageResult<()> {
    let req = FlashRequest::new(key, value).ok_or(StorageError::SerializationFailed)?;
    enqueue_flash(req)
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
    T: supren_protocol::storage::StorageEntity + DeserializeOwned,
{
    let mut storage = STORAGE.lock().await;
    let map = storage.as_mut()?;
    let mut buf = [0u8; STORE_BUF_SIZE];
    if let Ok(Some(bytes)) = map.fetch_item::<&[u8]>(&mut buf, &key).await {
        T::decode_stored(bytes)
    } else {
        None
    }
}

// --- QUEUE INSPECTION ---

pub fn flash_queue_len() -> usize {
    FLASH_QUEUE.len()
}

/// Includes the request currently owned by storage, not only queued writes.
/// A write failure remains sticky until reboot: never report durable success
/// after silently losing an accepted write.
pub async fn wait_for_flash_queue_empty() -> StorageResult<()> {
    while FLASH_QUEUE.pending() != 0 {
        embassy_time::Timer::after_millis(5).await;
    }
    if FLASH_QUEUE.failed() {
        Err(StorageError::StorageFailed)
    } else {
        Ok(())
    }
}

fn enqueue_flash(req: FlashRequest) -> StorageResult<()> {
    FLASH_QUEUE
        .try_send(req)
        .map_err(|_| StorageError::QueueFull)
}

/// Build all writes before committing; a full queue cannot partially apply a reset.
pub struct FlashBatch(heapless::Vec<FlashRequest, FLASH_QUEUE_DEPTH>);
impl FlashBatch {
    pub fn new() -> Self {
        Self(heapless::Vec::new())
    }
    pub fn push<T: Serialize>(&mut self, key: u16, value: &T) -> StorageResult<()> {
        let req = FlashRequest::new(key, value).ok_or(StorageError::SerializationFailed)?;
        self.0.push(req).map_err(|_| StorageError::QueueFull)
    }
    pub fn commit(self) -> StorageResult<()> {
        FLASH_QUEUE
            .try_send_batch(self.0)
            .map_err(|_| StorageError::QueueFull)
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

/// Owned snapshot; writers cannot modify storage borrowed by readers.
pub fn get_cached_app_cache() -> AppCache {
    read_cached(|cache| *cache)
}

/// Copy only requested fields while protected; borrowed cache data cannot escape.
pub fn read_cached<T>(read: impl FnOnce(&AppCache) -> T) -> T {
    CACHE.read(read)
}
