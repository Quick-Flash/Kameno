/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embassy_executor::{Executor, Spawner};
use embassy_rp::multicore::{Stack, spawn_core1};
use embassy_rp::peripherals::{
    DMA_CH0, DMA_CH1, DMA_CH2, I2C1, PIN_0, PIN_1, PIN_2, PIN_3, PIN_5, PIN_6, PIN_8, PIN_20,
    PIN_21, PIN_22, PIN_23, PIN_24, PIN_25, PIO0, SPI0, UART0, USB,
};
use embassy_rp::{bind_interrupts, dma, i2c, uart, usb};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use static_cell::StaticCell;
pub const TWO_POS_SWITCH_MAX_COUNT: usize = 4;
pub const THREE_POS_SWITCH_MAX_COUNT: usize = 4;

#[allow(unused_imports)]
use supren_core::io::{
    Active, EncoderConfig, InputConfig, RadioIOConfig, SwitchesConfig, ThreePosSwitchConfig,
    TrimButtonsConfig, TwoPosSwitchConfig, UIButtonsConfig,
};
use supren_settings_macros::extend_registry;
use task_runtime::cpu_monitor::CpuStats;
use task_runtime::{define_cpu_monitor_task, spawn_all_tasks_core, spawn_task};

use crate::tasks::main_loop_task;
use crate::{
    define_dfplayer_task, define_display_task, define_mcp23017_task, define_neopixel_task,
    define_storage_task, define_usb_task,
};

extend_registry! {
    base = supren_core::settings,
    pub struct HardwareSettings {
        io_config: RadioIOConfig<TWO_POS_SWITCH_MAX_COUNT, THREE_POS_SWITCH_MAX_COUNT> {
            ui: UIButtonsConfig {
                left: InputConfig {
                    pin: u8 = 0 in 0..=32,
                    active: Active = Active::Low,
                },
                up: InputConfig {
                    pin: u8 = 1 in 0..=32,
                    active: Active = Active::Low,
                },
                right: InputConfig {
                    pin: u8 = 2 in 0..=32,
                    active: Active = Active::Low,
                },
                down: InputConfig {
                    pin: u8 = 3 in 0..=32,
                    active: Active = Active::Low,
                },
                center: InputConfig {
                    pin: u8 = 4 in 0..=32,
                    active: Active = Active::Low,
                },
            },
            encoder: EncoderConfig {
                a: InputConfig {
                    pin: u8 = 5 in 0..=32,
                    active: Active = Active::Low,
                },
                b: InputConfig {
                    pin: u8 = 6 in 0..=32,
                    active: Active = Active::Low,
                },
            },
            trims: TrimButtonsConfig {
                roll_up: InputConfig {
                    pin: u8 = 7 in 0..=32,
                    active: Active = Active::Low,
                },
                roll_down: InputConfig {
                    pin: u8 = 8 in 0..=32,
                    active: Active = Active::Low,
                },
                pitch_up: InputConfig {
                    pin: u8 = 9 in 0..=32,
                    active: Active = Active::Low,
                },
                pitch_down: InputConfig {
                    pin: u8 = 10 in 0..=32,
                    active: Active = Active::Low,
                },
                yaw_up: InputConfig {
                    pin: u8 = 11 in 0..=32,
                    active: Active = Active::Low,
                },
                yaw_down: InputConfig {
                    pin: u8 = 12 in 0..=32,
                    active: Active = Active::Low,
                },
                throttle_up: InputConfig {
                    pin: u8 = 13 in 0..=32,
                    active: Active = Active::Low,
                },
                throttle_down: InputConfig {
                    pin: u8 = 14 in 0..=32,
                    active: Active = Active::Low,
                },
            },
            switches: SwitchesConfig {
                two_pos: [TwoPosSwitchConfig; TWO_POS_SWITCH_MAX_COUNT = 4] {
                    pin: InputConfig {
                        pin: u8 = 15 step 1 in 0..=32,
                        active: Active = Active::Low,
                    },
                },
                three_pos: [ThreePosSwitchConfig; THREE_POS_SWITCH_MAX_COUNT = 4] {
                    high: InputConfig {
                        pin: u8 = (15 + TWO_POS_SWITCH_MAX_COUNT) as u8 step 2 in 0..=32,
                        active: Active = Active::Low,
                    },
                    low: InputConfig {
                        pin: u8 = (15 + TWO_POS_SWITCH_MAX_COUNT + 1) as u8 step 2 in 0..=32,
                        active: Active = Active::Low,
                    },
                },
            },
        },
    }
    registry {
        hardware_settings: HardwareSettings,
    }
}

pub const CORE0_TASK_LEN: usize = 7;
pub const CORE1_TASK_LEN: usize = 1;
pub const TOTAL_TASKS: usize = CORE0_TASK_LEN + CORE1_TASK_LEN;
pub const TOTAL_CORES: usize = 2;

static mut CORE1_STACK: Stack<4096> = Stack::new();
static EXECUTOR1: StaticCell<Executor> = StaticCell::new();

bind_interrupts!(pub struct Irqs {
    I2C1_IRQ => i2c::InterruptHandler<I2C1>;
    PIO0_IRQ_0 => embassy_rp::pio::InterruptHandler<PIO0>;
    DMA_IRQ_0 => dma::InterruptHandler<DMA_CH0>, dma::InterruptHandler<DMA_CH1>, dma::InterruptHandler<DMA_CH2>;
    UART0_IRQ => uart::BufferedInterruptHandler<UART0>;
    USBCTRL_IRQ => usb::InterruptHandler<USB>;
});

define_cpu_monitor_task!(task_count = TOTAL_TASKS, core_count = TOTAL_CORES);
pub static CPU_STATE: Signal<CriticalSectionRawMutex, CpuStats<TOTAL_TASKS, TOTAL_CORES>> =
    Signal::new();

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
define_storage_task!();

pub async fn init_and_spawn(spawner: Spawner, p: embassy_rp::Peripherals) {
    crate::tasks::storage::init_storage(p.FLASH, p.DMA_CH2, Irqs).await;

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
                    tasks = [{ name = "MAIN_LOOP", task = main_loop_task() }]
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
            {
                name = "STORAGE",
                task = storage_task()
            },
        ]
    );
}
