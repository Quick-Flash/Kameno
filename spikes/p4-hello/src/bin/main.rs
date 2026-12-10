#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]

use esp_hal::clock::CpuClock;
use esp_hal::timer::timg::TimerGroup;


use embassy_executor::Spawner;
use embassy_time::{Duration, Timer};

use esp_hal::system::{Cpu, Stack};
use esp_rtos::embassy::Executor;
use static_cell::{ConstStaticCell, StaticCell};

use log::info;

use esp_backtrace as _;

extern crate alloc;


// This creates a default app-descriptor required by the esp-idf bootloader.
// For more information see: <https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/system/app_image_format.html#application-description>
esp_bootloader_esp_idf::esp_app_desc!();

static APP_STACK: ConstStaticCell<Stack<8192>> = ConstStaticCell::new(Stack::new());
static APP_EXECUTOR: StaticCell<Executor> = StaticCell::new();

#[embassy_executor::task]
async fn core1_task() {
    info!("MILESTONE core1 alive (hart {})", Cpu::current() as usize);
    let mut n: u32 = 0;
    loop {
        info!("tick {} core1", n);
        n += 1;
        Timer::after(Duration::from_secs(2)).await;
    }
}

#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]
#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! {
    // generator version: 2.0.0
    // generator parameters: -o esp32p4 -o unstable-hal -o alloc -o embassy -o log -o esp-backtrace

    esp_println::logger::init_logger_from_env();

    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    

    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 61440);

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0);

    esp_rtos::start_second_core(peripherals.CPU_CTRL, APP_STACK.take(), || {
        let executor = APP_EXECUTOR.init(Executor::new());
        executor.run(|spawner| {
            spawner.spawn(core1_task().unwrap());
        });
    });

    let _ = spawner;
    info!("MILESTONE core0 alive (hart {})", Cpu::current() as usize);
    let mut n: u32 = 0;
    loop {
        info!("tick {} core0", n);
        n += 1;
        Timer::after(Duration::from_secs(1)).await;
    }

    // for inspiration have a look at the examples at https://github.com/esp-rs/esp-hal/tree/esp-hal-v1.2.2/examples
}
