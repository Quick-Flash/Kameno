/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! SD card as a `block-device-driver` device (512-byte blocks) on esp-hal's
//! SDMMC host (slot 0, 4-bit), with the `embedded-fatfs` stack on top.
//!
//! The card protocol comes from the `sdio` crate; esp-hal provides its
//! async bus. Transfers are interrupt + IDMAC driven, so the executor keeps
//! running while the card is busy. `init` and `read_raw` are synchronous and
//! spin on the same futures.

use alloc::boxed::Box;
use core::cell::RefCell;
use core::future::Future;
use core::pin::pin;
use core::task::{Context, Poll, Waker};

use aligned::{A4, Aligned};
use block_device_driver::BlockDevice;
use critical_section::Mutex;
use embedded_hal_async::delay::DelayNs;
use esp_hal::Async;
use esp_hal::delay::Delay as BlockingDelay;
use esp_hal::dma::aligned::DmaAlignedRef;
use esp_hal::gpio::{Level, Output, OutputConfig};
use esp_hal::peripherals::{GPIO39, GPIO40, GPIO41, GPIO42, GPIO43, GPIO44, GPIO45, SDHOST};
use esp_hal::sdmmc::{Config, SdHostController, SlotConfig};
use sdio::sd::Card;
use sdio_block_device::BlockDevice as SdioBlockDevice;
use sdio::{Addressable, MmcError};

use crate::board::EspError;

pub const BLOCK: usize = 512;

/// Card clock for data transfer. The `sdio` crate switches the card to high
/// speed (CMD6) above 25 MHz.
const HIGH_SPEED_HZ: u32 = 40_000_000;
const DEFAULT_SPEED_HZ: u32 = 20_000_000;

const ESP_FAIL: i32 = -1;
const ESP_ERR_INVALID_ARG: i32 = 0x102;
const ESP_ERR_INVALID_STATE: i32 = 0x103;
const ESP_ERR_TIMEOUT: i32 = 0x107;
const ESP_ERR_INVALID_CRC: i32 = 0x109;

/// The pins the card slot uses (Waveshare 7B: slot 0, 4-bit, card power
/// through a P-FET on GPIO45, low = on).
pub struct SdPins {
    pub clk: GPIO43<'static>,
    pub cmd: GPIO44<'static>,
    pub d0: GPIO39<'static>,
    pub d1: GPIO40<'static>,
    pub d2: GPIO41<'static>,
    pub d3: GPIO42<'static>,
    pub power: GPIO45<'static>,
}

static PINS: Mutex<RefCell<Option<SdPins>>> = Mutex::new(RefCell::new(None));
static HOST: Mutex<RefCell<Option<SDHOST<'static>>>> = Mutex::new(RefCell::new(None));
static CONTROLLER: Mutex<RefCell<Option<&'static SdHostController<'static>>>> = Mutex::new(RefCell::new(None));

/// Store the SDMMC host for [`controller`]. Call once.
pub(crate) fn install_host(sdhost: SDHOST<'static>) {
    critical_section::with(|cs| *HOST.borrow(cs).borrow_mut() = Some(sdhost));
}

/// The SDMMC host controller, shared by the card (slot 0) and the C6 (slot
/// 1, `hosted`); made on first use.
pub(crate) fn controller() -> Option<&'static SdHostController<'static>> {
    critical_section::with(|cs| {
        let mut slot = CONTROLLER.borrow(cs).borrow_mut();
        if slot.is_none() {
            let host = HOST.borrow(cs).borrow_mut().take()?;
            match SdHostController::new(host, Config::default()) {
                Ok(c) => *slot = Some(Box::leak(Box::new(c))),
                Err(e) => log::warn!("sd: host: {e}"),
            }
        }
        *slot
    })
}

/// Store the card's pins for [`SdCard::init`]. Call once.
pub fn install(pins: SdPins) {
    critical_section::with(|cs| *PINS.borrow(cs).borrow_mut() = Some(pins));
}

type Slot = esp_hal::sdmmc::Slot<'static, 0, Async>;
type Device = sdio::BlockDevice<Card, Slot, Delay, BLOCK>;

/// Delay that yields until a deadline. `embassy_time` timers reject
/// `block_on`'s no-op waker, but a yield works under both: `block_on` polls
/// again at once, and the executor runs other tasks meanwhile (the card's
/// busy polling after a write took a core for ~1 s per save when this spun).
pub(crate) struct Delay;

impl DelayNs for Delay {
    async fn delay_ns(&mut self, ns: u32) {
        let deadline = crate::now_us() + u64::from(ns).div_ceil(1000);
        while crate::now_us() < deadline {
            // Yield once: pending now, ready on the next poll.
            let mut yielded = false;
            core::future::poll_fn(|cx| {
                if yielded {
                    return Poll::Ready(());
                }
                yielded = true;
                cx.waker().wake_by_ref();
                Poll::Pending
            })
            .await;
        }
    }
}

fn esp_error(e: MmcError) -> EspError {
    log::warn!("sd: {e}");
    EspError(match e {
        MmcError::Timeout => ESP_ERR_TIMEOUT,
        MmcError::Crc => ESP_ERR_INVALID_CRC,
        _ => ESP_FAIL,
    })
}

/// Poll `f` to completion on the calling core (the wakers are not needed:
/// every poll re-checks the hardware and the clock).
fn block_on<F: Future>(f: F) -> F::Output {
    let mut f = pin!(f);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
    }
}

/// The card in the board's microSD slot.
pub struct SdCard {
    dev: Device,
    sectors: u32,
    /// Another card answered after an error: nothing more goes to it, as the
    /// file system in memory is the first one's.
    swapped: bool,
    /// Keeps the card power pin driven.
    _power: Output<'static>,
}

impl SdCard {
    /// Set up the slot and initialize the card in it.
    pub fn init() -> Result<Self, EspError> {
        let mut card = Self::slot()?;
        block_on(card.connect())?;
        Ok(card)
    }

    /// Power the slot; [`connect`](Self::connect) then looks for a card.
    pub fn slot() -> Result<Self, EspError> {
        let pins = critical_section::with(|cs| PINS.borrow(cs).borrow_mut().take())
            .ok_or(EspError(ESP_ERR_INVALID_STATE))?;

        // Low = card power on. The host controller then brings up LDO
        // channel 4 (SD IO level); give the card time to settle.
        let power = Output::new(pins.power, Level::Low, OutputConfig::default());
        let controller = controller().ok_or(EspError(ESP_FAIL))?;
        BlockingDelay::new().delay_millis(20);
        let slot = controller
            .slot::<0>(SlotConfig::default())
            .map_err(|e| {
                log::warn!("sd: slot: {e}");
                EspError(ESP_FAIL)
            })?
            .with_clk(pins.clk)
            .with_cmd(pins.cmd)
            .with_data0(pins.d0)
            .with_data1(pins.d1)
            .with_data2(pins.d2)
            .with_data3(pins.d3)
            .into_async();

        Ok(Self { dev: Device::new_uninit(slot, Delay), sectors: 0, swapped: false, _power: power })
    }

    /// Initialize the card in the slot. Fails without one; may be tried again.
    pub async fn connect(&mut self) -> Result<(), EspError> {
        if self.dev.reacquire(HIGH_SPEED_HZ).await.is_err() {
            self.dev.reacquire(DEFAULT_SPEED_HZ).await.map_err(|e| match e {
                MmcError::Timeout => EspError(ESP_ERR_TIMEOUT),
                _ => EspError(ESP_FAIL),
            })?;
        }
        log::info!("sd: card clock {} Hz", self.dev.freq());
        self.sectors = u32::try_from(self.dev.card().capacity_bytes() / BLOCK as u64).unwrap_or(u32::MAX);
        Ok(())
    }

    /// Identify the card again after a failed transfer. Without this the `sdio`
    /// crate sends a stop command before each later transfer, and a card with
    /// nothing to stop never answers it.
    async fn recover(&mut self) -> Result<(), EspError> {
        let serial = self.dev.card().cid.serial();
        self.connect().await?;
        if self.dev.card().cid.serial() != serial {
            log::warn!("sd: another card; restart to use it");
            self.swapped = true;
            return Err(EspError(ESP_ERR_INVALID_STATE));
        }
        Ok(())
    }

    pub fn sectors(&self) -> u32 {
        self.sectors
    }

    /// Read whole blocks into `buf` (a multiple of 512 bytes, 4-byte aligned).
    pub fn read_raw(&mut self, lba: u32, buf: &mut [u8]) -> Result<(), EspError> {
        // SAFETY: `Aligned<A4, [u8; 512]>` is 512 bytes with alignment 4 and
        // no padding, valid for any bit pattern.
        let (head, blocks, tail) = unsafe { buf.align_to_mut::<Aligned<A4, [u8; BLOCK]>>() };
        if !head.is_empty() || !tail.is_empty() {
            return Err(EspError(ESP_ERR_INVALID_ARG));
        }
        block_on(self.read_blocks(lba, blocks))
    }

    async fn read_blocks(&mut self, lba: u32, blocks: &mut [Aligned<A4, [u8; BLOCK]>]) -> Result<(), EspError> {
        if self.swapped {
            return Err(EspError(ESP_ERR_INVALID_STATE));
        }
        let step = chunk_blocks(blocks.as_ptr() as usize);
        let mut lba = lba;
        for chunk in blocks.chunks_mut(step) {
            write_back(chunk);
            if let Err(e) = SdioBlockDevice::read(&mut self.dev, lba, chunk).await {
                esp_error(e);
                self.recover().await?;
                write_back(chunk);
                SdioBlockDevice::read(&mut self.dev, lba, chunk).await.map_err(esp_error)?;
            }
            lba += chunk.len() as u32;
        }
        Ok(())
    }

    async fn write_blocks(&mut self, lba: u32, blocks: &[Aligned<A4, [u8; BLOCK]>]) -> Result<(), EspError> {
        if self.swapped {
            return Err(EspError(ESP_ERR_INVALID_STATE));
        }
        let step = chunk_blocks(blocks.as_ptr() as usize);
        let mut lba = lba;
        for chunk in blocks.chunks(step) {
            if let Err(e) = SdioBlockDevice::write(&mut self.dev, lba, chunk).await {
                esp_error(e);
                self.recover().await?;
                SdioBlockDevice::write(&mut self.dev, lba, chunk).await.map_err(esp_error)?;
            }
            lba += chunk.len() as u32;
        }
        Ok(())
    }
}

/// Before a read into `chunk`. esp-hal invalidates an aligned destination only
/// after the DMA. Write back lines the CPU dirtied first, or one evicted during
/// the transfer overwrites the card's data (the first async read after boot
/// returned zeros: "SD: no MBR" on some builds).
fn write_back(chunk: &mut [Aligned<A4, [u8; BLOCK]>]) {
    // SAFETY: a writeback only copies cached bytes to memory.
    unsafe { DmaAlignedRef::new_unchecked(core::slice::from_raw_parts(chunk.as_ptr().cast::<u8>(), core::mem::size_of_val(chunk))) }.writeback();
}

/// Blocks per card command. esp-hal's IDMAC ring holds 4 descriptors of 4 KiB
/// and refills them from the interrupt handler, but it reads the descriptors
/// through the CPU cache without invalidating them, so the refill never
/// happens and longer transfers fail with a DMA error. Keep every transfer
/// within the ring: 32 blocks if the buffer is cache-line aligned, else 16
/// (an unaligned head and tail are bounced and take two descriptors). The
/// line is 128 bytes for PSRAM (esp-hal assumes the larger L2 line), 64 for
/// internal RAM; 128 covers both. A 64-aligned PSRAM buffer read 32 blocks
/// at a time overran the ring and left the card timing out until reset.
fn chunk_blocks(addr: usize) -> usize {
    if addr % 128 == 0 { 32 } else { 16 }
}

impl BlockDevice<BLOCK> for SdCard {
    type Error = EspError;
    type Align = A4;

    async fn read(&mut self, block_address: u32, data: &mut [Aligned<A4, [u8; BLOCK]>]) -> Result<(), Self::Error> {
        self.read_blocks(block_address, data).await
    }

    async fn write(&mut self, block_address: u32, data: &[Aligned<A4, [u8; BLOCK]>]) -> Result<(), Self::Error> {
        self.write_blocks(block_address, data).await
    }

    async fn size(&mut self) -> Result<u64, Self::Error> {
        Ok(u64::from(self.sectors) * BLOCK as u64)
    }
}
