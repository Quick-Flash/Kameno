/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Stub: external game controllers (PLAN.md Later).

use core::sync::atomic::{AtomicBool, Ordering};

use hid_gamepad::GamepadState;

use crate::board::EspError;

/// `ESP_ERR_NOT_SUPPORTED`.
const NOT_SUPPORTED: EspError = EspError(0x106);

/// Connection changes, for whoever drives pairing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadEvent {
    Connected { gamepad: bool },
    Disconnected,
    NothingFound,
}

/// Start the Bluetooth host.
pub async fn init() -> Result<(), EspError> {
    static WARNED: AtomicBool = AtomicBool::new(false);
    if !WARNED.swap(true, Ordering::Relaxed) {
        log::warn!("gamepad: not implemented yet (PLAN.md Later)");
    }
    Err(NOT_SUPPORTED)
}

/// Scan for `seconds` and connect the first controller found.
pub fn pair(_seconds: u32) -> Result<(), EspError> {
    Err(NOT_SUPPORTED)
}

pub async fn next_event() -> PadEvent {
    core::future::pending().await
}

/// Current state of the connected controller, if any.
pub fn state() -> Option<GamepadState> {
    None
}

/// Advertise `name` and manufacturer data `mfg` until the next call.
pub fn beacon(_name: &core::ffi::CStr, _mfg: &[u8]) -> Result<(), EspError> {
    Err(NOT_SUPPORTED)
}
