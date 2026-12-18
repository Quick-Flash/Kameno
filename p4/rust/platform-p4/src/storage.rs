/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The "storage" flash partition as an `embedded-storage-async` NOR flash,
//! so `sequential-storage` (the settings store) runs on it unchanged.
//! Offsets are partition-relative. The partition is found by label in the
//! on-flash table (`kameno-p4/partitions.csv`) when `open()` runs.
//!
//! The flash driver is shared with `ota` through [`with_flash`].
//!
//! Calls block the caller for the flash operation. Flash writes and erases
//! stall the flash cache, so esp-hal's flash driver (default
//! `MultiCoreStrategy::AutoPark`) parks the other core through an IPC
//! interrupt and runs the ROM operation with interrupts off on this core.
//! Nothing here needs extra handling: our ISRs and the hot code are in RAM
//! (`#[esp_hal::ram]`, rwtext hook), and the other core is parked only
//! while it runs interrupt-safe code. Do not call into this module while
//! holding a critical section the other core's ISRs wait for (esp-hal's
//! documented AutoPark constraint); `open()` and the async methods hold none.

use core::cell::{RefCell, UnsafeCell};
use core::sync::atomic::{AtomicBool, Ordering};

use critical_section::Mutex;
use embedded_storage_async::nor_flash::{ErrorType, MultiwriteNorFlash, NorFlash, NorFlashError, NorFlashErrorKind, ReadNorFlash};
use esp_bootloader_esp_idf::partitions::{self, PartitionEntry, PartitionType};
use esp_hal::Blocking;
use esp_hal::flash::{Config, Flash};
use esp_hal::peripherals::FLASH;

use crate::board::EspError;

/// Flash sector size of the P4's SPI NOR.
pub const ERASE_SIZE: usize = 4096;

/// Partition label (same as the ESP-IDF build used).
const LABEL: &str = "storage";

const ESP_FAIL: EspError = EspError(-1);
const ESP_ERR_INVALID_STATE: EspError = EspError(0x103);
const ESP_ERR_NOT_FOUND: EspError = EspError(0x105);

static FLASH_PERIPHERAL: Mutex<RefCell<Option<FLASH<'static>>>> = Mutex::new(RefCell::new(None));

/// Hand over the FLASH peripheral (called by `platform::init`).
pub(crate) fn install(flash: FLASH<'static>) {
    critical_section::with(|cs| *FLASH_PERIPHERAL.borrow_ref_mut(cs) = Some(flash));
}

/// The flash driver, made on first use, behind a spin flag rather than a
/// critical section: a flash operation parks the other core, which must be
/// free to take the IPC interrupt (see the module comment). Holders never
/// await, so a waiter spins only for one operation.
struct SharedFlash {
    busy: AtomicBool,
    flash: UnsafeCell<Option<Flash<'static, Blocking>>>,
}

// SAFETY: `flash` is only touched while `busy` is held (`with_flash`).
unsafe impl Sync for SharedFlash {}

static SHARED: SharedFlash = SharedFlash { busy: AtomicBool::new(false), flash: UnsafeCell::new(None) };

/// Run `f` with the flash driver. `None` if the driver cannot be made.
/// Not reentrant: `f` must not call `with_flash`.
pub(crate) fn with_flash<R>(f: impl FnOnce(&mut Flash<'static, Blocking>) -> R) -> Option<R> {
    while SHARED.busy.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
        core::hint::spin_loop();
    }
    // SAFETY: `busy` is held, so this is the only reference.
    let slot = unsafe { &mut *SHARED.flash.get() };
    if slot.is_none() {
        let peripheral = critical_section::with(|cs| FLASH_PERIPHERAL.borrow_ref_mut(cs).take());
        *slot = peripheral.and_then(|p| Flash::new(p, Config::default()).ok());
    }
    let result = slot.as_mut().map(f);
    SHARED.busy.store(false, Ordering::Release);
    result
}

/// The partition-table entry `pick` chooses, if any.
pub(crate) fn find_partition(pick: impl Fn(&PartitionEntry) -> bool) -> Option<PartitionEntry> {
    with_flash(|flash| {
        let mut buf = [0u8; partitions::PARTITION_TABLE_MAX_LEN];
        let table = partitions::read_partition_table(flash, &mut buf).ok()?;
        table.iter().find(|e| pick(e))
    })
    .flatten()
}

impl NorFlashError for EspError {
    fn kind(&self) -> NorFlashErrorKind {
        NorFlashErrorKind::Other
    }
}

/// The settings partition.
pub struct PartitionFlash {
    entry: PartitionEntry,
    size: u32,
}

impl PartitionFlash {
    /// Find the "storage" partition.
    pub fn open() -> Result<Self, EspError> {
        with_flash(|_| ()).ok_or(ESP_ERR_INVALID_STATE)?;
        let entry = find_partition(|e| e.label_as_str() == LABEL && matches!(e.partition_type(), PartitionType::Data(_)))
            .ok_or(ESP_ERR_NOT_FOUND)?;
        let size = entry.len();
        Ok(Self { entry, size })
    }

    pub fn size(&self) -> u32 {
        self.size
    }
}

impl ErrorType for PartitionFlash {
    type Error = EspError;
}

impl ReadNorFlash for PartitionFlash {
    const READ_SIZE: usize = 1;

    async fn read(&mut self, offset: u32, bytes: &mut [u8]) -> Result<(), EspError> {
        let entry = &self.entry;
        with_flash(|flash| entry.as_flash_region(flash).ok()?.read(offset, bytes).ok()).flatten().ok_or(ESP_FAIL)
    }

    fn capacity(&self) -> usize {
        self.size as usize
    }
}

impl NorFlash for PartitionFlash {
    const WRITE_SIZE: usize = 4;
    const ERASE_SIZE: usize = ERASE_SIZE;

    async fn erase(&mut self, from: u32, to: u32) -> Result<(), EspError> {
        let entry = &self.entry;
        with_flash(|flash| entry.as_flash_region(flash).ok()?.erase(from, to).ok()).flatten().ok_or(ESP_FAIL)
    }

    async fn write(&mut self, offset: u32, bytes: &[u8]) -> Result<(), EspError> {
        let entry = &self.entry;
        with_flash(|flash| entry.as_flash_region(flash).ok()?.write(offset, bytes).ok()).flatten().ok_or(ESP_FAIL)
    }
}

// NOR flash only clears bits on write; the ROM program op allows rewriting a
// word with a subset of its set bits, which sequential-storage relies on.
impl MultiwriteNorFlash for PartitionFlash {}
