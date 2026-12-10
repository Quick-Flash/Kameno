/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Stub: the "storage" flash partition (PLAN.md step 5).

use core::sync::atomic::{AtomicBool, Ordering};

use embedded_storage_async::nor_flash::{ErrorType, MultiwriteNorFlash, NorFlash, NorFlashError, NorFlashErrorKind, ReadNorFlash};

use crate::board::EspError;

/// Flash sector size of the P4's SPI NOR.
pub const ERASE_SIZE: usize = 4096;

/// `ESP_ERR_NOT_SUPPORTED`.
const NOT_SUPPORTED: EspError = EspError(0x106);

impl NorFlashError for EspError {
    fn kind(&self) -> NorFlashErrorKind {
        NorFlashErrorKind::Other
    }
}

/// The settings partition (never constructed yet).
pub struct PartitionFlash {
    size: u32,
}

impl PartitionFlash {
    pub fn open() -> Result<Self, EspError> {
        static WARNED: AtomicBool = AtomicBool::new(false);
        if !WARNED.swap(true, Ordering::Relaxed) {
            log::warn!("storage: not implemented yet (PLAN.md step 5)");
        }
        Err(NOT_SUPPORTED)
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

    async fn read(&mut self, _offset: u32, _bytes: &mut [u8]) -> Result<(), EspError> {
        Err(NOT_SUPPORTED)
    }

    fn capacity(&self) -> usize {
        self.size as usize
    }
}

impl NorFlash for PartitionFlash {
    const WRITE_SIZE: usize = 4;
    const ERASE_SIZE: usize = ERASE_SIZE;

    async fn erase(&mut self, _from: u32, _to: u32) -> Result<(), EspError> {
        Err(NOT_SUPPORTED)
    }

    async fn write(&mut self, _offset: u32, _bytes: &[u8]) -> Result<(), EspError> {
        Err(NOT_SUPPORTED)
    }
}

impl MultiwriteNorFlash for PartitionFlash {}
