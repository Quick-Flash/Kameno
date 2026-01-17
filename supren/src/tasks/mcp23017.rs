/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::driver::mcp23017::Mcp23017;
use crate::storage::get_cached_global_settings;
use embassy_rp::gpio::Input;
use embassy_rp::i2c;
use embassy_rp::peripherals::I2C1;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::{Instant, Timer};
use supren_core::{RadioIO, RadioIOState, UIControls};
use task_runtime::event_task;
use task_runtime::task_handle::TaskHandle;

pub static IO_STATE: Signal<CriticalSectionRawMutex, RadioIOState> = Signal::new();
pub static UI_CONTROLS: Signal<CriticalSectionRawMutex, UIControls> = Signal::new();

#[embassy_executor::task]
pub async fn mcp23017_task(
    handle: &'static TaskHandle,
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

    // Use event_task! macro for event-driven behavior with a fallback timer
    event_task!(handle = handle, {
        mcp_loop(&mut inta_pin, &mut intb_pin, &mut expander, &mut previous_state, &mut radio_io).await;

    //     // Wait for either interrupt pin to go low or the timer to pass
    //     embassy_futures::select::select3(
    //         inta_pin.wait_for_low(),
    //         intb_pin.wait_for_low(),
    //         Timer::after_millis(50),
    //     )
    //     .await;
    //
    //     let current_state = expander.read_gpio().await.unwrap_or(previous_state);
    //
    //     let now = Instant::now();
    //
    //     let radio_state = radio_io.update(
    //         &get_cached_global_settings().io_config,
    //         current_state as u32,
    //         now,
    //     );
    //
    //     // Signal the raw state if other tasks need it
    //     IO_STATE.signal(radio_state);
    //     UI_CONTROLS.signal(radio_state.ui);
    //
    //     previous_state = current_state;
    //
    //     // Small delay for debounce
    //     Timer::after_micros(250).await;
    });
}

#[inline(never)]
#[unsafe(link_section = ".data.ramfunc")]
async fn mcp_loop(
    inta_pin: &mut Input<'static>,
    intb_pin: &mut Input<'static>,
    expander: &mut Mcp23017<i2c::I2c<'static, I2C1, i2c::Async>>,
    previous_state: &mut u16,
    radio_io: &mut RadioIO,
) {
    // Wait for either interrupt pin to go low or the timer to pass
    embassy_futures::select::select3(
        inta_pin.wait_for_low(),
        intb_pin.wait_for_low(),
        Timer::after_millis(50),
    )
        .await;

    let current_state = expander.read_gpio().await.unwrap_or(*previous_state);

    let now = Instant::now();

    let radio_state = radio_io.update(
        &get_cached_global_settings().io_config,
        current_state as u32,
        now,
    );

    // Signal the raw state if other tasks need it
    IO_STATE.signal(radio_state);
    UI_CONTROLS.signal(radio_state.ui);

    *previous_state = current_state;

    // Small delay for debounce
    Timer::after_micros(250).await;
}
