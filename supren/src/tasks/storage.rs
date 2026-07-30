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
}

const FLASH_QUEUE_DEPTH: usize = 8;
static FLASH_QUEUE: Channel<CriticalSectionRawMutex, FlashRequest, FLASH_QUEUE_DEPTH> =
    Channel::new();

pub async fn run_storage_task(handle: &'static TaskHandle) {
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

/// Storage key for the games' high-score table (`supren_games::HighScores`).
/// Keys 0x4000.. are reserved for game data, far above the settings registry's
/// chained keys (which grow upward from 1) — game data lives outside the
/// settings/protocol system on purpose: it's state written by the firmware,
/// not user configuration.
pub const GAME_SCORES_KEY: u16 = 0x4000;
/// Storage key for the player's tetris options (`supren_games::TetrisOptions`).
pub const TETRIS_OPTIONS_KEY: u16 = 0x4001;
/// Storage key for the sprint best-times table (`supren_games::SprintScores`).
pub const SPRINT_SCORES_KEY: u16 = 0x4002;
/// Storage key for the snake high-score table (`supren_games::HighScores`).
pub const SNAKE_SCORES_KEY: u16 = 0x4003;
/// Storage key for the player's snake options (`supren_games::SnakeOptions`).
pub const SNAKE_OPTIONS_KEY: u16 = 0x4004;
/// Storage key for the 2048 high-score table (`supren_games::HighScores`).
pub const GAME2048_SCORES_KEY: u16 = 0x4005;
/// Storage key for the Uncle Worm high-score table (`supren_games::HighScores`).
pub const UNCLEWORM_SCORES_KEY: u16 = 0x4006;
/// Storage key for Uncle Worm options (`supren_games::UncleWormOptions`).
pub const UNCLEWORM_OPTIONS_KEY: u16 = 0x4007;
/// Storage key for Block Dude progress (per-level best moves + unlock). Block
/// Dude tracks its own progress rather than a shared high-score table, so this
/// is used by its own load/save path (Phase 3), not `game_scores_key`.
pub const BLOCKDUDE_PROGRESS_KEY: u16 = 0x4008;
/// Storage key for Celeste's save slots (`supren_games::celeste::CelesteSaveSlots`).
/// All slots are stored as one entity (small either way — a checkpoint is a
/// handful of integers, not a full game snapshot).
pub const CELESTE_SAVES_KEY: u16 = 0x4009;
/// Storage key for the Minesweeper high-score table (`supren_games::HighScores`).
pub const MINESWEEPER_SCORES_KEY: u16 = 0x400A;
/// Storage key for the player's Minesweeper options (`supren_games::MinesweeperOptions`).
pub const MINESWEEPER_OPTIONS_KEY: u16 = 0x400B;
/// Storage key for Arduventure save data (`supren_games::ArduventureSaveData`).
pub const ARDUVENTURE_SAVE_KEY: u16 = 0x400C;
/// Storage key for Celeste 2's save slots (`supren_games::Celeste2SaveSlots`).
pub const CELESTE2_SAVES_KEY: u16 = 0x400D;
/// Storage key for Ardynia save data (`supren_games::ardynia::state::ArdyniaSaveData`).
pub const ARDYNIA_SAVE_KEY: u16 = 0x400E;
/// Storage key for Balmung save data (`supren_games::balmung::save::BalmungSaveData`).
pub const BALMUNG_SAVE_KEY: u16 = 0x400F;
/// Storage key for the Just One Boss high-score table (`supren_games::HighScores`).
pub const JOB_SCORES_KEY: u16 = 0x4010;
/// Storage key for PicoZelda save data (`supren_games::picozelda::game::PicoZeldaSaveData`).
pub const PICOZELDA_SAVE_KEY: u16 = 0x4011;
/// Storage key for Blood Moon's save slots (`supren_games::blood_moon::game::BloodMoonSaveSlots`).
pub const BLOOD_MOON_SAVE_KEY: u16 = 0x4012;
/// Storage key for Fissure Blade save data (`supren_games::fissure_blade::save::FissureBladeSaveData`).
pub const FISSURE_BLADE_SAVE_KEY: u16 = 0x4013;
/// Storage key for PICO-8 2048 music/SFX settings.
pub const PICO2048_SETTINGS_KEY: u16 = 0x4014;
/// Storage key for Cryomancer level progress.
pub const CRYOMANCER_SAVE_KEY: u16 = 0x4015;

/// Flash key for a game's points table, or `None` if it doesn't have one —
/// Block Dude tracks its own progress (`BLOCKDUDE_PROGRESS_KEY`) instead of
/// a points table, and Celeste/Celeste2/Arduventure/Ardynia/Balmung use
/// save data. JustOneBoss uses its own scores key (`JOB_SCORES_KEY`).
pub fn game_scores_key(game: supren_games::GameId) -> Option<u16> {
    match game {
        supren_games::GameId::Tetris => Some(GAME_SCORES_KEY),
        supren_games::GameId::Snake => Some(SNAKE_SCORES_KEY),
        supren_games::GameId::Game2048 => Some(GAME2048_SCORES_KEY),
        supren_games::GameId::UncleWorm => Some(UNCLEWORM_SCORES_KEY),
        supren_games::GameId::Minesweeper => Some(MINESWEEPER_SCORES_KEY),
        supren_games::GameId::BlockDude
        | supren_games::GameId::Celeste
        | supren_games::GameId::Celeste2
        | supren_games::GameId::Arduventure
        | supren_games::GameId::Ardynia
        | supren_games::GameId::Balmung
        | supren_games::GameId::PicoZelda
        | supren_games::GameId::BloodMoon
        | supren_games::GameId::FissureBlade
        | supren_games::GameId::Mario
        | supren_games::GameId::Cryomancer => None,
        supren_games::GameId::JustOneBoss => Some(JOB_SCORES_KEY),
    }
}

/// Loads every game's high-score table from flash at boot — games without
/// one (see `game_scores_key`) keep `HighScores::default()`. Indexed by
/// `GameId::index()`, so the caller can hand this straight to
/// `UiRenderer::set_high_scores` per game.
pub async fn load_all_high_scores() -> [supren_games::HighScores; supren_games::GameId::COUNT] {
    let mut scores = [supren_games::HighScores::default(); supren_games::GameId::COUNT];
    for game in supren_games::GameId::ALL {
        if let Some(key) = game_scores_key(game) {
            scores[game.index()] = load_value(key).await.unwrap_or_default();
        }
    }
    scores
}

/// Loads every game's persisted options/saves/progress from flash at boot.
/// The one place that needs to know the key ↔ type mapping for each of
/// [`supren_core::ui::renderer::PendingGameData`]'s variants — everything
/// downstream (the renderer, the games themselves) just consumes the enum.
pub async fn load_all_pending_game_data() -> [supren_core::ui::renderer::PendingGameData; 15] {
    use supren_core::ui::renderer::PendingGameData;
    [
        PendingGameData::TetrisOptions(load_value(TETRIS_OPTIONS_KEY).await.unwrap_or_default()),
        PendingGameData::SnakeOptions(load_value(SNAKE_OPTIONS_KEY).await.unwrap_or_default()),
        PendingGameData::UncleWormOptions(
            load_value(UNCLEWORM_OPTIONS_KEY).await.unwrap_or_default(),
        ),
        PendingGameData::MinesweeperOptions(
            load_value(MINESWEEPER_OPTIONS_KEY)
                .await
                .unwrap_or_default(),
        ),
        PendingGameData::BlockDudeProgress(
            load_value(BLOCKDUDE_PROGRESS_KEY).await.unwrap_or_default(),
        ),
        PendingGameData::CelesteSaves(load_value(CELESTE_SAVES_KEY).await.unwrap_or_default()),
        PendingGameData::Celeste2Saves(load_value(CELESTE2_SAVES_KEY).await.unwrap_or_default()),
        PendingGameData::ArduventureSaves(
            load_value(ARDUVENTURE_SAVE_KEY).await.unwrap_or_default(),
        ),
        PendingGameData::ArdyniaSave(load_value(ARDYNIA_SAVE_KEY).await.unwrap_or_default()),
        PendingGameData::BalmungSave(load_value(BALMUNG_SAVE_KEY).await.unwrap_or_default()),
        PendingGameData::PicoZeldaSave(load_value(PICOZELDA_SAVE_KEY).await.unwrap_or_default()),
        PendingGameData::BloodMoonSave(load_value(BLOOD_MOON_SAVE_KEY).await.unwrap_or_default()),
        PendingGameData::FissureBladeSave(
            load_value(FISSURE_BLADE_SAVE_KEY).await.unwrap_or_default(),
        ),
        PendingGameData::Pico2048Settings(
            load_value(PICO2048_SETTINGS_KEY).await.unwrap_or_default(),
        ),
        PendingGameData::CryomancerSave(
            load_value(CRYOMANCER_SAVE_KEY).await.unwrap_or_default(),
        ),
    ]
}

/// Maps a [`supren_core::ui::renderer::PendingGameData`] variant to its
/// flash key and serializes it. The write-side counterpart of
/// `load_all_pending_game_data`.
pub fn write_pending_game_data(
    data: &supren_core::ui::renderer::PendingGameData,
) -> StorageResult<()> {
    use supren_core::ui::renderer::PendingGameData;
    match data {
        PendingGameData::TetrisOptions(v) => try_queue_flash_write(TETRIS_OPTIONS_KEY, v),
        PendingGameData::SnakeOptions(v) => try_queue_flash_write(SNAKE_OPTIONS_KEY, v),
        PendingGameData::UncleWormOptions(v) => try_queue_flash_write(UNCLEWORM_OPTIONS_KEY, v),
        PendingGameData::MinesweeperOptions(v) => try_queue_flash_write(MINESWEEPER_OPTIONS_KEY, v),
        PendingGameData::BlockDudeProgress(v) => try_queue_flash_write(BLOCKDUDE_PROGRESS_KEY, v),
        PendingGameData::CelesteSaves(v) => try_queue_flash_write(CELESTE_SAVES_KEY, v),
        PendingGameData::Celeste2Saves(v) => try_queue_flash_write(CELESTE2_SAVES_KEY, v),
        PendingGameData::ArduventureSaves(v) => try_queue_flash_write(ARDUVENTURE_SAVE_KEY, v),
        PendingGameData::ArdyniaSave(v) => try_queue_flash_write(ARDYNIA_SAVE_KEY, v),
        PendingGameData::BalmungSave(v) => try_queue_flash_write(BALMUNG_SAVE_KEY, v),
        PendingGameData::PicoZeldaSave(v) => try_queue_flash_write(PICOZELDA_SAVE_KEY, v),
        PendingGameData::BloodMoonSave(v) => try_queue_flash_write(BLOOD_MOON_SAVE_KEY, v),
        PendingGameData::FissureBladeSave(v) => try_queue_flash_write(FISSURE_BLADE_SAVE_KEY, v),
        PendingGameData::Pico2048Settings(v) => try_queue_flash_write(PICO2048_SETTINGS_KEY, v),
        PendingGameData::CryomancerSave(v) => try_queue_flash_write(CRYOMANCER_SAVE_KEY, v),
    }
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
