/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! SD card power-up/negotiation sequence, shared by `audio_task` (which
//! layers MBR+FAT on top for music/upload) and mass-storage boot mode
//! (which uses the raw block device directly). Extracted verbatim from
//! `audio_task` â€” no behavior change to the existing call site.

use supren_no_panic::panic_unproven;

use core::sync::atomic::{AtomicBool, Ordering};
use embassy_rp::gpio::Output;
use embassy_rp::peripherals::PIO0;
use embassy_rp::pio_programs::spi::Spi as PioSpi;
use embassy_rp::spi::Async;
use embassy_time::{Duration, Instant, Timer};
use embedded_hal_bus::spi::ExclusiveDevice;

pub type SdBus = PioSpi<'static, PIO0, 2, Async>;
pub type SdDevice = ExclusiveDevice<super::sd_spi::SdSpiBus, Output<'static>, CardDelay>;
pub type SdCard = sdspi::SdSpi<SdDevice, CardDelay, aligned::A4>;

/// Set while the card is driven by `block_on` (the Game Boy session), where
/// `embassy_time::Timer` cannot run: delays then poll the clock instead.
pub static CARD_DELAY_POLLS: AtomicBool = AtomicBool::new(false);

/// The card driver's delays and timeouts.
#[derive(Clone, Copy)]
pub struct CardDelay;

impl embedded_hal_async::delay::DelayNs for CardDelay {
    #[panic_unproven(reason = "async state machine; awaits timer futures outside driver proof")]
    async fn delay_ns(&mut self, ns: u32) {
        let duration = Duration::from_nanos(u64::from(ns));
        if !CARD_DELAY_POLLS.load(Ordering::Acquire) {
            Timer::after(duration).await;
            return;
        }
        let end = Instant::now() + duration;
        core::future::poll_fn(|cx| {
            if Instant::now() >= end {
                core::task::Poll::Ready(())
            } else {
                cx.waker().wake_by_ref();
                core::task::Poll::Pending
            }
        })
        .await;
    }
}

pub const SD_SPI_FREQUENCY: u32 = 18_000_000;

#[panic_unproven(reason = "RTT logger acquire/release can panic on reentrant or unpaired logging")]
pub fn log_sd_error(error: sdspi::Error) {
    match error {
        sdspi::Error::ChipSelect => defmt::error!("Audio BFF SD error: chip select"),
        sdspi::Error::SpiError => defmt::error!("Audio BFF SD error: SPI"),
        sdspi::Error::Timeout => defmt::error!("Audio BFF SD error: timeout"),
        sdspi::Error::UnsupportedCard => defmt::error!("Audio BFF SD error: unsupported card"),
        sdspi::Error::Cmd58Error => defmt::error!("Audio BFF SD error: CMD58"),
        sdspi::Error::Cmd59Error => defmt::error!("Audio BFF SD error: CMD59"),
        sdspi::Error::RegisterError(value) => {
            defmt::error!("Audio BFF SD error: register {}", value);
        }
        sdspi::Error::CrcMismatch(card, calculated) => {
            defmt::error!(
                "Audio BFF SD error: CRC mismatch {} != {}",
                card,
                calculated
            );
        }
        sdspi::Error::NotInitialized => defmt::error!("Audio BFF SD error: not initialized"),
        sdspi::Error::WriteError => defmt::error!("Audio BFF SD error: write"),
        _ => defmt::error!("Audio BFF SD error: unknown"),
    }
}

/// Negotiate the SD card up to its 18MHz operating clock. Returns the
/// initialized card plus its reported size in bytes.
#[panic_unproven(
    reason = "async state machine; awaits hardware or timer futures outside driver proof"
)]
pub async fn init_sd_card(mut spi: SdBus, mut cs: Output<'static>) -> Result<(SdCard, u64), ()> {
    defmt::info!("Audio BFF initializing SD");
    if sdspi::sd_init(&mut spi, &mut cs).await.is_err() {
        defmt::error!("Audio BFF SD startup clocks failed");
        return Err(());
    }
    let device = match ExclusiveDevice::new(super::sd_spi::SdSpiBus::new(spi), cs, CardDelay) {
        Ok(device) => device,
        Err(_) => {
            defmt::error!("Audio BFF SD CS setup failed");
            return Err(());
        }
    };
    let mut card = SdCard::new(device, CardDelay);
    card.set_block_crc16(super::sd_spi::block_crc16);
    defmt::info!("Audio BFF probing SD card");
    if let Err(error) = card.init().await {
        log_sd_error(error);
        return Err(());
    }
    let size = match card.size().await {
        Ok(size) => size,
        Err(error) => {
            let _ = error;
            defmt::error!("Audio BFF SD size failed");
            return Err(());
        }
    };
    defmt::info!("Audio BFF SD card ready: {} bytes", size);
    card.spi().bus_mut().set_frequency(SD_SPI_FREQUENCY);
    defmt::info!("Audio BFF SD speed set to {} Hz", SD_SPI_FREQUENCY);

    Ok((card, size))
}
