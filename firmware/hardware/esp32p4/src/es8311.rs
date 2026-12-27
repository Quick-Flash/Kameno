/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ES8311 codec over the shared I2C bus (address 0x18): DAC only, I2S slave,
//! 16-bit Philips, MCLK = 256 x fs from the P4.
//!
//! The register sequence is Espressif's `esp_codec_dev` es8311 driver
//! (`es8311_open`, `es8311_set_fs`, `es8311_start`) with the board's
//! settings (`codec_mode` DAC, slave, `use_mclk`, no inversion, no DMIC)
//! folded in: reads that only preserved reset values are written directly.

use esp_hal::Blocking;
use esp_hal::i2c::master::I2c;

use crate::board::{self, EspError};

const ADDR: u8 = 0x18;
const ESP_FAIL: i32 = -1;
const ESP_ERR_INVALID_STATE: i32 = 0x103;
const ESP_ERR_NOT_FOUND: i32 = 0x105;

/// DAC volume 0 dB (0.5 dB steps, 0x00 = -95.5 dB, 0xFF = +32 dB).
const VOLUME_0DB: u8 = 0xBF;

type Bus = I2c<'static, Blocking>;

fn write(bus: &mut Bus, reg: u8, value: u8) -> Result<(), EspError> {
    bus.write(ADDR, &[reg, value]).map_err(|_| EspError(ESP_FAIL))
}

fn read(bus: &mut Bus, reg: u8) -> Result<u8, EspError> {
    let mut value = [0u8];
    bus.write_read(ADDR, &[reg], &mut value).map_err(|_| EspError(ESP_FAIL))?;
    Ok(value[0])
}

/// Reset and configure the codec for `sample_rate`, start the DAC, 0 dB,
/// unmuted. MCLK (256 x fs) must already be running. Logs the chip ID.
pub fn init(sample_rate: u32) -> Result<(), EspError> {
    board::with_i2c(|bus| {
        // Chip ID 0xFD/0xFE: expect 83 11.
        let id = (read(bus, 0xFD)?, read(bus, 0xFE)?);
        log::info!("ES8311 id {:02x}{:02x}", id.0, id.1);
        if id != (0x83, 0x11) {
            return Err(EspError(ESP_ERR_NOT_FOUND));
        }
        open(bus)?;
        format_16bit_i2s(bus)?;
        clocks(bus, sample_rate)?;
        start(bus)?;
        write(bus, 0x32, VOLUME_0DB)?; // DAC volume
        write(bus, 0x31, 0x00) // DAC unmute (bits 6:5 = 0)
    })
    .unwrap_or(Err(EspError(ESP_ERR_INVALID_STATE)))
}

/// Power the codec down for a sleep (esp-adf `es8311_suspend`): DAC and ADC
/// off, analog bias off, clocks stopped. `init` brings it back.
pub fn suspend() {
    let _ = board::with_i2c(|bus| -> Result<(), EspError> {
        for (reg, value) in [
            (0x32, 0x00),
            (0x17, 0x00),
            (0x0E, 0xFF),
            (0x12, 0x02),
            (0x14, 0x00),
            (0x0D, 0xFA),
            (0x15, 0x00),
            (0x02, 0x10),
            (0x00, 0x00),
            (0x00, 0x1F),
            (0x01, 0x30),
            (0x01, 0x00),
            (0x45, 0x00),
            (0x0D, 0xFC),
            (0x02, 0x00),
        ] {
            write(bus, reg, value)?;
        }
        Ok(())
    });
}

/// Re-derive the sample-rate dependent clock registers.
pub fn set_rate(sample_rate: u32) -> Result<(), EspError> {
    board::with_i2c(|bus| clocks(bus, sample_rate)).unwrap_or(Err(EspError(ESP_ERR_INVALID_STATE)))
}

/// `es8311_open`: power-on defaults, clock source, slave mode.
fn open(bus: &mut Bus) -> Result<(), EspError> {
    write(bus, 0x44, 0x08)?; // GPIO: I2C noise immunity
    write(bus, 0x44, 0x08)?; // first I2C write after power-up may fail; repeat
    write(bus, 0x01, 0x30)?; // CLK_MANAGER 01: enable clocks while configuring
    write(bus, 0x02, 0x00)?; // CLK_MANAGER 02: dividers cleared
    write(bus, 0x03, 0x10)?; // CLK_MANAGER 03: ADC OSR default
    write(bus, 0x16, 0x24)?; // ADC 16: mic gain default
    write(bus, 0x04, 0x10)?; // CLK_MANAGER 04: DAC OSR default
    write(bus, 0x05, 0x00)?; // CLK_MANAGER 05: ADC/DAC dividers 1
    write(bus, 0x0B, 0x00)?; // SYSTEM 0B: power-up defaults
    write(bus, 0x0C, 0x00)?; // SYSTEM 0C
    write(bus, 0x10, 0x1F)?; // SYSTEM 10
    write(bus, 0x11, 0x7F)?; // SYSTEM 11
    write(bus, 0x00, 0x80)?; // RESET 00: power on, csm on
    let reset = read(bus, 0x00)?;
    write(bus, 0x00, reset & !0x40)?; // bit 6 = 0: I2S slave
    write(bus, 0x01, 0x3F)?; // CLK_MANAGER 01: all clocks on, MCLK from pin, not inverted
    let sclk = read(bus, 0x06)?;
    write(bus, 0x06, sclk & !0x20)?; // bit 5 = 0: SCLK not inverted
    write(bus, 0x13, 0x10)?; // SYSTEM 13
    write(bus, 0x1B, 0x0A)?; // ADC 1B: HPF
    write(bus, 0x1C, 0x6A)?; // ADC 1C: equalizer / HPF
    write(bus, 0x44, 0x58) // GPIO 44: internal reference (ADCL + DACR)
}

/// `es8311_set_fs` format part: Philips I2S, 16-bit, both ports.
fn format_16bit_i2s(bus: &mut Bus) -> Result<(), EspError> {
    // Port regs 09 (DAC in) and 0A (ADC out): bits 1:0 = 00 I2S, bits 4:2 = 011 16-bit.
    write(bus, 0x09, 0x0C)?;
    write(bus, 0x0A, 0x0C)
}

/// `es8311_config_sample` for MCLK = 256 x fs: every coefficient row in the
/// Espressif table has pre_div 1, multiplier 1, ADC/DAC div 1, single speed,
/// LRCK divider 0x00ff, BCLK divider 4; only the OSR depends on the rate
/// (0x20 up to 16 kHz, 0x10 above).
fn clocks(bus: &mut Bus, sample_rate: u32) -> Result<(), EspError> {
    let osr = if sample_rate < 18_000 { 0x20 } else { 0x10 };
    write(bus, 0x02, 0x00)?; // CLK_MANAGER 02: pre_div 1, pre_multi x1
    write(bus, 0x05, 0x00)?; // CLK_MANAGER 05: ADC div 1, DAC div 1
    write(bus, 0x03, osr)?; // CLK_MANAGER 03: single speed, ADC OSR
    write(bus, 0x04, osr)?; // CLK_MANAGER 04: DAC OSR
    let lrck = read(bus, 0x07)?;
    write(bus, 0x07, lrck & 0xC0)?; // CLK_MANAGER 07: LRCK divider high = 0
    write(bus, 0x08, 0xFF)?; // CLK_MANAGER 08: LRCK divider low
    let bclk = read(bus, 0x06)?;
    write(bus, 0x06, (bclk & 0xE0) | (4 - 1)) // CLK_MANAGER 06: BCLK divider 4
}

/// `es8311_start`, DAC mode.
fn start(bus: &mut Bus) -> Result<(), EspError> {
    write(bus, 0x00, 0x80)?; // RESET 00: slave, powered
    write(bus, 0x01, 0x3F)?; // CLK_MANAGER 01: all clocks on, MCLK from pin
    write(bus, 0x09, 0x0C)?; // SDPIN: DAC port enabled (bit 6 = 0)
    write(bus, 0x0A, 0x4C)?; // SDPOUT: ADC port tri-stated (bit 6 = 1)
    write(bus, 0x17, 0xBF)?; // ADC 17: ADC volume
    write(bus, 0x0E, 0x02)?; // SYSTEM 0E: power up analog, PGA, ADC modulator
    write(bus, 0x12, 0x00)?; // SYSTEM 12: power up DAC
    write(bus, 0x14, 0x1A)?; // SYSTEM 14: analog mic, PGA gain
    write(bus, 0x0D, 0x01)?; // SYSTEM 0D: power up analog circuits
    write(bus, 0x15, 0x40)?; // ADC 15: ramp rate
    write(bus, 0x37, 0x08)?; // DAC 37: ramp rate
    write(bus, 0x45, 0x00) // GP 45
}
