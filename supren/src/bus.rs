/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Runtime-selectable peripheral bus wrappers.
//!
//! embassy-rp drivers are generic over the peripheral *instance* — `I2c<'_, I2C0, _>`
//! and `I2c<'_, I2C1, _>` are distinct types — and there is no instance-erased form
//! the way [`embassy_rp::gpio::AnyPin`] erases a GPIO. To let the board pick which
//! controller a task drives at runtime, each per-instance driver is wrapped in an
//! enum here, and we forward the one embedded-hal-async trait that task's driver
//! depends on. Dispatch is a single discriminant branch per bus transaction —
//! negligible next to the I2C/SPI/UART transfer it guards.
//!
//! `BufferedUart` needs no wrapper: it is already instance-erased (it resolves the
//! instance to a `&'static Info` at construction and carries no instance type
//! parameter), so UART0 and UART1 produce the same type.

use embassy_rp::i2c::{Async as I2cAsync, Error as I2cError, I2c};
use embassy_rp::peripherals::{I2C0, I2C1, PIO0, PIO1, PIO2, SPI0, SPI1};
use embassy_rp::pio_programs::ws2812::{Grb, PioWs2812};
use embassy_rp::spi::{Async as SpiAsync, Error as SpiError, Spi};
use embedded_hal_async::i2c::{ErrorType as I2cErrorType, I2c as AsyncI2c, Operation as I2cOp};
use embedded_hal_async::spi::{ErrorType as SpiErrorType, SpiBus};
use smart_leds::RGB8;

// ── I2C ──────────────────────────────────────────────────────────────────────

/// An async I2C bus on either RP2350 controller. Implements
/// [`embedded_hal_async::i2c::I2c`] by forwarding to the active instance, so it
/// satisfies the `I2c` bound on [`crate::driver::mcp23017::Mcp23017`].
pub enum AnyI2c {
    I2c0(I2c<'static, I2C0, I2cAsync>),
    I2c1(I2c<'static, I2C1, I2cAsync>),
}

impl I2cErrorType for AnyI2c {
    type Error = I2cError;
}

impl AsyncI2c for AnyI2c {
    async fn transaction(
        &mut self,
        address: u8,
        operations: &mut [I2cOp<'_>],
    ) -> Result<(), Self::Error> {
        match self {
            AnyI2c::I2c0(b) => b.transaction(address, operations).await,
            AnyI2c::I2c1(b) => b.transaction(address, operations).await,
        }
    }
}

// ── SPI ──────────────────────────────────────────────────────────────────────

/// An async SPI bus on either RP2350 controller. Implements
/// [`embedded_hal_async::spi::SpiBus`] by forwarding to the active instance, so it
/// can back the `ExclusiveDevice` the display driver runs on.
pub enum AnySpiBus {
    Spi0(Spi<'static, SPI0, SpiAsync>),
    Spi1(Spi<'static, SPI1, SpiAsync>),
}

impl SpiErrorType for AnySpiBus {
    type Error = SpiError;
}

impl SpiBus<u8> for AnySpiBus {
    async fn read(&mut self, words: &mut [u8]) -> Result<(), Self::Error> {
        match self {
            AnySpiBus::Spi0(b) => b.read(words).await,
            AnySpiBus::Spi1(b) => b.read(words).await,
        }
    }

    async fn write(&mut self, words: &[u8]) -> Result<(), Self::Error> {
        match self {
            AnySpiBus::Spi0(b) => b.write(words).await,
            AnySpiBus::Spi1(b) => b.write(words).await,
        }
    }

    async fn transfer(&mut self, read: &mut [u8], write: &[u8]) -> Result<(), Self::Error> {
        match self {
            AnySpiBus::Spi0(b) => b.transfer(read, write).await,
            AnySpiBus::Spi1(b) => b.transfer(read, write).await,
        }
    }

    async fn transfer_in_place(&mut self, words: &mut [u8]) -> Result<(), Self::Error> {
        match self {
            AnySpiBus::Spi0(b) => b.transfer_in_place(words).await,
            AnySpiBus::Spi1(b) => b.transfer_in_place(words).await,
        }
    }

    async fn flush(&mut self) -> Result<(), Self::Error> {
        // embassy-rp's `Spi::flush` is a synchronous no-op (returns `Result`, not a
        // future), so it's returned directly rather than awaited.
        match self {
            AnySpiBus::Spi0(b) => b.flush(),
            AnySpiBus::Spi1(b) => b.flush(),
        }
    }
}

// ── NeoPixel (WS2812 over PIO) ─────────────────────────────────────────────────

/// A single-LED WS2812 driver on any of the three PIO blocks. `write` is the only
/// operation the neopixel task performs, so this forwards just that (an inherent
/// method on `PioWs2812`, not a trait).
pub enum AnyWs2812 {
    Pio0(PioWs2812<'static, PIO0, 0, 1, Grb>),
    Pio1(PioWs2812<'static, PIO1, 0, 1, Grb>),
    Pio2(PioWs2812<'static, PIO2, 0, 1, Grb>),
}

impl AnyWs2812 {
    pub async fn write(&mut self, data: &[RGB8; 1]) {
        match self {
            AnyWs2812::Pio0(w) => w.write(data).await,
            AnyWs2812::Pio1(w) => w.write(data).await,
            AnyWs2812::Pio2(w) => w.write(data).await,
        }
    }
}
