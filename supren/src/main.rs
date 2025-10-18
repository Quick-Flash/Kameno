#![no_std]
#![no_main]

mod mcp23017;
mod ui;
mod led;
mod storage;

use embassy_executor::{Executor, Spawner};
use embassy_futures;
use embassy_rp::config::Config as RpConfig;
use embassy_rp::gpio::{Input, Level, Output, Pull};
use embassy_rp::multicore::{Stack, spawn_core1};
use embassy_rp::peripherals::I2C1;
use embassy_rp::{bind_interrupts, i2c};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Instant, Timer};
use static_cell::StaticCell;

use embassy_rp::{
    peripherals::PIO0,
    pio::{Pio},
};
use panic_probe as _;

use led::led::{neopixel_task, LedColor, LED_COLOR, LED_BRIGHTNESS};
use ui::{DisplayChannel, DisplayData, display_task};

use crate::mcp23017::mcp23017::Mcp23017;
use storage::{init_storage};

// Bind interrupts
bind_interrupts!(struct Irqs {
    I2C1_IRQ => i2c::InterruptHandler<I2C1>;
    PIO0_IRQ_0 => embassy_rp::pio::InterruptHandler<PIO0>;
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
    const SAVE_INTERVAL: u32 = TARGET_FPS * 10; // Save every 10 seconds

    let sender = DISPLAY_CHANNEL.sender();

    // Try to load saved counter
    // let mut counter: u32 = read_u32(keys::COUNTER).await.unwrap_or(0);
    let mut counter: u32 = 0;
    let mut next_update_instant = Instant::now();
    let mut last_frame_duration_us: u32 = 1000;
    let mut encoder_state: u8 = 0x7F; // Default all HIGH (not pressed)

    loop {
        let frame_start_instant = Instant::now();

        counter = counter.wrapping_add(1);

        // // Periodically save counter to flash
        // if counter % SAVE_INTERVAL == 0 {
        //     if write_u32(keys::COUNTER, counter).await.is_err() {
        //         defmt::warn!("Failed to save counter");
        //     }
        // }

        if let Some(new_state) = ENCODER_STATE.try_take() {
            encoder_state = new_state;
        }

        let data = DisplayData {
            counter,
            work_time_us: last_frame_duration_us,
            target_fps: TARGET_FPS,
            target_frame_us: TARGET_FRAME_US.as_micros(),
            encoder_state,
        };

        sender.try_send(data).ok();
        next_update_instant += TARGET_FRAME_US;
        Timer::at(next_update_instant).await;

        let time_spent_us = frame_start_instant.elapsed().as_micros() as u32;
        last_frame_duration_us = time_spent_us.max(1);
    }
}
#[embassy_executor::task]
async fn mcp23017_task(
    i2c: i2c::I2c<'static, I2C1, i2c::Async>,
    mut inta_pin: Input<'static>, // Interrupt for Port A
    mut intb_pin: Input<'static>, // Interrupt for Port B
) {
    let mut expander = Mcp23017::new_default(i2c);

    // Configure MCP23017
    // Set all pins as inputs
    expander.set_direction(0xFFFF).await.unwrap();

    // Enable pull-ups
    expander.set_pullups(0xFFFF).await.unwrap();

    // Configure interrupts on all pins
    expander.write_register(0x04, 0x7F).await.unwrap(); // GPINTENA - enable on A0-A6 (encoder)
    expander.write_register(0x05, 0xFF).await.unwrap(); // GPINTENB - enable all port B

    // Configure IOCON register
    // Bit 1 (INTPOL): 0 = Active-low
    // Bit 2 (ODR): 0 = Active driver output
    // Bit 6 (MIRROR): 0 = Independent INTA/INTB
    expander.configure_iocon(0x00).await.unwrap(); // Independent interrupts

    let mut last_state;

    // Read initial state
    let initial_state = expander.read_gpio().await.unwrap_or(0xFFFF);
    last_state = initial_state;
    let encoder_value = (initial_state & 0x007F) as u8;
    ENCODER_STATE.signal(encoder_value);

    loop {
        // Wait for either interrupt pin
        embassy_futures::select::select(inta_pin.wait_for_low(), intb_pin.wait_for_low()).await;

        // Read which port(s) triggered the interrupt
        let int_flags = expander.read_int_flags().await.unwrap_or(0);

        // Read GPIO state (this clears the interrupt)
        let state = expander.read_gpio().await.unwrap_or(last_state);

        if state != last_state {
            // Check Port A changes (encoder)
            let port_a_changed = (int_flags & 0x00FF) != 0;
            if port_a_changed {
                let encoder_value = (state & 0x007F) as u8;
                ENCODER_STATE.signal(encoder_value);
            }

            // Check Port B changes (if you use them)
            let port_b_changed = (int_flags & 0xFF00) != 0;
            if port_b_changed {
                let port_b_value = ((state >> 8) & 0xFF) as u8;
                defmt::info!("Port B changed: {:08b}", port_b_value);
                // Handle port B here if needed
            }

            last_state = state;
        }

        // Wait for both interrupt pins to go HIGH
        embassy_futures::join::join(inta_pin.wait_for_high(), intb_pin.wait_for_high()).await;
    }
}

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let p = embassy_rp::init(RpConfig::default());

    // Initialize persistent storage - use a different DMA channel than display
    init_storage(p.FLASH, p.DMA_CH2).await;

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
                i2c_config.frequency = 1_000_000; // 1 MHz (Fast mode plus)

                let inta_pin = Input::new(p.PIN_5, Pull::Up);
                let intb_pin = Input::new(p.PIN_6, Pull::Up);
                let i2c = i2c::I2c::new_async(p.I2C1, p.PIN_3, p.PIN_2, Irqs, i2c_config);

                spawner
                    .spawn(mcp23017_task(i2c, inta_pin, intb_pin))
                    .unwrap();

                // Neopixel task setup
                let mut led = Output::new(p.PIN_7, Level::Low); 
                let Pio {
                    mut common, sm0, ..
                } = Pio::new(p.PIO0, Irqs);

                spawner
                    .spawn(neopixel_task(p.PIN_21, p.DMA_CH1, common, sm0, led))
                    .unwrap();
            });
        },
    );

    // Spawn main loop on core 0
    spawner.spawn(main_loop_task()).unwrap();

    Timer::after_millis(5000).await;
    LED_COLOR.signal(LedColor::Green);
    LED_BRIGHTNESS.signal(128);
}
