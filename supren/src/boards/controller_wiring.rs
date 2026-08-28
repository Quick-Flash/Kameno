/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Temporary controller wiring target.
//!
//! This target reuses the Feather runtime while exposing the new physical pin
//! map as code. Drivers can port against these constants before board tasks
//! exist for I2S, microSD, or RM2.

pub use super::feather_rp2350::*;

#[allow(dead_code)]
pub mod pins {
    // Feather side A.
    pub const EXPRESSLRS_TX: u8 = 0;
    pub const EXPRESSLRS_RX: u8 = 1;
    pub const ST7789_MISO: Option<u8> = None;
    pub const ST7789_SCK: u8 = 22;
    pub const ST7789_MOSI: u8 = 23;
    pub const ST7789_CS_TIED_LOW: bool = true;
    pub const ST7789_DC: u8 = 25;
    pub const ST7789_RESET: Option<u8> = Some(8);
    pub const ST7789_BACKLIGHT: u8 = 24;
    pub const NEOPIXEL: u8 = 21;

    // Feather side B.
    pub const RM2_SHARED_DATA: u8 = 7;
    pub const MCP1_INTA: u8 = 4;
    pub const MCP1_INTB: u8 = 5;
    pub const MCP2_INTA: u8 = 6;
    pub const MCP2_INTB: u8 = 9;
    pub const I2C_SCL: u8 = 3;
    pub const I2C_SDA: u8 = 2;

    // HSTX breakout used as ordinary GPIO access.
    pub const RM2_CS: u8 = 10;
    pub const RM2_REG_ON: u8 = 11;
    pub const MICROSD_MISO: u8 = 12;
    pub const MICROSD_CS: u8 = 13;
    pub const MICROSD_SCK: u8 = 14;
    pub const MICROSD_MOSI: u8 = 15;
    pub const I2S_BCLK: u8 = 16;
    pub const I2S_LRCLK: u8 = 17;
    pub const I2S_DATA: u8 = 18;
    pub const RM2_CLOCK: u8 = 19;

    // Stick ADC inputs.
    pub const STICK_ADC: [u8; 4] = [26, 27, 28, 29];

    pub const SPARE: [u8; 2] = [8, 20];
}
