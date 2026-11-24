/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The "storage" flash partition as an `embedded-storage-async` NOR flash,
//! so `sequential-storage` (the RP2350 firmware's settings store) runs on
//! it unchanged. Offsets are partition-relative.
//!
//! ESP-IDF performs the flash operation synchronously (it pauses the other
//! core's cache access for the duration), so calls block the caller.

use embedded_storage_async::nor_flash::{ErrorType, MultiwriteNorFlash, NorFlash, NorFlashError, NorFlashErrorKind, ReadNorFlash};

use crate::board::EspError;

unsafe extern "C" {
    fn supren_storage_open(size: *mut u32, erase_size: *mut u32) -> i32;
    fn supren_storage_read(offset: u32, buf: *mut u8, len: u32) -> i32;
    fn supren_storage_write(offset: u32, buf: *const u8, len: u32) -> i32;
    fn supren_storage_erase(offset: u32, len: u32) -> i32;
}

/// Flash sector size of the P4's SPI NOR.
pub const ERASE_SIZE: usize = 4096;

impl NorFlashError for EspError {
    fn kind(&self) -> NorFlashErrorKind {
        NorFlashErrorKind::Other
    }
}

/// The settings partition.
pub struct PartitionFlash {
    size: u32,
}

impl PartitionFlash {
    pub fn open() -> Result<Self, EspError> {
        let (mut size, mut erase) = (0u32, 0u32);
        // SAFETY: valid out-pointers.
        let err = unsafe { supren_storage_open(&mut size, &mut erase) };
        if err != 0 {
            return Err(EspError(err));
        }
        if erase as usize != ERASE_SIZE {
            return Err(EspError(-3));
        }
        Ok(Self { size })
    }

    pub fn size(&self) -> u32 {
        self.size
    }
}

fn check(code: i32) -> Result<(), EspError> {
    if code == 0 { Ok(()) } else { Err(EspError(code)) }
}

impl ErrorType for PartitionFlash {
    type Error = EspError;
}

impl ReadNorFlash for PartitionFlash {
    const READ_SIZE: usize = 1;

    async fn read(&mut self, offset: u32, bytes: &mut [u8]) -> Result<(), EspError> {
        // SAFETY: `bytes` is valid for its length.
        check(unsafe { supren_storage_read(offset, bytes.as_mut_ptr(), bytes.len() as u32) })
    }

    fn capacity(&self) -> usize {
        self.size as usize
    }
}

impl NorFlash for PartitionFlash {
    const WRITE_SIZE: usize = 4;
    const ERASE_SIZE: usize = ERASE_SIZE;

    async fn erase(&mut self, from: u32, to: u32) -> Result<(), EspError> {
        // SAFETY: plain driver call; the partition API bounds-checks.
        check(unsafe { supren_storage_erase(from, to - from) })
    }

    async fn write(&mut self, offset: u32, bytes: &[u8]) -> Result<(), EspError> {
        // SAFETY: `bytes` is valid for its length.
        check(unsafe { supren_storage_write(offset, bytes.as_ptr(), bytes.len() as u32) })
    }
}

// NOR flash only clears bits on write; ESP-IDF allows rewriting a word with
// a subset of its set bits, which sequential-storage relies on.
impl MultiwriteNorFlash for PartitionFlash {}
