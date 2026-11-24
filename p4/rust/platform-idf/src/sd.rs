/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! SD card as a `block-device-driver` device (512-byte blocks), so the same
//! `embedded-fatfs` stack as the RP2350 firmware runs on top.
//!
//! Transfers run on the I/O thread (`offload`), so the executor workers keep
//! polling while the card is busy.

use aligned::{A4, Aligned};
use block_device_driver::BlockDevice;

use crate::board::EspError;

unsafe extern "C" {
    fn supren_sd_init(sector_count: *mut u32, sector_size: *mut u32) -> i32;
    fn supren_sd_read(lba: u32, count: u32, buf: *mut u8) -> i32;
    fn supren_sd_write(lba: u32, count: u32, buf: *const u8) -> i32;
}

pub const BLOCK: usize = 512;

/// The card in the board's microSD slot.
pub struct SdCard {
    sectors: u32,
}

impl SdCard {
    /// Detect and initialize the card.
    pub fn init() -> Result<Self, EspError> {
        let (mut sectors, mut size) = (0u32, 0u32);
        // SAFETY: valid out-pointers.
        let err = unsafe { supren_sd_init(&mut sectors, &mut size) };
        if err != 0 {
            return Err(EspError(err));
        }
        if size as usize != BLOCK {
            return Err(EspError(-2));
        }
        Ok(Self { sectors })
    }

    pub fn sectors(&self) -> u32 {
        self.sectors
    }

    /// Read whole blocks into `buf` (any length that is a multiple of 512).
    pub fn read_raw(&mut self, lba: u32, buf: &mut [u8]) -> Result<(), EspError> {
        let count = (buf.len() / BLOCK) as u32;
        // SAFETY: `buf` holds `count` blocks.
        let err = unsafe { supren_sd_read(lba, count, buf.as_mut_ptr()) };
        if err == 0 { Ok(()) } else { Err(EspError(err)) }
    }
}

impl BlockDevice<BLOCK> for SdCard {
    type Error = EspError;
    type Align = A4;

    async fn read(
        &mut self,
        block_address: u32,
        data: &mut [Aligned<A4, [u8; BLOCK]>],
    ) -> Result<(), Self::Error> {
        let (ptr, count) = (data.as_mut_ptr() as usize, data.len() as u32);
        // On the I/O thread: SDMMC transfers block for their duration.
        // SAFETY: `Aligned<A4, [u8; 512]>` is 512 contiguous bytes (A4
        // alignment adds no padding); `data` stays borrowed until `run`
        // returns.
        let err = crate::offload::run(move || unsafe { supren_sd_read(block_address, count, ptr as *mut u8) }).await;
        if err == 0 { Ok(()) } else { Err(EspError(err)) }
    }

    async fn write(
        &mut self,
        block_address: u32,
        data: &[Aligned<A4, [u8; BLOCK]>],
    ) -> Result<(), Self::Error> {
        let (ptr, count) = (data.as_ptr() as usize, data.len() as u32);
        // SAFETY: as in `read`.
        let err = crate::offload::run(move || unsafe { supren_sd_write(block_address, count, ptr as *const u8) }).await;
        if err == 0 { Ok(()) } else { Err(EspError(err)) }
    }

    async fn size(&mut self) -> Result<u64, Self::Error> {
        Ok(u64::from(self.sectors) * BLOCK as u64)
    }
}
