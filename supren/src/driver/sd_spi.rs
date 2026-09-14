/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Small SD protocol exchanges use PIO directly; sector payloads retain DMA.
use super::sd_init::{SD_SPI_FREQUENCY, SdBus};
use embedded_hal_async::spi::{ErrorType, SpiBus};

pub struct SdSpiBus {
    inner: SdBus,
    fast: bool,
    small_calls: u8,
}

impl SdSpiBus {
    pub fn new(inner: SdBus) -> Self {
        Self {
            inner,
            fast: false,
            small_calls: 0,
        }
    }

    pub fn set_frequency(&mut self, frequency: u32) {
        self.inner.set_frequency(frequency);
        self.fast = frequency >= SD_SPI_FREQUENCY;
    }

    async fn use_fifo(&mut self, bytes: usize) -> bool {
        if !self.fast || bytes > 8 {
            self.small_calls = 0;
            return false;
        }
        // Busy/token loops must suspend even when every SPI call finishes inline.
        // Keep card timeout futures and executor peers live during slow responses.
        self.small_calls += 1;
        if self.small_calls == 32 {
            self.small_calls = 0;
            embassy_time::Timer::after_micros(1).await;
        }
        true
    }
}

impl ErrorType for SdSpiBus {
    type Error = <SdBus as ErrorType>::Error;
}

impl SpiBus for SdSpiBus {
    async fn read(&mut self, words: &mut [u8]) -> Result<(), Self::Error> {
        if self.use_fifo(words.len()).await {
            self.inner.blocking_read(words)
        } else {
            self.inner.read(words).await
        }
    }
    async fn write(&mut self, words: &[u8]) -> Result<(), Self::Error> {
        if self.use_fifo(words.len()).await {
            self.inner.blocking_write(words)
        } else {
            self.inner.write(words).await
        }
    }
    async fn transfer(&mut self, read: &mut [u8], write: &[u8]) -> Result<(), Self::Error> {
        if self.use_fifo(read.len().max(write.len())).await {
            self.inner.blocking_transfer(read, write)
        } else {
            self.inner.transfer(read, write).await
        }
    }
    async fn transfer_in_place(&mut self, words: &mut [u8]) -> Result<(), Self::Error> {
        if self.use_fifo(words.len()).await {
            self.inner.blocking_transfer_in_place(words)
        } else {
            self.inner.transfer_in_place(words).await
        }
    }
    async fn flush(&mut self) -> Result<(), Self::Error> {
        SpiBus::flush(&mut self.inner).await
    }
}
