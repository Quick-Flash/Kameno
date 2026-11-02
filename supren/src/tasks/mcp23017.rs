/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::board_settings::{THREE_POS_SWITCH_MAX_COUNT, TWO_POS_SWITCH_MAX_COUNT};
use crate::board_settings::{get_cached_battery_settings, get_cached_hardware_settings};
use crate::bus::AnyI2c;
use crate::driver::ads7830;
use crate::driver::mcp23017::Mcp23017;
use embassy_rp::gpio::Input;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Instant, Timer};
use supren_core::telemetry::SYSTEM_TELEMETRY;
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
pub static RAW_IO: Channel<CriticalSectionRawMutex, u64, 8> = Channel::new();

/// ADS7830 input wired to the battery divider.
const BATTERY_CHANNEL: u8 = 0;
const BATTERY_PERIOD: Duration = Duration::from_millis(100);
const BATTERY_PERIOD_S: f32 = 0.1;

/// MCP23017 GPIO-expander task. The I2C bus and four interrupt input lines are
/// constructed in the board's `init_and_spawn` (physical pins chosen at runtime from
/// the stored hardware settings) and handed in already type-erased, so this task is
/// not generic over the pin set.
#[allow(clippy::manual_async_fn)]
pub fn mcp23017_task(
    handle: &'static TaskHandle,
    i2c: AnyI2c,
    inta_pin: Input<'static>,
    intb_pin: Input<'static>,
    inta2_pin: Input<'static>,
    intb2_pin: Input<'static>,
) -> impl Future<Output = ()> + Send {
    mcp23017_task_impl(handle, i2c, inta_pin, intb_pin, inta2_pin, intb2_pin)
}

async fn mcp23017_task_impl(
    handle: &'static TaskHandle,
    i2c: AnyI2c,
    mut inta_pin: Input<'static>,
    mut intb_pin: Input<'static>,
    mut inta2_pin: Input<'static>,
    mut intb2_pin: Input<'static>,
) {
    // SAFETY: task wrapper return type proves complete future is Send.
    unsafe { embassy_executor::raw::release_boot_pin().await };

    let mut expander = Mcp23017::new_default(i2c);

    if expander
        .initialize_inputs(&mut embassy_time::Delay)
        .await
        .is_err()
    {
        defmt::warn!(
            "MCP23017 at 0x20 initialization failed after retries; disabling expander task"
        );
        return;
    }
    expander.set_address(0x21);
    let mcp2_exists = expander
        .initialize_inputs(&mut embassy_time::Delay)
        .await
        .is_ok();
    if !mcp2_exists {
        defmt::warn!(
            "MCP23017 at 0x21 initialization failed after retries; disabling second expander"
        );
    }

    expander.set_address(0x20);
    let initial_a = expander.read_gpio().await.unwrap_or(0xFFFF);
    expander.set_address(0x21);
    let initial_b = if mcp2_exists {
        expander.read_gpio().await.unwrap_or(0xFFFF)
    } else {
        0xFFFF
    };
    let initial_state = (initial_a as u32) | ((initial_b as u32) << 16);
    expander.set_address(0x20);

    let mut radio_io = RadioIO::new(Instant::now());
    let mut previous_state = initial_state;
    let poll_interval = Duration::from_millis(5);
    let mut next_poll = Instant::now() + poll_interval;
    let mut next_battery = Instant::now();
    let mut battery_address = None;
    let mut battery_code = None;

    // Use event_task! macro for event-driven behavior with a fallback timer
    event_task!(handle = handle, {
        // Fixed wall-clock fallback cadence. A relative `after_millis(5)` here
        // accumulated both I2C/debounce time and renderer scheduling delay,
        // reducing an intended 200 Hz poll to 151-183 Hz.
        let wake = embassy_futures::select::select5(
            inta_pin.wait_for_low(),
            intb_pin.wait_for_low(),
            async {
                if mcp2_exists {
                    inta2_pin.wait_for_low().await
                } else {
                    core::future::pending::<()>().await
                }
            },
            async {
                if mcp2_exists {
                    intb2_pin.wait_for_low().await
                } else {
                    core::future::pending::<()>().await
                }
            },
            Timer::at(next_poll),
        )
        .await;
        let timer_fired = matches!(wake, embassy_futures::select::Either5::Fifth(()));

        // Read INTCAP before GPIO: INTCAP is latched at the moment the interrupt fired,
        // capturing which pin(s) had changed at that instant. Reading GPIO clears the
        // interrupt, so INTCAP must come first to preserve the temporal snapshot.
        expander.set_address(0x20);
        let intcap_a = expander
            .read_int_capture()
            .await
            .unwrap_or(previous_state as u16);
        let read_a = expander.read_gpio().await;
        let current_a = read_a.unwrap_or(previous_state as u16);
        expander.set_address(0x21);
        let mut fresh_b = false;
        let (intcap_b, current_b) = if mcp2_exists {
            let intcap_b = expander
                .read_int_capture()
                .await
                .unwrap_or((previous_state >> 16) as u16);
            let read_b = expander.read_gpio().await;
            fresh_b = read_b.is_ok();
            (intcap_b, read_b.unwrap_or((previous_state >> 16) as u16))
        } else {
            (0xFFFF, 0xFFFF)
        };
        let intcap = (intcap_a as u32) | ((intcap_b as u32) << 16);
        let current_state = (current_a as u32) | ((current_b as u32) << 16);

        let now = Instant::now();

        let io_config = get_cached_hardware_settings().io_config;
        let radio_state = radio_io.update(&io_config, current_state, now);
        let needs_b = io_config
            .switches
            .two_pos
            .iter()
            .take(usize::from(io_config.two_pos_count))
            .any(|switch| switch.pin.pin >= 16)
            || io_config
                .switches
                .three_pos
                .iter()
                .take(usize::from(io_config.three_pos_count))
                .any(|switch| switch.high.pin >= 16 || switch.low.pin >= 16);
        crate::tasks::crsf::publish_switches(
            &radio_state.switches,
            io_config.two_pos_count,
            io_config.three_pos_count,
            read_a.is_ok() && (!needs_b || fresh_b),
        );

        // Published here, not in the HID task, so the HID page shows
        // presses with no USB host attached.
        crate::tasks::usb_serial::publish_hid_buttons(&radio_state);
        // Always update the IO state for the main loop (switch positions, etc.)
        IO_STATE.signal(radio_state);

        // Only wake the display task when something actually happened: a GPIO
        // edge fired (switch/button/encoder changed), or a time-based button
        // state transition is active (Held, HeldRepeating). Idle timer ticks
        // with no activity produce no UI_CONTROLS signal, avoiding spurious
        // renders on static screens.
        if current_state != previous_state || radio_state.ui.is_active() {
            // Merge into a value the display task has not read yet, so an
            // edge survives a long frame.
            let ui = match UI_CONTROLS.try_take() {
                Some(mut pending) => {
                    pending.absorb(radio_state.ui);
                    pending
                }
                None => radio_state.ui,
            };
            UI_CONTROLS.signal(ui);
        }

        // RAW_IO is NOT edge-gated: the calibration wizard must observe the
        // resting GPIO state during its settling window to learn a correct
        // baseline (and thus pin polarity), even when the user is — as
        // instructed — pressing nothing. Idle samples arrive every poll
        // timeout (~50ms); try_send drops them harmlessly when nothing is
        // consuming. Pack intcap in high 32 bits, current gpio in low 32 bits.
        RAW_IO
            .try_send(((intcap as u64) << 32) | current_state as u64)
            .ok();

        previous_state = current_state;

        if now >= next_battery {
            next_battery = now + BATTERY_PERIOD;
            sample_battery(expander.i2c(), &mut battery_address, &mut battery_code).await;
        }

        // Small delay for debounce
        Timer::after_micros(250).await;

        if timer_fired {
            next_poll += poll_interval;
            let now = Instant::now();
            while next_poll <= now {
                next_poll += poll_interval;
            }
        }
    });
}

/// Reads the battery divider and publishes the filtered voltage. `address`
/// stays `None` until a probe finds the ADC; a failed read clears it so the
/// next sample probes again.
async fn sample_battery(i2c: &mut AnyI2c, address: &mut Option<u8>, filtered: &mut Option<f32>) {
    let Some(addr) = *address else {
        // The probe conversion runs while the reference powers up; discard it.
        for candidate in ads7830::ADDRESSES {
            if ads7830::read(i2c, candidate, BATTERY_CHANNEL).await.is_ok() {
                defmt::info!("ADS7830 found at {=u8:#x}", candidate);
                *address = Some(candidate);
                break;
            }
        }
        return;
    };
    let Ok(code) = ads7830::read(i2c, addr, BATTERY_CHANNEL).await else {
        defmt::warn!("ADS7830 read failed; probing again");
        *address = None;
        *filtered = None;
        SYSTEM_TELEMETRY.set_battery_mv(0);
        return;
    };
    let settings = get_cached_battery_settings();
    let code = f32::from(code);
    let code = match *filtered {
        Some(previous) => {
            let tau = f32::from(settings.filter_time_s);
            previous + BATTERY_PERIOD_S / (tau + BATTERY_PERIOD_S) * (code - previous)
        }
        None => code,
    };
    *filtered = Some(code);
    // Scale applies after the filter so a calibration edit shows at once.
    let scale = f32::from(settings.voltage_scale) / 1000.0;
    let pin_mv = code * (ads7830::REFERENCE_MV as f32 / 256.0);
    SYSTEM_TELEMETRY.set_battery_mv((pin_mv * scale) as u32);
}
