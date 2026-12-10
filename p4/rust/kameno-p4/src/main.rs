/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![no_std]
#![no_main]

extern crate alloc;

mod bringup;
#[cfg(feature = "sched-probe")]
mod sched_probe;

use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::system::{CpuControl, Stack};
use esp_hal::timer::systimer::SystemTimer;
use log::info;
use platform_p4::executor::Executor;
use static_cell::{ConstStaticCell, StaticCell};

esp_bootloader_esp_idf::esp_app_desc!();

static APP_STACK: ConstStaticCell<Stack<16384>> = ConstStaticCell::new(Stack::new());
static EXECUTOR0: StaticCell<Executor> = StaticCell::new();
static EXECUTOR1: StaticCell<Executor> = StaticCell::new();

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
        info!("MILESTONE core0 alive");
        #[cfg(feature = "sched-probe")]
        sched_probe::spawn(spawner);
        #[cfg(not(feature = "sched-probe"))]
        spawner.spawn(bringup::run(board).unwrap());
    })
}
