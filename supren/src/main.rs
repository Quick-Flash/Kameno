/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![no_std]
#![no_main]
#![allow(clippy::too_many_arguments)]

mod boards;
mod boot_config;
mod bus;
mod cpu_telem;
#[cfg(feature = "diagnostics")]
mod diagnostics;
mod driver;
mod panic_handler;
mod pin_pool;
mod protocol_handler;
mod tasks;

#[cfg(feature = "defmt-over-usb")]
mod defmt_transport;

#[cfg(feature = "defmt-rtt-transport")]
use defmt_rtt as _;

#[cfg(not(any(feature = "defmt-rtt-transport", feature = "defmt-over-usb")))]
mod defmt_nop;

use embassy_executor::Spawner;
use embassy_rp::clocks::ClockConfig;
use embassy_rp::config::Config as RpConfig;
use embassy_time::Timer;

use driver::smart_led::LedColor;
use supren_core::boot_config::BootMode;
use tasks::neopixel::{LED_BRIGHTNESS, LED_COLOR};

pub use boards::{CPU_STATE, Irqs, TOTAL_CORES, TOTAL_TASKS};

#[embassy_executor::main(
    executor = "embassy_rp::executor::Executor",
    entry = "cortex_m_rt::entry"
)]
async fn main(spawner: Spawner) {
    // Read overclock preset from fixed flash before embassy clock init.
    let boot_cfg = boot_config::read_boot_config();
    let mut config = RpConfig::new(ClockConfig::system_freq(boot_cfg.cpu_freq_hz()).unwrap());
    config.clocks.core_voltage = boot_config::core_voltage_enum(&boot_cfg);

    let p = embassy_rp::init(config);

    match boot_cfg.boot_mode() {
        BootMode::MassStorage => {
            boards::init_and_spawn_mass_storage(spawner, p).await;
            return;
        }
        BootMode::Normal => {
            boards::init_and_spawn(spawner, p).await;
        }
    }

    boot_config::sync_boot_config_if_needed().await;

    Timer::after_millis(5000).await;
    LED_COLOR.signal(LedColor::Green);
    LED_BRIGHTNESS.signal(128);
}
