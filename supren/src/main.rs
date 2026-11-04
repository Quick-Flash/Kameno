/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![no_std]
#![no_main]
#![allow(clippy::too_many_arguments)]

mod board_settings;
mod boards;
mod boot_config;
mod bus;
mod cpu_telem;
#[cfg(feature = "diagnostics")]
mod diagnostics;
mod driver;
mod panic_handler;
mod pin_pool;
mod platform;
mod protocol_handler;
mod runtime;
mod task_manifest;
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

pub use platform::rp2350::{CPU_STATE, Irqs, TOTAL_CORES, TOTAL_TASKS};

// SRAM8/SRAM9 (memory.x) are separate linker output sections, not swept
// into `.data` the way `.data.ramfunc` is (that one rides along for free on
// cortex-m-rt's own `.data` copy since it's just a `.data.*` subsection) —
// nothing copies their compile-time initial image from flash to RAM unless
// this does it. Must run before anything places a `#[link_section =
// ".sram8"/".sram9"]` static is first touched (adc.rs's RING/SAMPLE_BLOCK
// today); `cortex_m_rt::entry` guarantees normal `.data`/`.bss` init has
// already run by the time `main` starts, so this is the earliest safe spot
// short of a `#[pre_init]` hook, which carries far stricter safety
// constraints (no statics, and possibly no stack) for no benefit here.
unsafe extern "C" {
    static mut __ssram8: u8;
    static __esram8: u8;
    static __sisram8: u8;
    static mut __ssram9: u8;
    static __esram9: u8;
    static __sisram9: u8;
}

fn init_dedicated_sram_banks() {
    unsafe {
        let dst = &raw mut __ssram8;
        let len = (&raw const __esram8 as usize) - (dst as usize);
        core::ptr::copy_nonoverlapping(&raw const __sisram8, dst, len);

        let dst = &raw mut __ssram9;
        let len = (&raw const __esram9 as usize) - (dst as usize);
        core::ptr::copy_nonoverlapping(&raw const __sisram9, dst, len);
    }
}

#[cortex_m_rt::entry]
fn main() -> ! {
    static EXECUTOR: static_cell::StaticCell<embassy_rp::executor::Executor> =
        static_cell::StaticCell::new();
    let executor = EXECUTOR.init(embassy_rp::executor::Executor::new_for_core(0));
    #[cfg(feature = "stack-startup")]
    executor.run_with_startup(|raw| {
        // SAFETY: core 0's startup closure owns polling until boot returns;
        // WFE consumes latched notifications without clearing a pending event.
        unsafe { task_manifest::tasks::boot::run(raw, cortex_m::asm::wfe, raw.spawner()) };
    });
    #[cfg(not(feature = "stack-startup"))]
    executor.run(|spawner| {
        task_manifest::tasks::boot::spawn(spawner, spawner);
    })
}

async fn main_future(spawner: Spawner) {
    init_dedicated_sram_banks();

    // Read overclock preset from fixed flash before embassy clock init.
    let boot_cfg = boot_config::read_boot_config();
    let mut config = RpConfig::new(ClockConfig::system_freq(boot_cfg.cpu_freq_hz()).unwrap());
    config.clocks.core_voltage = boot_config::core_voltage_enum(&boot_cfg);

    let p = embassy_rp::init(config);
    platform::flash_timing::apply();
    #[cfg(feature = "diagnostics")]
    task_runtime::perf::enable_cycle_counter();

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
