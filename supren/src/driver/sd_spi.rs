/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Small SD protocol exchanges use PIO directly; sector payloads retain DMA.
//!
//! Measured while streaming music (2 KB reads, 50 µs poll backoff): SD_CARD
//! ~33‰ of one core. Byte transfers, DMA and the filesystem layers account
//! for under ~10‰; up to ~20‰ (~115 µs per 512-byte block) is software
//! inside `sdspi` and `embedded_hal_bus::ExclusiveDevice`. Next step if it
//! matters: vendor `sdspi` and instrument it; suspects are its per-call
//! `with_timeout` (a fresh timer armed for every token/response wait) and
//! per-byte transaction handling.
use supren_no_panic::{no_panic, panic_unproven};

use super::sd_init::{SD_SPI_FREQUENCY, SdBus};
use embedded_hal_async::spi::{ErrorType, SpiBus};

/// Consecutive small transfers since the last command or DMA block before
/// polling backs off. Command responses arrive within 8 bytes; longer runs
/// are the card preparing a block (data token) or finishing a write (busy).
const POLL_BACKOFF_AFTER: u8 = 8;
/// Pause between polls once backed off. Each poll resumes the whole
/// fatfs/sdspi future stack, so polling a card that is still preparing a
/// block mostly burns CPU; a block becomes available at most this much later.
const POLL_BACKOFF_US: u64 = 50;

pub struct SdSpiBus {
    inner: SdBus,
    fast: bool,
    small_calls: u8,
}

impl SdSpiBus {
    #[no_panic]
    pub fn new(inner: SdBus) -> Self {
        Self {
            inner,
            fast: false,
            small_calls: 0,
        }
    }

    #[no_panic]
    pub fn set_frequency(&mut self, frequency: u32) {
        self.inner.set_frequency(frequency);
        self.fast = frequency >= SD_SPI_FREQUENCY;
    }

    #[panic_unproven(
        reason = "async state machine; awaits hardware or timer futures outside driver proof"
    )]
    async fn use_fifo(&mut self, bytes: usize) -> bool {
        if !self.fast || bytes > 8 {
            self.small_calls = 0;
            return false;
        }
        // Busy/token loops must suspend even when every SPI call finishes
        // inline, keeping card timeouts and executor peers live.
        self.small_calls = self.small_calls.saturating_add(1);
        if self.small_calls > POLL_BACKOFF_AFTER {
            embassy_time::Timer::after_micros(POLL_BACKOFF_US).await;
        }
        true
    }
}

impl ErrorType for SdSpiBus {
    type Error = <SdBus as ErrorType>::Error;
}

impl SpiBus for SdSpiBus {
    #[panic_unproven(
        reason = "async state machine; awaits hardware or timer futures outside driver proof"
    )]
    async fn read(&mut self, words: &mut [u8]) -> Result<(), Self::Error> {
        if self.use_fifo(words.len()).await {
            self.inner.blocking_read(words)
        } else {
            self.inner.read(words).await
        }
    }
    #[panic_unproven(
        reason = "async state machine; awaits hardware or timer futures outside driver proof"
    )]
    async fn write(&mut self, words: &[u8]) -> Result<(), Self::Error> {
        // A write starts a new command; its response polls count from here.
        self.small_calls = 0;
        if self.use_fifo(words.len()).await {
            self.inner.blocking_write(words)
        } else {
            self.inner.write(words).await
        }
    }
    #[panic_unproven(
        reason = "async state machine; awaits hardware or timer futures outside driver proof"
    )]
    async fn transfer(&mut self, read: &mut [u8], write: &[u8]) -> Result<(), Self::Error> {
        if self.use_fifo(read.len().max(write.len())).await {
            self.inner.blocking_transfer(read, write)
        } else {
            self.inner.transfer(read, write).await
        }
    }
    #[panic_unproven(
        reason = "async state machine; awaits hardware or timer futures outside driver proof"
    )]
    async fn transfer_in_place(&mut self, words: &mut [u8]) -> Result<(), Self::Error> {
        if self.use_fifo(words.len()).await {
            self.inner.blocking_transfer_in_place(words)
        } else {
            self.inner.transfer_in_place(words).await
        }
    }
    #[panic_unproven(
        reason = "async state machine; awaits hardware or timer futures outside driver proof"
    )]
    async fn flush(&mut self) -> Result<(), Self::Error> {
        SpiBus::flush(&mut self.inner).await
    }
}
