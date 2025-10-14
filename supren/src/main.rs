#![no_std]
#![no_main]

mod ui;

use embassy_rp::gpio::{Level, Output};
use embassy_rp::config::Config as RpConfig;
use embassy_rp::multicore::{spawn_core1, Stack};
use embassy_time::{Duration, Instant, Timer};
use embassy_executor::{Spawner, Executor};
use embassy_sync::channel::Channel;
use static_cell::StaticCell;

use ui::{DisplayData, DisplayChannel, display_task};

use {defmt_rtt as _, panic_probe as _};

// Stack for core 1
static mut CORE1_STACK: Stack<4096> = Stack::new();
static EXECUTOR1: StaticCell<Executor> = StaticCell::new();

// Static channel for communicating with display task
static DISPLAY_CHANNEL: DisplayChannel = Channel::new();

#[embassy_executor::task]
async fn main_loop_task() {
    const TARGET_FPS: u32 = 120;
    const TARGET_FRAME_US: Duration = Duration::from_micros((1_000_000 / TARGET_FPS) as u64);

    let sender = DISPLAY_CHANNEL.sender();

    let mut counter: u32 = 0;
    let mut next_update_instant = Instant::now();
    let mut last_frame_duration_us: u32 = 1000;

    loop {
        let frame_start_instant = Instant::now();

        counter = counter.wrapping_add(1);

        // Send data to display task
        let data = DisplayData {
            counter,
            work_time_us: last_frame_duration_us,
            target_fps: TARGET_FPS,
            target_frame_us: TARGET_FRAME_US.as_micros(),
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

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let p = embassy_rp::init(RpConfig::default());

    // Initialize GPIO pins for display
    let cs = Output::new(p.PIN_1, Level::High);
    let dc = Output::new(p.PIN_25, Level::High);
    let reset = Output::new(p.PIN_24, Level::High);

    // Get receiver for display task
    let receiver = DISPLAY_CHANNEL.receiver();

    // Spawn display task on core 1
    spawn_core1(
        p.CORE1,
        unsafe { &mut *core::ptr::addr_of_mut!(CORE1_STACK) },
        move || {
            let executor = EXECUTOR1.init(Executor::new());
            executor.run(|spawner| {
                spawner.spawn(display_task(
                    p.SPI0,
                    p.PIN_22,
                    p.PIN_23,
                    p.DMA_CH0,
                    cs,
                    dc,
                    reset,
                    receiver,
                )).unwrap();
            });
        },
    );

    // Spawn main loop on core 0
    spawner.spawn(main_loop_task()).unwrap();
}