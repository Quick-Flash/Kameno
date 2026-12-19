/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Backlight on GPIO32: LEDC PWM, 5 kHz, 10-bit.
//!
//! esp-hal 1.3.0 has no LEDC driver for the P4 (`ledc_driver_supported` is
//! off, and its `OutputSignal` has no LEDC variants), so this programs the
//! LEDC registers and the GPIO matrix directly. Timer 0 and channel 0 are
//! used, clocked from XTAL (40 MHz).
//!
//! The pin drives the boost converter feedback, so the duty is inverted:
//! 100 % brightness = pin low = duty 0.

use esp_hal::gpio::{Level, Output, OutputConfig};
use esp_hal::peripherals::{GPIO, GPIO32, HP_SYS_CLKRST, LEDC};

/// GPIO matrix output signal `LEDC_LS_SIG_OUT_PAD_OUT0` (ESP-IDF
/// `soc/esp32p4/gpio_sig_map.h`).
const LEDC_LS_SIG_OUT0: u8 = 126;
const PIN: usize = 32;
/// APB_CLK_SEL value for XTAL_CLK.
const CLK_XTAL: u8 = 2;
const XTAL_HZ: u32 = 40_000_000;
const FREQ_HZ: u32 = 5_000;
const DUTY_BITS: u8 = 10;

pub struct Backlight {
    _pin: Output<'static>,
    _ledc: LEDC<'static>,
}

impl Backlight {
    /// Starts PWM at 0 % brightness.
    pub fn new(ledc: LEDC<'static>, pin: GPIO32<'static>) -> Self {
        // The LEDC's bus clock is off at reset (writes to it are dropped)
        // and nothing else turns it on: clock it from XTAL and reset it, as
        // ESP-IDF's ledc_ll does. Without this the pin stayed low: full
        // brightness whatever the setting.
        let clkrst = HP_SYS_CLKRST::regs();
        clkrst.soc_clk_ctrl3().modify(|_, w| w.ledc_apb_clk_en().set_bit());
        clkrst.hp_rst_en1().modify(|_, w| w.rst_en_ledc().set_bit());
        clkrst.hp_rst_en1().modify(|_, w| w.rst_en_ledc().clear_bit());
        // SAFETY: 0 selects XTAL_CLK (ledc_ll_set_slow_clk_sel).
        clkrst.peri_clk_ctrl22().modify(|_, w| unsafe { w.ledc_clk_src_sel().bits(0) }.ledc_clk_en().set_bit());

        let regs = LEDC::regs();
        regs.conf().modify(|_, w| {
            // SAFETY: 2 is a valid APB_CLK_SEL value (XTAL_CLK).
            unsafe { w.apb_clk_sel().bits(CLK_XTAL) }.clk_en().set_bit()
        });

        // Divider has 8 fractional bits.
        let div = (u64::from(XTAL_HZ) << 8) / u64::from(FREQ_HZ) / (1u64 << DUTY_BITS);
        regs.timer(0).conf().modify(|_, w| {
            // SAFETY: values are in range for the 5-bit and 18-bit fields.
            unsafe { w.duty_res().bits(DUTY_BITS).clk_div().bits(div as u32) }
                .pause()
                .clear_bit()
                .rst()
                .clear_bit()
        });
        regs.timer(0).conf().modify(|_, w| w.para_up().set_bit());

        let ch = regs.ch(0);
        // SAFETY: timer 0 is a valid timer_sel; hpoint 0 is in range.
        ch.conf0().modify(|_, w| unsafe { w.timer_sel().bits(0) }.sig_out_en().set_bit().idle_lv().clear_bit());
        ch.hpoint().write(|w| unsafe { w.hpoint().bits(0) });

        let mut this = Self {
            // Output::new puts the pin in GPIO function with output enabled;
            // the matrix routing below then replaces the plain GPIO signal.
            _pin: Output::new(pin, Level::Low, OutputConfig::default()),
            _ledc: ledc,
        };
        GPIO::regs()
            .func_out_sel_cfg(PIN)
            // SAFETY: 126 is a valid output signal index.
            .modify(|_, w| unsafe { w.out_sel().bits(u16::from(LEDC_LS_SIG_OUT0)) });
        this.set(0);
        this
    }

    /// Sets brightness, 0 to 100 percent (clamped).
    pub fn set(&mut self, percent: u8) {
        let inv = u32::from(100 - percent.min(100));
        let duty = (inv * (1 << DUTY_BITS) / 100).min((1 << DUTY_BITS) - 1);
        let ch = LEDC::regs().ch(0);
        // The duty register has 4 fractional bits.
        // SAFETY: duty << 4 fits the 25-bit field.
        ch.duty().write(|w| unsafe { w.duty().bits(duty << 4) });
        ch.conf1().write(|w| w.duty_start().set_bit());
        ch.conf0().modify(|_, w| w.para_up().set_bit());
    }
}
