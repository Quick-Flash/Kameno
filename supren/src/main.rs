/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![no_std]
#![no_main]
#![allow(clippy::too_many_arguments)]

mod boards;
mod driver;
mod panic_handler;
mod protocol_handler;
mod tasks;

use defmt_rtt as _;
use embassy_executor::Spawner;
use embassy_rp::clocks::{ClockConfig, CoreVoltage};
use embassy_rp::config::Config as RpConfig;
use embassy_time::Timer;

use driver::smart_led::LedColor;
use tasks::neopixel::{LED_BRIGHTNESS, LED_COLOR};

pub use boards::{CPU_STATE, Irqs, TOTAL_CORES, TOTAL_TASKS};

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let mut config = RpConfig::new(ClockConfig::system_freq(275_000_000).unwrap());
    config.clocks.core_voltage = CoreVoltage::V1_15;

    let p = embassy_rp::init(config);

    let (crash_count, crash_info) = panic_handler::read_crash_record();
    supren_core::telemetry::SYSTEM_TELEMETRY.init_from_crash_record(crash_count, crash_info);

    boards::init_and_spawn(spawner, p).await;

    Timer::after_millis(5000).await;
    LED_COLOR.signal(LedColor::Green);
    LED_BRIGHTNESS.signal(128);
}
