/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

pub mod ads7830;
pub mod mcp23017;
pub mod pio_i2s;
pub mod pio_spi;
pub mod sd_init;
pub mod sd_spi;
pub mod smart_led;

/// PIO setup failures; streaming operations do not carry this type.
#[derive(Debug, defmt::Format)]
pub enum PioSetupError {
    Program(embassy_rp::pio::LoadError),
    Configuration(embassy_rp::pio::ConfigError),
}

impl From<embassy_rp::pio::LoadError> for PioSetupError {
    #[supren_no_panic::no_panic]
    fn from(error: embassy_rp::pio::LoadError) -> Self {
        Self::Program(error)
    }
}

impl From<embassy_rp::pio::ConfigError> for PioSetupError {
    #[supren_no_panic::no_panic]
    fn from(error: embassy_rp::pio::ConfigError) -> Self {
        Self::Configuration(error)
    }
}
