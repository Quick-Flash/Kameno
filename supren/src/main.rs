/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![no_std]
#![no_main]

mod driver;
mod storage;
mod tasks;

use embassy_executor::{Executor, Spawner};
use embassy_rp::clocks::{ClockConfig, CoreVoltage};
use embassy_rp::config::Config as RpConfig;
use embassy_rp::gpio::{Input, Level, Output, Pull};
use embassy_rp::multicore::{Stack, spawn_core1};
use embassy_rp::peripherals::I2C1;
use embassy_rp::{bind_interrupts, i2c};
use embassy_time::Timer;
use static_cell::StaticCell;

use defmt_rtt as _;
use embassy_rp::{peripherals::PIO0, pio::Pio};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use panic_probe as _;

use driver::smart_led::LedColor;
use tasks::{display_task, main_loop_task, mcp23017_task};

use task_runtime::{define_cpu_monitor_task, spawn_all_tasks_core, spawn_task};

use storage::init_storage;
use task_runtime::cpu_monitor::CpuStats;
// Import from core
use crate::tasks::display::DisplayPins;
use crate::tasks::main_loop::DISPLAY_CHANNEL;
use crate::tasks::neopixel::{LED_BRIGHTNESS, LED_COLOR, neopixel_task};

pub const CORE0_TASK_LEN: usize = 1;
pub const CORE1_TASK_LEN: usize = 4;
pub const TOTAL_TASKS: usize = CORE0_TASK_LEN + CORE1_TASK_LEN;
pub const TOTAL_CORES: usize = 2;

// Generate the task function
define_cpu_monitor_task!(task_count = TOTAL_TASKS, core_count = TOTAL_CORES);
pub static CPU_STATE: Signal<CriticalSectionRawMutex, CpuStats<TOTAL_TASKS, TOTAL_CORES>> =
    Signal::new();

// Bind interrupts
bind_interrupts!(struct Irqs {
    I2C1_IRQ => i2c::InterruptHandler<I2C1>;
    PIO0_IRQ_0 => embassy_rp::pio::InterruptHandler<PIO0>;
});

// Stack for core 1
static mut CORE1_STACK: Stack<4096> = Stack::new();
static EXECUTOR1: StaticCell<Executor> = StaticCell::new();

// pub unsafe fn initialise_data(mut start: *mut u32, end: *mut u32, mut source: *const u32) {
//     unsafe {
//         while start < end {
//             let value = source.read_volatile();
//             start.write_volatile(value);
//             start = start.offset(1);
//             source = source.offset(1);
//         }
//     }
// }

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    // unsafe {
    //     // Declare the symbols from the linker script
    //     unsafe extern "C" {
    //         static mut __sramfunc: u32;
    //         static mut __eramfunc: u32;
    //         static __siramfunc: u32;
    // 
    //         static mut __ssram8: u32;
    //         static mut __esram8: u32;
    //         static __sisram8: u32;
    // 
    //         static mut __ssram9: u32;
    //         static mut __esram9: u32;
    //         static __sisram9: u32;
    //     }
    // 
    //     // Copy .ramfunc from FLASH to RAM
    //     initialise_data(&raw mut __sramfunc, &raw mut __eramfunc, &__siramfunc);
    // 
    //     // Copy .sram8 from FLASH to RAM
    //     initialise_data(&raw mut __ssram8, &raw mut __esram8, &__sisram8);
    // 
    //     // Copy .sram9 from FLASH to RAM
    //     initialise_data(&raw mut __ssram9, &raw mut __esram9, &__sisram9);
    // }

    let mut config = RpConfig::new(ClockConfig::system_freq(275_000_000).unwrap());
    config.clocks.core_voltage = CoreVoltage::V1_15;

    let p = embassy_rp::init(config);

    // Initialize persistent storage - use a different DMA channel than display
    init_storage(p.FLASH, p.DMA_CH2).await;

    // Get receiver for display task
    let receiver = DISPLAY_CHANNEL.receiver();

    spawn_core1(
        p.CORE1,
        unsafe { &mut *core::ptr::addr_of_mut!(CORE1_STACK) },
        move || {
            let executor = EXECUTOR1.init(Executor::new());
            executor.run(|spawner| {
                // Display task setup
                let cs = Output::new(p.PIN_20, Level::High);
                let dc = Output::new(p.PIN_25, Level::High);
                let reset = Output::new(p.PIN_24, Level::High);

                let pins = DisplayPins {
                    spi: p.SPI0,
                    sck: p.PIN_22,
                    mosi: p.PIN_23,
                    dma: p.DMA_CH0,
                    cs,
                    dc,
                    reset,
                };

                // MCP23017 task setup
                let mut i2c_config = i2c::Config::default();
                i2c_config.frequency = 1_000_000; // 1 MHz (Fast mode plus)

                let inta_pin = Input::new(p.PIN_5, Pull::Up);
                let intb_pin = Input::new(p.PIN_6, Pull::Up);
                let i2c = i2c::I2c::new_async(p.I2C1, p.PIN_3, p.PIN_2, Irqs, i2c_config);

                // Neopixel task setup
                let Pio { common, sm0, .. } = Pio::new(p.PIO0, Irqs);

                spawn_all_tasks_core!(
                    spawner = spawner,
                    core = 1,
                    task_count = CORE1_TASK_LEN,
                    tasks = [
                        {
                            name = "CPU_MONITOR",
                            task = cpu_monitor_task(1_000_000, &CPU_STATE)
                        },
                        {
                           name = "DISPLAY",
                            task = display_task(pins, receiver)
                        },
                        {
                            name = "MCP23017",
                            task = mcp23017_task(i2c, inta_pin, intb_pin)
                        },
                        {
                            name = "NEOPIXEL",
                            task = neopixel_task(p.PIN_21, p.DMA_CH1, common, sm0)
                        },
                    ]
                );
            });
        },
    );

    spawn_all_tasks_core!(
        spawner = spawner,
        core = 0,
        task_count = CORE0_TASK_LEN,
        tasks = [
            {
                name = "MAIN_LOOP",
                task = main_loop_task()
            },
        ]
    );

    Timer::after_millis(5000).await;
    LED_COLOR.signal(LedColor::Green);
    LED_BRIGHTNESS.signal(128);
}
