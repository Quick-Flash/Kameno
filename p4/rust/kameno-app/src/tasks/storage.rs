/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Settings storage, ported from the RP2350 firmware's `tasks/storage.rs`
//! with the same API (the code `define_settings!` generates calls it):
//! one `AppCache` behind a short lock, a flash write queue drained by
//! [`storage_task`], and a `sequential-storage` map — here on the
//! "storage" flash partition instead of the RP2350's PERSISTENT_FLASH.
//! Boot-config and game-data storage are not ported yet.

use core::sync::atomic::{AtomicUsize, Ordering};

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::mutex::Mutex;
use log::warn;
use platform::storage::PartitionFlash;
use postcard::to_slice;
use sequential_storage::cache::NoCache;
use sequential_storage::map::{MapConfig, MapStorage};
use serde::{Serialize, de::DeserializeOwned};

use crate::board_settings::{AppCache, ESTIMATED_STORAGE_USAGE, MAX_ENTITY_SIZE};

/// The "storage" partition (partitions.csv): 64 KiB.
pub const STORAGE_START: u32 = 0;
pub const STORAGE_END: u32 = 0x10000;
pub const STORAGE_SIZE: usize = (STORAGE_END - STORAGE_START) as usize;

const _: () = assert!(ESTIMATED_STORAGE_USAGE <= STORAGE_SIZE, "Persistent storage overflow! Reduce persistent storage usage!");

const MAX_DATA_SIZE: usize = MAX_ENTITY_SIZE;
const _: () = assert!(MAX_DATA_SIZE <= u16::MAX as usize);
// sequential-storage reads round_up(item_len, WORD_SIZE) into the buffer
// during a scan, of every item it passes: so every buffer fits the largest
// item, the Wi-Fi network included (u16 key + value, WRITE_SIZE 4).
const LARGEST_ITEM: usize = if MAX_DATA_SIZE > WIFI_MAX { MAX_DATA_SIZE } else { WIFI_MAX };
const STORE_BUF_SIZE: usize = (LARGEST_ITEM + 2 + 3) & !3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageError {
    FlashNotInitialized,
    SerializationFailed,
    StorageFailed,
    QueueFull,
}

pub type StorageResult<T> = Result<T, StorageError>;

pub type StorageMap = MapStorage<u16, PartitionFlash, NoCache>;
pub static STORAGE: Mutex<CriticalSectionRawMutex, Option<StorageMap>> = Mutex::new(None);

// Readers copy under a short cross-core lock; no reference escapes publication.
static CACHE: super::settings_state::SettingsState<AppCache> = super::settings_state::SettingsState::new(AppCache::const_default());
pub static CACHE_UPDATE_COUNT: AtomicUsize = AtomicUsize::new(0);

/// Serializes complete settings transactions, including awaited profile loads.
pub struct StorageMutation {
    guard: super::settings_state::Mutation<'static, AppCache>,
}

impl StorageMutation {
    pub async fn new() -> Self {
        Self { guard: CACHE.lock().await }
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
    fn new<T: Serialize>(key: u16, value: &T) -> Option<Self> {
        let mut data = [0u8; MAX_DATA_SIZE];
        let len = to_slice(value, &mut data).ok()?.len();
        Some(Self { key, len: len as u16, data })
    }
}

const FLASH_QUEUE_DEPTH: usize = 8;
static FLASH_QUEUE: super::settings_state::WriteQueue<FlashRequest, FLASH_QUEUE_DEPTH> = super::settings_state::WriteQueue::new();

/// Drain the flash write queue forever. `sequential-storage` futures are
/// not `Send`, so this task stays boot-pinned.
pub async fn storage_task() {
    loop {
        let req = FLASH_QUEUE.receive().await;
        let result = store_raw(req.key, req.data.get(..usize::from(req.len)).unwrap_or(&[])).await;
        if result.is_err() {
            warn!("storage: flash write failed for key={}", req.key);
        }
        FLASH_QUEUE.complete(result.is_ok());
    }
}

/// Open the partition, reset a stale layout to defaults, load the cache.
pub async fn init_storage() -> StorageResult<()> {
    let flash = PartitionFlash::open().map_err(|_| StorageError::FlashNotInitialized)?;
    *STORAGE.lock().await = Some(MapStorage::new(flash, const { MapConfig::new(STORAGE_START..STORAGE_END) }, NoCache::new()));
    // A version mismatch (or unreadable GlobalSettings) means the persisted
    // layout is stale: wipe and reinitialize to current defaults.
    if !crate::board_settings::check_storage_version().await {
        erase_storage_region().await;
        crate::board_settings::init_entity_defaults().await;
    }
    crate::board_settings::refresh_cache().await;
    Ok(())
}

/// Read/modify/enqueue/publish as one settings transaction; a rejected
/// write leaves the published cache unchanged.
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
        return Ok(());
    }
    let req = FlashRequest::new(storage_key, &updated).ok_or(StorageError::SerializationFailed)?;
    enqueue_flash(req)?;
    write(&mut cache, updated);
    mutation.replace(cache);
    Ok(())
}

pub const FLASH_QUEUE_CAPACITY: usize = FLASH_QUEUE_DEPTH;

async fn store_raw(key: u16, bytes: &[u8]) -> StorageResult<()> {
    let mut storage = STORAGE.lock().await;
    let map = storage.as_mut().ok_or(StorageError::FlashNotInitialized)?;
    let mut buf = [0u8; STORE_BUF_SIZE];
    map.store_item(&mut buf, &key, &bytes).await.map_err(|e| {
        warn!("store_raw key={} len={} failed: {:?}", key, bytes.len(), e);
        StorageError::StorageFailed
    })
}

/// Serialize and store directly (initialization only, not the queue path).
pub async fn store_value<T: Serialize>(key: u16, value: &T) -> StorageResult<()> {
    let mut buf = [0u8; MAX_DATA_SIZE];
    let bytes = to_slice(value, &mut buf).map_err(|_| StorageError::SerializationFailed)?;
    store_raw(key, bytes).await
}

/// Store pre-serialized bytes directly.
pub async fn store_value_bytes(key: u16, bytes: &[u8]) -> StorageResult<()> {
    store_raw(key, bytes).await
}

pub async fn load_value<T>(key: u16) -> Option<T>
where
    T: kameno_protocol::storage::StorageEntity + DeserializeOwned,
{
    let mut storage = STORAGE.lock().await;
    let map = storage.as_mut()?;
    let mut buf = [0u8; STORE_BUF_SIZE];
    if let Ok(Some(bytes)) = map.fetch_item::<&[u8]>(&mut buf, &key).await { T::decode_stored(bytes) } else { None }
}

/// The saved Wi-Fi network: raw bytes beside the settings (not a setting:
/// the settings protocol carries numbers). Outside the settings' keys.
pub const WIFI_KEY: u16 = 0xF1F1;
/// Name length, name (up to 32), password length, password (up to 64).
pub const WIFI_MAX: usize = 1 + 32 + 1 + 64;

/// Store `bytes` (up to [`WIFI_MAX`]) under `key`, directly.
pub async fn store_blob(key: u16, bytes: &[u8]) -> StorageResult<()> {
    let mut storage = STORAGE.lock().await;
    let map = storage.as_mut().ok_or(StorageError::FlashNotInitialized)?;
    let mut buf = [0u8; STORE_BUF_SIZE];
    map.store_item(&mut buf, &key, &bytes).await.map_err(|e| {
        warn!("store_blob key={} failed: {:?}", key, e);
        StorageError::StorageFailed
    })
}

/// The bytes stored under `key` into `out`, and their length.
pub async fn load_blob(key: u16, out: &mut [u8; WIFI_MAX]) -> Option<usize> {
    let mut storage = STORAGE.lock().await;
    let map = storage.as_mut()?;
    let mut buf = [0u8; STORE_BUF_SIZE];
    let bytes = map.fetch_item::<&[u8]>(&mut buf, &key).await.ok()??;
    let out = out.get_mut(..bytes.len())?;
    out.copy_from_slice(bytes);
    Some(out.len())
}

pub fn flash_queue_len() -> usize {
    FLASH_QUEUE.len()
}

/// Includes the request in flight. A write failure stays reported until
/// reboot: never report durable success after losing an accepted write.
pub async fn wait_for_flash_queue_empty() -> StorageResult<()> {
    while FLASH_QUEUE.pending() != 0 {
        embassy_time::Timer::after_millis(5).await;
    }
    if FLASH_QUEUE.failed() { Err(StorageError::StorageFailed) } else { Ok(()) }
}

fn enqueue_flash(req: FlashRequest) -> StorageResult<()> {
    FLASH_QUEUE.try_send(req).map_err(|_| StorageError::QueueFull)
}

/// Build all writes before committing; a full queue cannot partially apply.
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
        FLASH_QUEUE.try_send_batch(self.0).map_err(|_| StorageError::QueueFull)
    }
}

async fn erase_storage_region() {
    use embedded_storage_async::nor_flash::NorFlash;
    let mut guard = STORAGE.lock().await;
    if let Some(map) = guard.take() {
        let (mut flash, _) = map.destroy();
        flash.erase(STORAGE_START, STORAGE_END).await.ok();
        *guard = Some(MapStorage::new(flash, const { MapConfig::new(STORAGE_START..STORAGE_END) }, NoCache::new()));
    }
}

/// Owned snapshot; writers cannot modify storage borrowed by readers.
pub fn get_cached_app_cache() -> AppCache {
    read_cached(|cache| *cache)
}

/// Copy only requested fields while protected.
pub fn read_cached<T>(read: impl FnOnce(&AppCache) -> T) -> T {
    CACHE.read(read)
}
