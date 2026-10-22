/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! TX-only PIO SPI driver for ST7789 display.
//!
//! Replaces the hardware PL022 SPI + `lcd_async` + `ExclusiveDevice` stack with a
//! two-instruction PIO program that shifts data out with side-set clock. CS and DC
//! are controlled directly as GPIO outputs, eliminating the per-transaction
//! DMA-setup + CS-toggling overhead that made small command writes (CASET, RASET,
//! RAMWR) disproportionately expensive.
//!
//! One strip update goes from **7 separate DMA transactions** (hardware SPI path)
//! to **1 DMA transfer** for pixel data + a handful of blocking FIFO pushes for
//! the 10 command/parameter bytes, cutting per-strip SPI overhead from ~650 µs to
//! near zero.
//!
//! The PIO fractional clock divider also gives exact frequency control — no more
//! rounding to even prescaler values as with the PL022.
//!
//! ## Two-phase construction
//!
//! The display shares a PIO block with the NeoPixel (different state machines,
//! same instruction memory). Because `Common<PIO>` is needed to load the SPI
//! program and claim PIO pins, the SM must be configured *inside* the PIO match
//! arm (where `Common` is alive). The DC/CS/reset GPIO outputs come from the
//! pin pool, which is populated *after* bus pins are taken. So construction is
//! split:
//!
//! 1. [`configure_sm`] — call inside the PIO match arm (loads program, sets up SM).
//! 2. [`PioDisplay::new`] — call after the pool sweep, wrapping the configured SM
//!    with the GPIO outputs and DMA channel.

use supren_no_panic::{no_panic, panic_unproven};

use embassy_rp::Peri;
use embassy_rp::clocks::clk_sys_freq;
use embassy_rp::dma;
use embassy_rp::gpio::{Level, Output};
use embassy_rp::pio::{
    Common, Config, Direction, FifoJoin, Instance, PioPin, ShiftDirection, StateMachine,
};
use embedded_hal_async::delay::DelayNs;
use fixed::types::extra::U8;

use super::PioSetupError;
use crate::bus::AnyPioSm;

// ── ST7789 DCS commands used by this driver ─────────────────────────────────
const CMD_EXIT_SLEEP: u8 = 0x11;
const CMD_ENTER_NORMAL: u8 = 0x13;
const CMD_INVERT_ON: u8 = 0x21;
const CMD_DISPLAY_ON: u8 = 0x29;
const CMD_CASET: u8 = 0x2A;
const CMD_RASET: u8 = 0x2B;
const CMD_RAMWR: u8 = 0x2C;
#[allow(dead_code)]
const CMD_VSCRDEF: u8 = 0x33;
const CMD_MADCTL: u8 = 0x36;
#[allow(dead_code)]
const CMD_VSCSAD: u8 = 0x37;
const CMD_PIXFMT: u8 = 0x3A;

/// Load the PIO SPI program and configure a state machine for TX-only display
/// SPI. Call this while `Common` is still alive (inside the PIO match arm that
/// also builds the NeoPixel). On success, SM is already enabled and clocked.
/// Return setup failures instead of panicking. Failed configuration releases
/// program memory before returning and does not enable SM.
#[no_panic]
#[inline(never)] // Keep error returns separate from caller's RTT logging path.
pub fn configure_sm<'d, PIO: Instance, const SM: usize, const SPI_FREQ: u32>(
    pio: &mut Common<'d, PIO>,
    sm: &mut StateMachine<'d, PIO, SM>,
    clk_pin: Peri<'d, impl PioPin>,
    mosi_pin: Peri<'d, impl PioPin>,
) -> Result<(), PioSetupError> {
    // Two instructions, 2 PIO cycles per bit:
    //   out pins, 1   side 0    ; shift out MSB, SCK low
    //   nop            side 1    ; SCK high (display captures on rising edge)
    let prg = pio::pio_asm!(
        ".side_set 1",
        ".wrap_target",
        "out pins, 1 side 0",
        "nop         side 1",
        ".wrap",
    );
    let loaded = pio.try_load_program(&prg.program)?;

    let clk = pio.make_pio_pin(clk_pin);
    let mosi = pio.make_pio_pin(mosi_pin);

    let mut cfg = Config::default();
    if let Err(error) = cfg.try_use_program(&loaded, &[&clk]) {
        // SAFETY: newly allocated program was never installed in a state machine.
        unsafe { pio.free_instr(loaded.used_memory) };
        return Err(error.into());
    }
    cfg.set_out_pins(&[&mosi]);

    cfg.fifo_join = FifoJoin::TxOnly; // 8-deep TX FIFO, no RX needed
    cfg.shift_out.auto_fill = true;
    cfg.shift_out.direction = ShiftDirection::Left; // MSB first
    cfg.shift_out.threshold = 8; // autopull after 8 bits (byte-at-a-time)

    // clkdiv = sys_freq / (spi_freq * 2)  [2 PIO cycles per SPI bit]
    cfg.clock_divider = calc_clkdiv::<SPI_FREQ>();

    if let Err(error) = sm.try_set_config(&cfg) {
        // SAFETY: validation failure leaves SM registers unchanged, so no SM
        // can reference this newly allocated program.
        unsafe { pio.free_instr(loaded.used_memory) };
        return Err(error.into());
    }
    sm.set_pins(Level::Low, &[&clk, &mosi]);
    sm.set_pin_dirs(Direction::Out, &[&clk, &mosi]);
    sm.set_enable(true);
    Ok(())
}

/// TX-only PIO SPI display driver.
///
/// Owns a type-erased PIO state machine ([`AnyPioSm`]), a DMA channel, and the
/// DC/CS/reset GPIO lines. All display operations go through this single
/// struct — no `ExclusiveDevice`, no `SpiInterface`, no `lcd_async::Display`.
pub struct PioDisplay {
    sm: AnyPioSm,
    dma_ch: dma::Channel<'static>,
    dc: Output<'static>,
    cs: Output<'static>,
    reset: Output<'static>,
}

impl PioDisplay {
    /// Wrap a pre-configured SM (from [`configure_sm`]) with the GPIO outputs
    /// and DMA channel to form a complete display driver.
    #[no_panic]
    pub fn new(
        sm: AnyPioSm,
        dma_ch: dma::Channel<'static>,
        dc: Output<'static>,
        cs: Output<'static>,
        reset: Output<'static>,
    ) -> Self {
        Self {
            sm,
            dma_ch,
            dc,
            cs,
            reset,
        }
    }

    // ── Low-level helpers ───────────────────────────────────────────────

    /// Spin until the TX FIFO is drained and the SM has stalled (all bits
    /// shifted out). Call between DC/CS transitions to ensure the previous
    /// data is fully on the wire.
    #[inline]
    #[no_panic]
    fn wait_idle(&mut self) {
        while !self.sm.tx_empty() {}
        // Clear any prior stall flag, then wait for a fresh stall.
        self.sm.tx_stalled();
        while !self.sm.tx_stalled() {}
    }

    /// Push a single byte into the TX FIFO, blocking if full.
    #[inline]
    #[no_panic]
    fn push_byte(&mut self, b: u8) {
        let word = (b as u32) << 24;
        while !self.sm.tx_try_push(word) {}
    }

    /// Push several bytes into the TX FIFO, blocking per-byte if needed.
    #[no_panic]
    fn push_bytes(&mut self, data: &[u8]) {
        for &b in data {
            self.push_byte(b);
        }
    }

    // ── Command / data protocol ─────────────────────────────────────────

    /// Send a DCS command byte + optional parameter bytes.
    #[no_panic]
    fn send_command(&mut self, cmd: u8, params: &[u8]) {
        self.wait_idle();
        self.dc.set_low();
        self.push_byte(cmd);
        if !params.is_empty() {
            self.wait_idle();
            self.dc.set_high();
            self.push_bytes(params);
        }
        // Leave DC high for subsequent data phases.
        self.wait_idle();
        self.dc.set_high();
    }

    /// Set the CASET + RASET + RAMWR window for a region of the display.
    /// After this call, one or more [`send_pixels`] calls stream pixel data
    /// into this window sequentially — the display auto-increments its write
    /// pointer, so no per-strip CASET/RASET overhead is needed.
    #[no_panic]
    pub fn begin_window(&mut self, x: u16, y: u16, w: u16, h: u16) {
        let ex = x + w - 1;
        let ey = y + h - 1;

        // CASET
        self.send_command(
            CMD_CASET,
            &[(x >> 8) as u8, x as u8, (ex >> 8) as u8, ex as u8],
        );
        // RASET
        self.send_command(
            CMD_RASET,
            &[(y >> 8) as u8, y as u8, (ey >> 8) as u8, ey as u8],
        );
        // RAMWR command byte
        self.wait_idle();
        self.dc.set_low();
        self.push_byte(CMD_RAMWR);
        self.wait_idle();
        self.dc.set_high();
    }

    /// DMA pixel data into the current RAMWR window. Call [`begin_window`]
    /// first; multiple `send_pixels` calls stream data sequentially.
    #[panic_unproven(
        reason = "async state machine; awaits hardware or timer futures outside driver proof"
    )]
    pub async fn send_pixels(&mut self, data: &[u8]) {
        self.sm.tx_dma_push(&mut self.dma_ch, data).await;
    }

    /// Send the CASET + RASET + RAMWR header, then DMA the pixel data.
    /// Convenience wrapper around [`begin_window`] + [`send_pixels`].
    #[allow(dead_code)]
    #[panic_unproven(
        reason = "async state machine; awaits hardware or timer futures outside driver proof"
    )]
    pub async fn show_raw_data(&mut self, x: u16, y: u16, w: u16, h: u16, data: &[u8]) {
        self.begin_window(x, y, w, h);
        self.send_pixels(data).await;
    }

    /// Set the vertical scroll region (VSCRDEF).
    #[allow(dead_code)]
    #[no_panic]
    pub fn set_vertical_scroll_region(&mut self, tfa: u16, bfa: u16) {
        let vsa = 320u16.saturating_sub(tfa).saturating_sub(bfa);
        self.send_command(
            CMD_VSCRDEF,
            &[
                (tfa >> 8) as u8,
                tfa as u8,
                (vsa >> 8) as u8,
                vsa as u8,
                (bfa >> 8) as u8,
                bfa as u8,
            ],
        );
    }

    /// Set the vertical scroll offset (VSCSAD).
    #[allow(dead_code)]
    #[no_panic]
    pub fn set_vertical_scroll_offset(&mut self, offset: u16) {
        self.send_command(CMD_VSCSAD, &[(offset >> 8) as u8, offset as u8]);
    }

    /// Run the ST7789 display initialization sequence.
    #[panic_unproven(
        reason = "async state machine; awaits hardware or timer futures outside driver proof"
    )]
    pub async fn init_display(&mut self, delay: &mut impl DelayNs) {
        // Hardware reset
        self.reset.set_high();
        delay.delay_us(10_000).await;
        self.reset.set_low();
        delay.delay_us(10_000).await;
        self.reset.set_high();
        delay.delay_us(150_000).await;

        // Assert CS for the rest of the display's life.
        self.cs.set_low();

        // Exit sleep
        self.send_command(CMD_EXIT_SLEEP, &[]);
        delay.delay_us(10_000).await;

        // MADCTL for Rotation::Deg180: MY=1, MX=1, RGB order
        self.send_command(CMD_MADCTL, &[0xC0]);

        // Inversion on (required for the Adafruit ST7789 panel)
        self.send_command(CMD_INVERT_ON, &[]);

        // ST7789V v1.2 section 8.8.41: 12-bit RGB444, two pixels per three bytes.
        self.send_command(CMD_PIXFMT, &[0x03]);
        delay.delay_us(10_000).await;

        // Normal display mode
        self.send_command(CMD_ENTER_NORMAL, &[]);
        delay.delay_us(10_000).await;

        // Display on
        self.send_command(CMD_DISPLAY_ON, &[]);
        delay.delay_us(120_000).await;
    }
}

/// Compute PIO clock divider for the desired SPI frequency.
/// PIO program is 2 cycles per bit, so: spi_freq = sys_clk / (clkdiv × 2).
#[no_panic]
fn calc_clkdiv<const SPI_FREQ: u32>() -> fixed::FixedU32<U8> {
    // For any u32 system clock, this range makes the 24.8 result fit u32.
    // Frequency is board configuration, so invalid values fail at compile time.
    const { assert!(SPI_FREQ >= 128 && SPI_FREQ <= u32::MAX / 2) };
    let bits = ((clk_sys_freq() as u64) << 8) / (SPI_FREQ as u64 * 2);
    fixed::FixedU32::from_bits(bits as u32)
}
