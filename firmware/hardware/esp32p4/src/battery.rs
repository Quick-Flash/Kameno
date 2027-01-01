/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Battery voltage. The cell (J4, 1S Li-ion, charged by the ETA6098) feeds
//! GPIO20, ADC1 channel 4, through a 200K/100K divider (R92/R93, C190 100 nF):
//! the pin sees a third of it. On USB with no battery the charger's output
//! reads as a full cell. The charger's STAT pin only drives the LED, so
//! charging cannot be told apart from a full battery.
//!
//! Also the two ways to turn the frame off: [`power_off`] for a flat cell, and
//! [`sleep`] when the user asks. The touch chip's INT reaches no GPIO, so a
//! sleeping frame naps, looks for a tap at the start of the boot, and naps
//! again ([`stay_asleep`]).

use core::cell::RefCell;

use critical_section::Mutex;
use esp_hal::Blocking;
use esp_hal::analog::adc::{Adc, AdcCalCurve, AdcConfig, AdcPin, Attenuation};
use esp_hal::gpio::{Level, Output, OutputConfig};
use esp_hal::peripherals::{ADC1, GPIO20, LPWR};
use esp_hal::rtc_cntl::sleep::{LowPower, RtcSleepConfig};

type Pin = AdcPin<GPIO20<'static>, ADC1<'static>, AdcCalCurve<ADC1<'static>>>;

struct Battery {
    adc: Adc<'static, ADC1<'static>, Blocking>,
    pin: Pin,
    sleep: LowPower<'static>,
}

static BATTERY: Mutex<RefCell<Option<Battery>>> = Mutex::new(RefCell::new(None));

/// The divider: R92 200K over R93 100K.
const DIVIDER: u32 = 3;
const SAMPLES: u32 = 8;

/// Below this the cell reads as missing: with no battery the charger's
/// output idles low, and a real cell this flat has been cut off by its
/// protection circuit.
pub const ABSENT_MV: u32 = 2500;
/// A deep sleep after [`power_off`] ends here, to check the cell again.
const SLEEP_SECONDS: u64 = 300;
/// GT911 latches a tap until read. Each poll costs a 0.6 s boot, so leave
/// more time asleep between polls. Keep the sleep screen in sync.
const NAP_SECONDS: u64 = 10;
/// In `LP_STORE15`, which deep sleep keeps and a power cut or the reset
/// button clears: the user put the frame to sleep.
const ASLEEP: u32 = 0x5a5a_4e41;

pub fn install(adc: ADC1<'static>, pin: GPIO20<'static>, lpwr: LPWR<'static>) {
    let mut config = AdcConfig::new();
    // 11 dB covers the pin's 1.0-1.45 V with margin.
    let pin = match config.enable_pin_with_cal::<_, AdcCalCurve<ADC1<'static>>>(pin, Attenuation::_11dB) {
        Ok(pin) => pin,
        Err(e) => {
            log::warn!("battery: ADC pin: {e:?}");
            return;
        }
    };
    match Adc::new(adc, config) {
        Ok(adc) => critical_section::with(|cs| *BATTERY.borrow_ref_mut(cs) = Some(Battery { adc, pin, sleep: LowPower::new(lpwr) })),
        Err(e) => log::warn!("battery: ADC: {e:?}"),
    }
}

/// After a nap of [`sleep`]: unless the screen was tapped, sleep on, with the
/// pads still held. Then, or at any other boot, let go of the pads, before a
/// driver takes them. Call once, right after [`install`].
pub fn stay_asleep() {
    if woke_from_sleep() && asleep() && !crate::touch::tapped() {
        if is_flat(3300) {
            set_asleep(false);
            power_off();
        }
        deep_sleep(NAP_SECONDS);
    }
    set_asleep(false);
    for gpio in HELD {
        pad_hold(gpio, false);
    }
}

fn asleep() -> bool {
    esp_hal::peripherals::LP_SYS::regs().lp_store15().read().bits() == ASLEEP
}

fn set_asleep(on: bool) {
    // SAFETY: a scratch register that nothing else uses.
    esp_hal::peripherals::LP_SYS::regs().lp_store15().write(|w| unsafe { w.bits(if on { ASLEEP } else { 0 }) });
}

/// The battery's voltage in millivolts, averaged over a few readings; `None`
/// if the ADC is not available.
pub fn millivolts() -> Option<u32> {
    let mut sum = 0u32;
    for _ in 0..SAMPLES {
        // One at a time: the display's interrupt cannot wait for all.
        sum += critical_section::with(|cs| {
            let mut slot = BATTERY.borrow_ref_mut(cs);
            let b = slot.as_mut()?;
            b.adc.read_blocking(&mut b.pin).ok().map(u32::from)
        })?;
    }
    Some(sum / SAMPLES * DIVIDER)
}


/// Whether the cell is below `mv`, and stays there: with no battery the
/// charger's output swings between 0.6 and 4.2 V, passing through a flat
/// cell's voltages within 0.1 s. Takes 0.2 s when it is flat.
pub fn is_flat(mv: u32) -> bool {
    (0..20).all(|_| {
        let flat = millivolts().is_some_and(|now| (ABSENT_MV..mv).contains(&now));
        if flat {
            esp_hal::delay::Delay::new().delay_millis(10);
        }
        flat
    })
}

/// Roughly how full a resting 1S Li-ion cell is at `mv`, 0-100.
pub fn percent(mv: u32) -> u8 {
    // (mV, %), from a typical discharge curve.
    const CURVE: [(u32, u32); 7] = [(3300, 0), (3600, 10), (3700, 30), (3800, 50), (3900, 65), (4000, 80), (4150, 100)];
    let Some(i) = CURVE.iter().position(|&(v, _)| mv < v) else { return 100 };
    if i == 0 {
        return 0;
    }
    let ((v0, p0), (v1, p1)) = (CURVE[i - 1], CURVE[i]);
    (p0 + (mv - v0) * (p1 - p0) / (v1 - v0)) as u8
}

/// Whether the chip woke from a [`power_off`] sleep.
pub fn woke_from_sleep() -> bool {
    esp_hal::system::reset_reason() == Some(esp_hal::rtc_cntl::SocResetReason::CoreDeepSleep)
}

/// Turn off what draws current and deep-sleep; the chip resets
/// [`SLEEP_SECONDS`] later, and the boot checks the cell again. Settings
/// are already saved as they change.
pub fn power_off() -> ! {
    log::warn!("battery: low, sleeping for {SLEEP_SECONDS} s");
    turn_off(Level::Low);
    deep_sleep(SLEEP_SECONDS)
}

/// Turn off what draws current until the screen is tapped; the chip then
/// boots afresh. Whoever calls this has seen to games and files.
pub fn sleep() -> ! {
    log::info!("battery: asleep until a tap");
    set_asleep(true);
    // The touch chip stays on, and keeps a tap until it is read.
    turn_off(Level::High);
    let _ = crate::touch::forget();
    deep_sleep(NAP_SECONDS)
}

/// Everything off, and held off through the sleep; the touch chip's reset
/// at `touch`.
fn turn_off(touch: Level) {
    crate::logger::flush();
    crate::audio::suspend_codec();
    // The pads keep these levels through the sleep. Each driver takes its
    // pin back at the next boot, which releases the hold.
    // SAFETY: the system stops here; nothing uses these pins again.
    unsafe {
        // High stops the LED boost (BL_CTRL feeds its feedback; low is full on).
        hold(esp_hal::peripherals::GPIO32::steal().into(), Level::High); // backlight
        hold(esp_hal::peripherals::GPIO33::steal().into(), Level::Low); // LCD reset
        hold(esp_hal::peripherals::GPIO53::steal().into(), Level::Low); // amp enable
        hold(esp_hal::peripherals::GPIO54::steal().into(), Level::Low); // C6 CHIP_PU
        hold(esp_hal::peripherals::GPIO45::steal().into(), Level::High); // SD card power
        hold(esp_hal::peripherals::GPIO23::steal().into(), touch); // touch reset
    }
}

fn deep_sleep(seconds: u64) -> ! {
    // It would keep counting, and end the sleep.
    crate::watchdog().disable();
    let sleep = critical_section::with(|cs| BATTERY.borrow_ref_mut(cs).take().map(|b| b.sleep));
    let Some(mut sleep) = sleep else {
        // Not reached with a working ADC.
        loop {
            core::hint::spin_loop();
        }
    };
    sleep.set_wakeup_deadline(esp_hal::time::Instant::now() + esp_hal::time::Duration::from_secs(seconds));
    sleep.sleep_deep(RtcSleepConfig::deep())
}

/// The pads [`turn_off`] holds.
const HELD: [u8; 6] = [23, 32, 33, 45, 53, 54];

fn hold(pin: esp_hal::gpio::AnyPin<'static>, level: Level) {
    let gpio = esp_hal::gpio::Pin::number(&pin);
    core::mem::forget(Output::new(pin, level, OutputConfig::default()));
    pad_hold(gpio, true);
}

/// Chip v3 keeps pad holds in LP_SYS, which stays powered in deep sleep
/// (ESP-IDF `gpio_ll_hold_en` for rev >= 3). esp-hal's `set_pad_hold`
/// writes the v1 registers in HP_SYS, which deep sleep powers off.
fn pad_hold(gpio: u8, enable: bool) {
    let lp = esp_hal::peripherals::LP_SYS::regs();
    let set = |bits: u32, bit: u8| if enable { bits | 1 << bit } else { bits & !(1 << bit) };
    // SAFETY: one bit per pad; other bits are kept.
    match gpio {
        0..32 => {
            lp.pad_rtc_hold_ctrl0().modify(|r, w| unsafe { w.bits(set(r.bits(), gpio)) });
        }
        32..64 => {
            lp.pad_rtc_hold_ctrl1().modify(|r, w| unsafe { w.bits(set(r.bits(), gpio - 32)) });
        }
        _ => {}
    }
}
