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
mod driver;
mod panic_handler;
mod pin_pool;
mod protocol_handler;
mod stack_paint;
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
use tasks::neopixel::{LED_BRIGHTNESS, LED_COLOR};

pub use boards::{CPU_STATE, Irqs, TOTAL_CORES, TOTAL_TASKS};

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    // Read overclock preset from fixed flash before embassy clock init.
    let boot_cfg = boot_config::read_boot_config();
    let mut config = RpConfig::new(ClockConfig::system_freq(boot_cfg.cpu_freq_hz()).unwrap());
    config.clocks.core_voltage = boot_config::core_voltage_enum(&boot_cfg);

    let p = embassy_rp::init(config);

    let (crash_count, crash_info) = panic_handler::read_crash_record();
    supren_core::telemetry::SYSTEM_TELEMETRY.init_from_crash_record(crash_count, crash_info);
    if crash_count & 0x8000_0000 != 0 {
        defmt::error!(
            "Previous hard fault: pc=0x{:08x} lr=0x{:08x}",
            crash_info,
            crash_count & 0x7fff_ffff
        );
    } else if crash_count != 0 {
        defmt::error!(
            "Previous panic: count={} info=0x{:08x}",
            crash_count,
            crash_info
        );
    }

    let stack_hwm = stack_paint::measure_and_repaint();
    supren_core::telemetry::SYSTEM_TELEMETRY.init_stack_hwm(stack_hwm);

    boards::init_and_spawn(spawner, p).await;

    boot_config::sync_boot_config_if_needed().await;

    Timer::after_millis(5000).await;
    LED_COLOR.signal(LedColor::Green);
    LED_BRIGHTNESS.signal(128);
}
