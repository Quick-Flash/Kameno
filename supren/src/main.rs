/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![no_std]
#![no_main]
// TODO remove #![allow(clippy::too_many_arguments)] and handle all tasks better
#![allow(clippy::too_many_arguments)]

mod driver;
mod storage;
mod tasks;

use embassy_executor::{Executor, Spawner};
use embassy_rp::clocks::{ClockConfig, CoreVoltage};
use embassy_rp::config::Config as RpConfig;
use embassy_rp::multicore::{Stack, spawn_core1};
use embassy_rp::peripherals::{
    DMA_CH0, I2C1, PIN_0, PIN_1, PIN_2, PIN_3, PIN_5, PIN_6, PIN_8, PIN_20, PIN_22, PIN_23, PIN_24,
    PIN_25, SPI0, UART0, USB,
};
use embassy_rp::{bind_interrupts, dma, i2c, uart, usb};
use embassy_time::Timer;
use static_cell::StaticCell;

use defmt_rtt as _;
use embassy_rp::peripherals::PIO0;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use panic_probe as _;

use driver::smart_led::LedColor;
use tasks::main_loop_task;

use task_runtime::{define_cpu_monitor_task, spawn_all_tasks_core, spawn_task};

use storage::init_storage;
use task_runtime::cpu_monitor::CpuStats;
// Import from core
use crate::tasks::neopixel::{LED_BRIGHTNESS, LED_COLOR};

pub const CORE0_TASK_LEN: usize = 1;
pub const CORE1_TASK_LEN: usize = 6;
pub const TOTAL_TASKS: usize = CORE0_TASK_LEN + CORE1_TASK_LEN;
pub const TOTAL_CORES: usize = 2;

// Generate the task function
define_cpu_monitor_task!(task_count = TOTAL_TASKS, core_count = TOTAL_CORES);
pub static CPU_STATE: Signal<CriticalSectionRawMutex, CpuStats<TOTAL_TASKS, TOTAL_CORES>> =
    Signal::new();

use embassy_rp::peripherals::{DMA_CH1, PIN_21};

define_dfplayer_task!(
    uart = UART0,
    irq = Irqs,
    uart_tx = PIN_0,
    uart_rx = PIN_1,
    busy_pin = PIN_8
);

define_display_task!(
    spi = SPI0,
    sck = PIN_22,
    mosi = PIN_23,
    dma = DMA_CH0,
    cs = PIN_20,
    dc = PIN_25,
    reset = PIN_24
);

define_mcp23017_task!(
    i2c = I2C1,
    scl = PIN_3,
    sda = PIN_2,
    inta = PIN_5,
    intb = PIN_6,
    irq = Irqs
);

define_neopixel_task!(pin = PIN_21, dma = DMA_CH1, pio = PIO0, sm = 0, irq = Irqs);

define_usb_task!(usb = USB, irq = Irqs);

// Bind interrupts
bind_interrupts!(pub struct Irqs {
    I2C1_IRQ => i2c::InterruptHandler<I2C1>;
    PIO0_IRQ_0 => embassy_rp::pio::InterruptHandler<PIO0>;
    DMA_IRQ_0 => dma::InterruptHandler<embassy_rp::peripherals::DMA_CH0>, dma::InterruptHandler<embassy_rp::peripherals::DMA_CH1>, dma::InterruptHandler<embassy_rp::peripherals::DMA_CH2>;
    UART0_IRQ => uart::BufferedInterruptHandler<embassy_rp::peripherals::UART0>;
    USBCTRL_IRQ => usb::InterruptHandler<embassy_rp::peripherals::USB>;
});

// Stack for core 1
static mut CORE1_STACK: Stack<4096> = Stack::new();
static EXECUTOR1: StaticCell<Executor> = StaticCell::new();

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let mut config = RpConfig::new(ClockConfig::system_freq(275_000_000).unwrap());
    config.clocks.core_voltage = CoreVoltage::V1_15;

    let p = embassy_rp::init(config);

    // Initialize persistent storage - use a different DMA channel than display
    init_storage(p.FLASH, p.DMA_CH2, Irqs).await;

    spawn_core1(
        p.CORE1,
        unsafe { &mut *core::ptr::addr_of_mut!(CORE1_STACK) },
        move || {
            let executor = EXECUTOR1.init(Executor::new());
            executor.run(|spawner| {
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
                            task = display_task(p.SPI0, p.PIN_22, p.PIN_23, p.DMA_CH0, Irqs, p.PIN_20, p.PIN_25, p.PIN_24)
                        },
                        {
                            name = "MCP23017",
                            task = mcp23017_task(p.I2C1, p.PIN_3, p.PIN_2, p.PIN_5, p.PIN_6, Irqs)
                        },
                        {
                            name = "NEOPIXEL",
                            task = neopixel_task(p.PIN_21, p.DMA_CH1, p.PIO0, Irqs)
                        },
                        {
                            name = "DFPLAYER",
                            task = dfplayer_task(p.UART0, p.PIN_0, p.PIN_1, p.PIN_8, Irqs)
                        },
                        {
                            name = "USB",
                            task = usb_task(p.USB, Irqs)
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
