#![no_std]
#![no_main]

mod driver;
mod storage;
mod ui;

use embassy_executor::{Executor, Spawner};
use embassy_rp::clocks::{ClockConfig, CoreVoltage};
use embassy_rp::config::Config as RpConfig;
use embassy_rp::gpio::{Input, Level, Output, Pull};
use embassy_rp::multicore::{Stack, spawn_core1};
use embassy_rp::peripherals::I2C1;
use embassy_rp::{bind_interrupts, i2c};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_sync::signal::Signal;
use embassy_time::{Instant, Timer};
use static_cell::StaticCell;

use defmt_rtt as _;
use embassy_rp::{peripherals::PIO0, pio::Pio};
use panic_probe as _;

use driver::mcp23017::Mcp23017;
use driver::smart_led::{LED_BRIGHTNESS, LED_COLOR, LedColor, neopixel_task};
use supren_core::ui::display::DisplayData;
use ui::{DisplayChannel, display_task};

use crate::storage::{
    get_cached_active_profile, get_cached_global_settings, update_and_store_active_profile,
};
use storage::init_storage;
use supren_core::io::{RadioIO, RadioIOState};

// Import from core
use crate::ui::display::DisplayPins;
use supren_core::{App, AppConfig, UIControls};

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
static IO_STATE: Signal<CriticalSectionRawMutex, RadioIOState> = Signal::new();
static UI_CONTROLS: Signal<CriticalSectionRawMutex, UIControls> = Signal::new();

#[embassy_executor::task]
async fn main_loop_task() {
    // Get settings from storage
    let settings = get_cached_global_settings();
    let initial_counter = get_cached_active_profile().counter;

    // Create app config
    let config = AppConfig {
        target_fps: settings.target_fps,
        auto_save_interval_secs: settings.auto_save_interval as u64,
    };

    // Create the app (pure business logic)
    let mut app = App::new(config, initial_counter, Instant::now());

    let sender = DISPLAY_CHANNEL.sender();
    let mut io_state: RadioIOState = RadioIOState::empty();

    let mut next_update_instant = Instant::now();

    loop {
        let frame_start = Instant::now();

        // Update app logic
        app.update();

        // Check if we should save
        if app.should_save(Instant::now()) {
            update_and_store_active_profile(|profile| {
                profile.counter = app.counter();
            })
            .await
            .unwrap();
        }

        // Get latest IO state
        if let Some(new_state) = IO_STATE.try_take() {
            io_state = new_state;
        }

        // Send data to display
        let data = DisplayData {
            counter: app.counter(),
            work_time_us: app.last_frame_duration_us(),
            target_fps: app.target_fps(),
            target_frame_us: app.target_frame_us(),
            io_state,
        };
        sender.try_send(data).ok();

        next_update_instant += app.target_frame_duration();
        Timer::at(next_update_instant).await;

        // Record frame timing
        let time_spent_us = frame_start.elapsed().as_micros() as u32;
        app.record_frame_time(time_spent_us);
    }
}

#[embassy_executor::task]
async fn mcp23017_task(
    i2c: i2c::I2c<'static, I2C1, i2c::Async>,
    mut inta_pin: Input<'static>,
    mut intb_pin: Input<'static>,
) {
    let mut expander = Mcp23017::new_default(i2c);

    let mut mcp_exists = false;
    for _ in 0..10 {
        match expander.read_register(0x00).await {
            Ok(_) => {
                mcp_exists = true;
                break;
            }
            Err(_) => {
                Timer::after_millis(5).await;
            }
        }
    }

    if !mcp_exists {
        defmt::warn!("No MCP23017 detected, disabling expander task");
        return;
    }

    // Configure MCP23017
    expander.set_direction(0xFFFF).await.unwrap();
    expander.set_pullups(0xFFFF).await.unwrap();
    expander.write_register(0x04, 0xFF).await.unwrap(); // GPINTENA
    expander.write_register(0x05, 0xFF).await.unwrap(); // GPINTENB

    // Set interrupt on change (not compared to DEFVAL)
    expander.write_register(0x02, 0x00).await.unwrap(); // INTCONA
    expander.write_register(0x03, 0x00).await.unwrap(); // INTCONB

    expander.configure_iocon(0x00).await.unwrap();

    // Read initial state to clear any pending interrupts
    let initial_state = expander.read_gpio().await.unwrap_or(0xFFFF);

    let mut radio_io = RadioIO::new(Instant::now());
    let mut previous_state = initial_state;

    loop {
        // Wait for either interrupt pin to go low or the timer to pass
        embassy_futures::select::select3(
            inta_pin.wait_for_low(),
            intb_pin.wait_for_low(),
            Timer::after_millis(50),
        )
        .await;

        let current_state = expander.read_gpio().await.unwrap_or(previous_state);

        let io_changed = current_state ^ previous_state;

        let now = Instant::now();

        let radio_state = radio_io.update(
            &get_cached_global_settings().io_config,
            current_state as u32,
            io_changed as u32,
            now,
        );

        // Signal the raw state if other tasks need it
        IO_STATE.signal(radio_state);
        UI_CONTROLS.signal(radio_state.ui);

        previous_state = current_state;

        // Small delay for debounce
        Timer::after_micros(500).await;
    }
}

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let mut config = RpConfig::new(ClockConfig::system_freq(275_000_000).unwrap());
    config.clocks.core_voltage = CoreVoltage::V1_15;

    let p = embassy_rp::init(config);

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

                let pins = DisplayPins {
                    spi: p.SPI0,
                    sck: p.PIN_22,
                    mosi: p.PIN_23,
                    dma: p.DMA_CH0,
                    cs,
                    dc,
                    reset,
                };

                spawner.spawn(display_task(pins, receiver)).unwrap();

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
                let Pio { common, sm0, .. } = Pio::new(p.PIO0, Irqs);

                spawner
                    .spawn(neopixel_task(p.PIN_21, p.DMA_CH1, common, sm0))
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
