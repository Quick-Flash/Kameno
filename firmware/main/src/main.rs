/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![no_std]
#![no_main]

extern crate alloc;

#[cfg(all(feature = "bringup", not(feature = "sched-probe")))]
mod bringup;
#[cfg(feature = "sched-probe")]
mod sched_probe;

use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::system::{CpuControl, Stack};
use static_cell::ConstStaticCell;

esp_bootloader_esp_idf::esp_app_desc!();

/// Send buffered log lines before esp-backtrace prints a panic.
#[unsafe(no_mangle)]
fn custom_pre_backtrace() {
    platform_p4::logger::flush();
}

/// Core 1 runs the executor and any task stolen onto it. 72 KiB: it peaks
/// at ~38 KiB, and the GBA task (~52 KiB on core 0) fits if stolen.
static APP_STACK: ConstStaticCell<Stack<73728>> = ConstStaticCell::new(Stack::new());

/// Kameno app: platform start-up, core 1 executor, core 0 executor.
#[cfg(not(any(feature = "bringup", feature = "sched-probe")))]
#[esp_hal::main]
fn main() -> ! {
    platform_p4::paint_core0_stack();
    let peripherals = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    let parts = platform_p4::init(peripherals);
    let mut cpu_control = CpuControl::new(parts.cpu_ctrl);
    let guard = cpu_control
        .start_app_core(
            {
                let stack = APP_STACK.take();
                platform_p4::set_core1_stack(stack as *mut _ as *mut u32, core::mem::size_of_val(stack));
                stack
            },
            || kameno_app::core_entry(1),
        )
        .expect("start core 1");
    core::mem::forget(guard);
    kameno_app::core_entry(0)
}

// Feature unification turns on embassy-executor's `trace`; kameno-app defines
// the trace hooks, so link it even though these builds do not run it.
#[cfg(any(feature = "bringup", feature = "sched-probe"))]
use kameno_app as _;
#[cfg(any(feature = "bringup", feature = "sched-probe"))]
use {embassy_executor as _, log::info, platform_p4::executor::Executor, static_cell::StaticCell};
#[cfg(any(feature = "bringup", feature = "sched-probe"))]
use esp_hal::timer::systimer::SystemTimer;
#[cfg(any(feature = "bringup", feature = "sched-probe"))]
static EXECUTOR0: StaticCell<Executor> = StaticCell::new();
#[cfg(any(feature = "bringup", feature = "sched-probe"))]
static EXECUTOR1: StaticCell<Executor> = StaticCell::new();

#[cfg(any(feature = "bringup", feature = "sched-probe"))]
#[esp_hal::main]
fn main() -> ! {
    let peripherals = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));

    platform_p4::logger::init(log::LevelFilter::Info);
    platform_p4::heap::init(peripherals.PSRAM);
    let systimer = SystemTimer::new(peripherals.SYSTIMER);
    platform_p4::time::init(systimer.alarm0);

    let mut cpu_control = CpuControl::new(peripherals.CPU_CTRL);
    let guard = cpu_control
        .start_app_core(APP_STACK.take(), || {
            EXECUTOR1.init(Executor::new_for_core(1)).run(|_spawner| {
                info!("MILESTONE core1 alive");
            })
        })
        .expect("start core 1");
    core::mem::forget(guard);

    #[cfg(not(feature = "sched-probe"))]
    platform_p4::dma::install(peripherals.DMA_AXI_CH0, peripherals.PPA, peripherals.DMA2D_TX_CH0, peripherals.DMA2D_RX_CH0);
    #[cfg(not(feature = "sched-probe"))]
    let board = bringup::Board {
        dsi: peripherals.MIPI_DSI,
        vdma: peripherals.VDMA_CH0,
        lcd_reset: peripherals.GPIO33,
        ledc: peripherals.LEDC,
        backlight: peripherals.GPIO32,
        i2c: peripherals.I2C0,
        sda: peripherals.GPIO7,
        scl: peripherals.GPIO8,
        touch_reset: peripherals.GPIO23,
    };

    EXECUTOR0.init(Executor::new_for_core(0)).run(|spawner| {
        spawner.spawn(platform_p4::logger::drain().unwrap());
        info!("MILESTONE core0 alive");
        #[cfg(feature = "sched-probe")]
        sched_probe::spawn(spawner);
        #[cfg(not(feature = "sched-probe"))]
        spawner.spawn(bringup::run(board).unwrap());
    })
}
