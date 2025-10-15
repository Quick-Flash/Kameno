#![no_std]
#![no_main]

mod mcp23017;
mod ui;

use embassy_executor::{Executor, Spawner};
use embassy_rp::config::Config as RpConfig;
use embassy_rp::gpio::{Level, Output};
use embassy_rp::multicore::{Stack, spawn_core1};
use embassy_rp::peripherals::I2C1;
use embassy_rp::{bind_interrupts, i2c};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Instant, Timer};
use static_cell::StaticCell;

use ui::{DisplayChannel, DisplayData, display_task};

use {defmt_rtt as _, panic_probe as _};

use crate::mcp23017::mcp23017::Mcp23017;

// Bind I2C interrupts
bind_interrupts!(struct Irqs {
    I2C1_IRQ => i2c::InterruptHandler<I2C1>;
});

// Stack for core 1
static mut CORE1_STACK: Stack<4096> = Stack::new();
static EXECUTOR1: StaticCell<Executor> = StaticCell::new();

// Static channel for communicating with display task
static DISPLAY_CHANNEL: DisplayChannel = Channel::new();
static ENCODER_STATE: Signal<CriticalSectionRawMutex, u8> = Signal::new();

#[embassy_executor::task]
async fn main_loop_task() {
    const TARGET_FPS: u32 = 120;
    const TARGET_FRAME_US: Duration = Duration::from_micros((1_000_000 / TARGET_FPS) as u64);

    let sender = DISPLAY_CHANNEL.sender();

    let mut counter: u32 = 0;
    let mut next_update_instant = Instant::now();
    let mut last_frame_duration_us: u32 = 1000;
    let mut encoder_state: u8 = 0x7F; // Default all HIGH (not pressed)

    loop {
        let frame_start_instant = Instant::now();

        counter = counter.wrapping_add(1);

        if let Some(new_state) = ENCODER_STATE.try_take() {
            encoder_state = new_state;
        }
        // Send data to display task
        let data = DisplayData {
            counter,
            work_time_us: last_frame_duration_us,
            target_fps: TARGET_FPS,
            target_frame_us: TARGET_FRAME_US.as_micros(),
            encoder_state,
        };

        // Try to send, but don't block if channel is full
        sender.try_send(data).ok();

        // Wait for next scheduled instant
        next_update_instant += TARGET_FRAME_US;
        Timer::at(next_update_instant).await;

        // Measure frame time
        let time_spent_us = frame_start_instant.elapsed().as_micros() as u32;
        last_frame_duration_us = time_spent_us.max(1);
    }
}

#[embassy_executor::task]
async fn mcp23017_task(i2c: i2c::I2c<'static, I2C1, i2c::Async>) {
    let mut expander = Mcp23017::new_default(i2c);

    // Configure as inputs with pull-ups
    expander.set_direction(0xFFFF).await.unwrap();
    expander.set_pullups(0xFFFF).await.unwrap();

    let mut last_state = 0xFFFFu16;

    loop {
        let state = expander.read_gpio().await.unwrap_or(last_state);
        if state != last_state {
            let encoder_value = (state & 0x007F) as u8;
            ENCODER_STATE.signal(encoder_value);
            last_state = state;
        }
        Timer::after(Duration::from_millis(10)).await;
    }
}

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let p = embassy_rp::init(RpConfig::default());

    // Get receiver for display task
    let receiver = DISPLAY_CHANNEL.receiver();

    // Spawn display task on core 1
    spawn_core1(
        p.CORE1,
        unsafe { &mut *core::ptr::addr_of_mut!(CORE1_STACK) },
        move || {
            let executor = EXECUTOR1.init(Executor::new());
            executor.run(|spawner| {
                // Initialize GPIO pins for display
                let cs = Output::new(p.PIN_20, Level::High);
                let dc = Output::new(p.PIN_25, Level::High);
                let reset = Output::new(p.PIN_24, Level::High);

                spawner
                    .spawn(display_task(
                        p.SPI0, p.PIN_22, p.PIN_23, p.DMA_CH0, cs, dc, reset, receiver,
                    ))
                    .unwrap();

                // MCP23017 task setup
                let mut i2c_config = i2c::Config::default();
                i2c_config.frequency = 1_000_000; // 1 Hz (Fast mode plus)

                let i2c = i2c::I2c::new_async(p.I2C1, p.PIN_3, p.PIN_2, Irqs, i2c_config);

                spawner.spawn(mcp23017_task(i2c)).unwrap();
            });
        },
    );

    // Spawn main loop on core 0
    spawner.spawn(main_loop_task()).unwrap();
}
