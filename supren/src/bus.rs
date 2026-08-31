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

use embassy_rp::dma;
use embassy_rp::i2c::{Async as I2cAsync, Error as I2cError, I2c};
use embassy_rp::peripherals::{I2C0, I2C1, PIO0, PIO1, PIO2};
use embassy_rp::pio::StateMachine;
use embassy_rp::pio_programs::ws2812::{Grb, PioWs2812};
use embedded_hal_async::i2c::{ErrorType as I2cErrorType, I2c as AsyncI2c, Operation as I2cOp};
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

// ── PIO Display SPI (type-erased state machine) ────────────────────────────────

/// A type-erased PIO state machine on SM1 of any PIO block. The display and
/// NeoPixel share the same PIO (different SMs, same instruction memory);
/// the NeoPixel uses SM0 and the display uses SM1. This enum hides the PIO
/// instance type so [`crate::driver::pio_spi::PioDisplay`] can be non-generic.
pub enum AnyPioSm {
    Pio0(StateMachine<'static, PIO0, 1>),
    #[allow(dead_code)]
    Pio1(StateMachine<'static, PIO1, 1>),
    #[allow(dead_code)]
    Pio2(StateMachine<'static, PIO2, 1>),
}

impl AnyPioSm {
    pub fn tx_empty(&mut self) -> bool {
        match self {
            AnyPioSm::Pio0(sm) => sm.tx().empty(),
            AnyPioSm::Pio1(sm) => sm.tx().empty(),
            AnyPioSm::Pio2(sm) => sm.tx().empty(),
        }
    }

    pub fn tx_stalled(&mut self) -> bool {
        match self {
            AnyPioSm::Pio0(sm) => sm.tx().stalled(),
            AnyPioSm::Pio1(sm) => sm.tx().stalled(),
            AnyPioSm::Pio2(sm) => sm.tx().stalled(),
        }
    }

    pub fn tx_try_push(&mut self, v: u32) -> bool {
        match self {
            AnyPioSm::Pio0(sm) => sm.tx().try_push(v),
            AnyPioSm::Pio1(sm) => sm.tx().try_push(v),
            AnyPioSm::Pio2(sm) => sm.tx().try_push(v),
        }
    }

    pub async fn tx_dma_push(&mut self, ch: &mut dma::Channel<'_>, data: &[u8]) {
        match self {
            AnyPioSm::Pio0(sm) => sm.tx().dma_push(ch, data, false).await,
            AnyPioSm::Pio1(sm) => sm.tx().dma_push(ch, data, false).await,
            AnyPioSm::Pio2(sm) => sm.tx().dma_push(ch, data, false).await,
        }
    }
}

// ── NeoPixel (WS2812 over PIO) ─────────────────────────────────────────────────

/// A single-LED WS2812 driver on any of the three PIO blocks. `write` is the only
/// operation the neopixel task performs, so this forwards just that (an inherent
/// method on `PioWs2812`, not a trait).
pub enum AnyWs2812 {
    Pio0(PioWs2812<'static, PIO0, 0, 1, Grb>),
    #[allow(dead_code)]
    Pio1(PioWs2812<'static, PIO1, 0, 1, Grb>),
    #[allow(dead_code)]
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
