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
use core::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use embedded_hal_async::spi::{ErrorType, SpiBus};

/// Size of the data blocks whose CRC-16 the DMA sniffer computes.
const BLOCK_BYTES: usize = 512;
/// DMA block CRC acceleration is enabled; validation failure selects software.
pub const DMA_CRC_ENABLED: bool = true;
/// Blocks whose sniffer CRC is compared with the software CRC before it is
/// trusted. A sniffer setup that disagrees (bit order, channel security
/// visibility) is switched off for good and the software CRC takes over.
const SNIFFER_CHECKS: u8 = 4;
/// `BLOCK_CRC` holds nothing.
const NO_CRC: u32 = u32::MAX;

/// CRC-16 the sniffer computed for the block moved by the last sniffed
/// transfer, or `NO_CRC`. Consumed by `block_crc16`. One SD card, one task.
static BLOCK_CRC: AtomicU32 = AtomicU32::new(NO_CRC);
static RX_CHECKS_LEFT: AtomicU8 = AtomicU8::new(SNIFFER_CHECKS);
static TX_CHECKS_LEFT: AtomicU8 = AtomicU8::new(SNIFFER_CHECKS);
static SNIFFER_FAILED: AtomicBool = AtomicBool::new(false);
// Bit 16 tags a received block; low 16 bits hold its CRC.
const RX_CRC: u32 = 1 << 16;
#[cfg(feature = "diagnostics")]
static HARDWARE_BLOCKS: AtomicU32 = AtomicU32::new(0);
#[cfg(feature = "diagnostics")]
static SOFTWARE_FALLBACKS: AtomicU32 = AtomicU32::new(0);
#[cfg(feature = "diagnostics")]
static MISMATCHES: AtomicU32 = AtomicU32::new(0);

// One SD task updates counters. Loads/stores avoid atomic RMW on this hot path.
#[cfg(feature = "diagnostics")]
#[no_panic]
fn count(counter: &AtomicU32) {
    counter.store(
        counter.load(Ordering::Relaxed).wrapping_add(1),
        Ordering::Relaxed,
    );
}

/// Lifetime counters and validation state; reads do not reset producers.
#[cfg(feature = "diagnostics")]
#[no_panic]
pub fn crc_stats() -> (u8, u8, bool, u32, u32, u32) {
    (
        RX_CHECKS_LEFT.load(Ordering::Relaxed),
        TX_CHECKS_LEFT.load(Ordering::Relaxed),
        SNIFFER_FAILED.load(Ordering::Relaxed),
        HARDWARE_BLOCKS.load(Ordering::Relaxed),
        SOFTWARE_FALLBACKS.load(Ordering::Relaxed),
        MISMATCHES.load(Ordering::Relaxed),
    )
}

/// Data-block CRC-16 for `sdspi`: the sniffer's result when the block just
/// moved by DMA, else the software CRC. Replaces a ~9 instruction/byte loop
/// over every 512-byte block.
#[no_panic]
pub fn block_crc16(data: &[u8]) -> u16 {
    let hw = BLOCK_CRC.swap(NO_CRC, Ordering::Relaxed);
    if hw == NO_CRC || data.len() != BLOCK_BYTES {
        #[cfg(feature = "diagnostics")]
        count(&SOFTWARE_FALLBACKS);
        return sdspi::crc16(data);
    }
    let checks = if hw & RX_CRC != 0 {
        &RX_CHECKS_LEFT
    } else {
        &TX_CHECKS_LEFT
    };
    let left = checks.load(Ordering::Relaxed);
    if left > 0 {
        let software = sdspi::crc16(data);
        if software != hw as u16 {
            SNIFFER_FAILED.store(true, Ordering::Relaxed);
            #[cfg(feature = "diagnostics")]
            {
                count(&MISMATCHES);
                count(&SOFTWARE_FALLBACKS);
            }
            return software;
        }
        checks.store(left - 1, Ordering::Relaxed);
    }
    #[cfg(feature = "diagnostics")]
    count(&HARDWARE_BLOCKS);
    hw as u16
}

#[no_panic]
fn sniff_block(len: usize) -> bool {
    DMA_CRC_ENABLED && len == BLOCK_BYTES && !SNIFFER_FAILED.load(Ordering::Relaxed)
}

/// Consecutive small transfers since the last command or DMA block before
/// polling backs off. Command responses arrive within 8 bytes; longer runs
/// are the card preparing a block (data token) or finishing a write (busy).
const POLL_BACKOFF_AFTER: u8 = 8;
/// Pause between polls once backed off. Each poll resumes the whole
/// fatfs/sdspi future stack, so polling a card that is still preparing a
/// block mostly burns CPU; a block becomes available at most this much later.
const POLL_BACKOFF_US: u64 = 50;

enum Plan {
    Dma,
    Fifo,
    FifoAfterBackoff,
}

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

    /// Decide how a transfer of `bytes` runs. Synchronous so the counter and
    /// backoff logic get machine-code proof; only the timer await stays async.
    #[no_panic]
    fn plan(&mut self, bytes: usize) -> Plan {
        if !self.fast || bytes > 8 {
            self.small_calls = 0;
            return Plan::Dma;
        }
        // Busy/token loops must suspend even when every SPI call finishes
        // inline, keeping card timeouts and executor peers live.
        self.small_calls = self.small_calls.saturating_add(1);
        // Lent to the Game Boy session, the card is polled under `block_on`
        // by a runner that waits for it anyway: a pause only delays the
        // block (without them a read took 532 µs instead of 602).
        if self.small_calls > POLL_BACKOFF_AFTER
            && !super::sd_init::CARD_DELAY_POLLS.load(Ordering::Relaxed)
        {
            Plan::FifoAfterBackoff
        } else {
            Plan::Fifo
        }
    }

    #[panic_unproven(
        reason = "async state machine; awaits hardware or timer futures outside driver proof"
    )]
    async fn use_fifo(&mut self, bytes: usize) -> bool {
        match self.plan(bytes) {
            Plan::Dma => false,
            Plan::Fifo => true,
            Plan::FifoAfterBackoff => {
                // Polls the clock instead under `block_on` (Game Boy session).
                embedded_hal_async::delay::DelayNs::delay_us(
                    &mut super::sd_init::CardDelay,
                    POLL_BACKOFF_US as u32,
                )
                .await;
                true
            }
        }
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
        } else if sniff_block(words.len()) {
            let crc = self.inner.write_crc16(words).await?;
            BLOCK_CRC.store(u32::from(crc), Ordering::Relaxed);
            Ok(())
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
        } else if sniff_block(words.len()) {
            let crc = self.inner.transfer_in_place_crc16(words).await?;
            BLOCK_CRC.store(u32::from(crc) | RX_CRC, Ordering::Relaxed);
            Ok(())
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
