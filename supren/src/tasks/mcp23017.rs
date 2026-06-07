/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::boards::get_cached_hardware_settings;
use crate::boards::{THREE_POS_SWITCH_MAX_COUNT, TWO_POS_SWITCH_MAX_COUNT};
use crate::driver::mcp23017::Mcp23017;
use embassy_rp::gpio::{Input, Pull};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_sync::signal::Signal;
use embassy_time::{Instant, Timer};
use supren_core::{RadioIO, RadioIOState, UIControls};
use task_runtime::event_task;
use task_runtime::task_handle::TaskHandle;

pub static IO_STATE: Signal<
    CriticalSectionRawMutex,
    RadioIOState<TWO_POS_SWITCH_MAX_COUNT, THREE_POS_SWITCH_MAX_COUNT>,
> = Signal::new();
pub static UI_CONTROLS: Signal<CriticalSectionRawMutex, UIControls> = Signal::new();
/// Raw MCP23017 GPIO bitmask before io_config processing. Buffered for calibration wizard
/// so each transition is processed in order (temporal ordering matters for encoder A/B).
pub static RAW_IO: Channel<CriticalSectionRawMutex, u32, 8> = Channel::new();

#[macro_export]
macro_rules! define_mcp23017_task {
    (
        i2c = $i2c:ty,
        scl = $scl:ty,
        sda = $sda:ty,
        inta = $inta:ty,
        intb = $intb:ty,
        irq = $irq:ty
    ) => {
        #[embassy_executor::task]
        pub async fn mcp23017_task(
            handle: &'static task_runtime::task_handle::TaskHandle,
            i2c: embassy_rp::Peri<'static, $i2c>,
            scl: embassy_rp::Peri<'static, $scl>,
            sda: embassy_rp::Peri<'static, $sda>,
            inta: embassy_rp::Peri<'static, $inta>,
            intb: embassy_rp::Peri<'static, $intb>,
            _irq: $irq,
        ) {
            $crate::tasks::mcp23017::mcp23017_task_impl::<$i2c, $scl, $sda, $inta, $intb, $irq>(
                handle, i2c, scl, sda, inta, intb, _irq,
            )
            .await;
        }
    };
}

pub async fn mcp23017_task_impl<I2C, SCL, SDA, IntA, IntB, IRQ>(
    handle: &'static TaskHandle,
    i2c: embassy_rp::Peri<'static, I2C>,
    scl: embassy_rp::Peri<'static, SCL>,
    sda: embassy_rp::Peri<'static, SDA>,
    inta: embassy_rp::Peri<'static, IntA>,
    intb: embassy_rp::Peri<'static, IntB>,
    _irq: IRQ,
) where
    I2C: embassy_rp::i2c::Instance,
    SCL: embassy_rp::i2c::SclPin<I2C>,
    SDA: embassy_rp::i2c::SdaPin<I2C>,
    IntA: embassy_rp::gpio::Pin,
    IntB: embassy_rp::gpio::Pin,
    IRQ: embassy_rp::interrupt::typelevel::Binding<
            <I2C as embassy_rp::i2c::Instance>::Interrupt,
            embassy_rp::i2c::InterruptHandler<I2C>,
        >,
{
    let mut i2c_config = embassy_rp::i2c::Config::default();
    i2c_config.frequency = 1_000_000; // 1 MHz (Fast mode plus)

    let mut inta_pin = Input::new(inta, Pull::Up);
    let mut intb_pin = Input::new(intb, Pull::Up);

    let i2c = embassy_rp::i2c::I2c::new_async(i2c, scl, sda, _irq, i2c_config);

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
        // Wait for either interrupt pin to go low or the timer to pass
        embassy_futures::select::select3(
            inta_pin.wait_for_low(),
            intb_pin.wait_for_low(),
            Timer::after_millis(50),
        )
        .await;

        // Read INTCAP before GPIO: INTCAP is latched at the moment the interrupt fired,
        // capturing which pin(s) had changed at that instant. Reading GPIO clears the
        // interrupt, so INTCAP must come first to preserve the temporal snapshot.
        let intcap = expander.read_int_capture().await.unwrap_or(previous_state);
        let current_state = expander.read_gpio().await.unwrap_or(previous_state);

        let now = Instant::now();

        let radio_state = radio_io.update(
            &get_cached_hardware_settings().io_config,
            current_state as u32,
            now,
        );

        // Signal the raw state if other tasks need it
        IO_STATE.signal(radio_state);
        UI_CONTROLS.signal(radio_state.ui);
        // Pack intcap in high 16 bits, current gpio in low 16 bits.
        RAW_IO
            .try_send(((intcap as u32) << 16) | (current_state as u32))
            .ok();

        previous_state = current_state;

        // Small delay for debounce
        Timer::after_micros(250).await;
    });
}
