/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! External game controllers. The board's HID host (BLE HID-over-GATT on
//! the CrowPanel) delivers the pad's report map once and then input
//! reports; `hid-gamepad` parses and decodes them into [`GamepadState`].

use core::cell::RefCell;

use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use hid_gamepad::{GamepadLayout, GamepadState};

use crate::board::EspError;

unsafe extern "C" {
    fn supren_ble_init() -> i32;
    fn supren_ble_pair(seconds: u32) -> i32;
    fn supren_ble_beacon(name: *const core::ffi::c_char, mfg: *const u8, mfg_len: u32) -> i32;
}

const EVENT_CONNECTED: u32 = 1;
const EVENT_INPUT: u32 = 2;
const EVENT_DISCONNECTED: u32 = 3;
const EVENT_SCAN_EMPTY: u32 = 4;

/// Connection changes, for whoever drives pairing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadEvent {
    Connected { gamepad: bool },
    Disconnected,
    NothingFound,
}

struct Pad {
    layout: Option<GamepadLayout>,
    state: GamepadState,
}

static PAD: Mutex<CriticalSectionRawMutex, RefCell<Pad>> =
    Mutex::new(RefCell::new(Pad { layout: None, state: GamepadState { buttons: 0, axes: [0; 4], hat: None } }));
static EVENTS: Signal<CriticalSectionRawMutex, PadEvent> = Signal::new();

#[unsafe(no_mangle)]
extern "C" fn supren_gamepad_event(event: u32, report_id: u32, data: *const u8, len: u32) {
    let bytes: &[u8] = if data.is_null() || len == 0 {
        &[]
    } else {
        // SAFETY: the board passes a valid buffer for the call's duration.
        unsafe { core::slice::from_raw_parts(data, len as usize) }
    };
    match event {
        EVENT_CONNECTED => {
            let layout = GamepadLayout::parse(bytes).ok();
            let gamepad = layout.is_some();
            PAD.lock(|p| {
                let mut p = p.borrow_mut();
                p.layout = layout;
                p.state = GamepadState::default();
            });
            EVENTS.signal(PadEvent::Connected { gamepad });
        }
        EVENT_INPUT => {
            // BLE delivers the report ID separately; the parser expects it
            // as the first byte when the descriptor uses IDs.
            let mut report = [0u8; 65];
            let n = bytes.len().min(64);
            report[0] = report_id as u8;
            if let (Some(dst), Some(src)) = (report.get_mut(1..1 + n), bytes.get(..n)) {
                dst.copy_from_slice(src);
            }
            PAD.lock(|p| {
                let p = &mut *p.borrow_mut();
                if let Some(layout) = p.layout.as_ref() {
                    let input = if layout.uses_report_ids() { &report[..1 + n] } else { &report[1..1 + n] };
                    layout.decode(input, &mut p.state);
                }
            });
        }
        EVENT_DISCONNECTED => {
            PAD.lock(|p| *p.borrow_mut() = Pad { layout: None, state: GamepadState::default() });
            EVENTS.signal(PadEvent::Disconnected);
        }
        EVENT_SCAN_EMPTY => EVENTS.signal(PadEvent::NothingFound),
        _ => {}
    }
}

/// Start the Bluetooth host. Requires the radio co-processor link (start
/// Wi-Fi first on hosted boards).
pub async fn init() -> Result<(), EspError> {
    // On the network lane: it waits on the co-processor.
    // SAFETY: plain driver call.
    let err = crate::offload::run_on(&crate::offload::NET, || unsafe { supren_ble_init() }).await;
    if err == 0 { Ok(()) } else { Err(EspError(err)) }
}

/// Scan for `seconds` and connect the first controller found. The pad must
/// be in pairing mode.
pub fn pair(seconds: u32) -> Result<(), EspError> {
    // SAFETY: plain driver call.
    let err = unsafe { supren_ble_pair(seconds) };
    if err == 0 { Ok(()) } else { Err(EspError(err)) }
}

pub async fn next_event() -> PadEvent {
    EVENTS.wait().await
}

/// Current state of the connected controller, if any.
pub fn state() -> Option<GamepadState> {
    PAD.lock(|p| {
        let p = p.borrow();
        p.layout.as_ref().map(|_| p.state)
    })
}

/// Advertise `name` and manufacturer data `mfg` (company id first) until the
/// next call; fails until Bluetooth is up.
pub fn beacon(name: &core::ffi::CStr, mfg: &[u8]) -> Result<(), EspError> {
    // SAFETY: NUL-terminated name; `mfg` is readable for its length.
    let err = unsafe { supren_ble_beacon(name.as_ptr(), mfg.as_ptr(), mfg.len() as u32) };
    if err == 0 { Ok(()) } else { Err(EspError(err)) }
}
