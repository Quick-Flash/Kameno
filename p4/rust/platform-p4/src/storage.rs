/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The "storage" flash partition as an `embedded-storage-async` NOR flash,
//! so `sequential-storage` (the settings store) runs on it unchanged.
//! Offsets are partition-relative. The partition is found by label in the
//! on-flash table (`kameno-p4/partitions.csv`) when `open()` runs.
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

use core::cell::RefCell;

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

impl NorFlashError for EspError {
    fn kind(&self) -> NorFlashErrorKind {
        NorFlashErrorKind::Other
    }
}

/// The settings partition.
pub struct PartitionFlash {
    flash: Flash<'static, Blocking>,
    entry: PartitionEntry,
    size: u32,
}

impl PartitionFlash {
    /// Find the "storage" partition. Succeeds once (takes the flash driver).
    pub fn open() -> Result<Self, EspError> {
        let peripheral = critical_section::with(|cs| FLASH_PERIPHERAL.borrow_ref_mut(cs).take()).ok_or(ESP_ERR_INVALID_STATE)?;
        let mut flash = Flash::new(peripheral, Config::default()).map_err(|_| ESP_FAIL)?;
        let mut buf = [0u8; partitions::PARTITION_TABLE_MAX_LEN];
        let table = partitions::read_partition_table(&mut flash, &mut buf).map_err(|_| ESP_FAIL)?;
        let entry = table
            .iter()
            .find(|e| e.label_as_str() == LABEL && matches!(e.partition_type(), PartitionType::Data(_)))
            .ok_or(ESP_ERR_NOT_FOUND)?;
        let size = entry.len();
        Ok(Self { flash, entry, size })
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
        let mut region = self.entry.as_flash_region(&mut self.flash).map_err(|_| ESP_FAIL)?;
        region.read(offset, bytes).map_err(|_| ESP_FAIL)
    }

    fn capacity(&self) -> usize {
        self.size as usize
    }
}

impl NorFlash for PartitionFlash {
    const WRITE_SIZE: usize = 4;
    const ERASE_SIZE: usize = ERASE_SIZE;

    async fn erase(&mut self, from: u32, to: u32) -> Result<(), EspError> {
        let mut region = self.entry.as_flash_region(&mut self.flash).map_err(|_| ESP_FAIL)?;
        region.erase(from, to).map_err(|_| ESP_FAIL)
    }

    async fn write(&mut self, offset: u32, bytes: &[u8]) -> Result<(), EspError> {
        let mut region = self.entry.as_flash_region(&mut self.flash).map_err(|_| ESP_FAIL)?;
        region.write(offset, bytes).map_err(|_| ESP_FAIL)
    }
}

// NOR flash only clears bits on write; the ROM program op allows rewriting a
// word with a subset of its set bits, which sequential-storage relies on.
impl MultiwriteNorFlash for PartitionFlash {}
