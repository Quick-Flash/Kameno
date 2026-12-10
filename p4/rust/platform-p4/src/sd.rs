/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Stub: SD card as a `block-device-driver` device (PLAN.md step 7).

use core::sync::atomic::{AtomicBool, Ordering};

use aligned::{A4, Aligned};
use block_device_driver::BlockDevice;

use crate::board::EspError;

pub const BLOCK: usize = 512;

/// `ESP_ERR_NOT_SUPPORTED`.
const NOT_SUPPORTED: EspError = EspError(0x106);

/// The card in the board's microSD slot (never constructed yet).
pub struct SdCard {
    sectors: u32,
}

impl SdCard {
    /// Detect and initialize the card.
    pub fn init() -> Result<Self, EspError> {
        static WARNED: AtomicBool = AtomicBool::new(false);
        if !WARNED.swap(true, Ordering::Relaxed) {
            log::warn!("sd: not implemented yet (PLAN.md step 7)");
        }
        Err(NOT_SUPPORTED)
    }

    pub fn sectors(&self) -> u32 {
        self.sectors
    }

    /// Read whole blocks into `buf` (any length that is a multiple of 512).
    pub fn read_raw(&mut self, _lba: u32, _buf: &mut [u8]) -> Result<(), EspError> {
        Err(NOT_SUPPORTED)
    }
}

impl BlockDevice<BLOCK> for SdCard {
    type Error = EspError;
    type Align = A4;

    async fn read(&mut self, _block_address: u32, _data: &mut [Aligned<A4, [u8; BLOCK]>]) -> Result<(), Self::Error> {
        Err(NOT_SUPPORTED)
    }

    async fn write(&mut self, _block_address: u32, _data: &[Aligned<A4, [u8; BLOCK]>]) -> Result<(), Self::Error> {
        Err(NOT_SUPPORTED)
    }

    async fn size(&mut self) -> Result<u64, Self::Error> {
        Ok(u64::from(self.sectors) * BLOCK as u64)
    }
}
