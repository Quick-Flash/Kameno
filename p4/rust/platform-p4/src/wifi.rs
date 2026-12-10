/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Stub: Wi-Fi station (PLAN.md Later).

use core::sync::atomic::{AtomicBool, Ordering};

use crate::board::EspError;

pub const MAX_APS: usize = 24;

/// `ESP_ERR_NOT_SUPPORTED`.
const NOT_SUPPORTED: EspError = EspError(0x106);

/// One scanned access point.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct AccessPoint {
    ssid: [u8; 33],
    pub rssi: i8,
    pub channel: u8,
    pub auth: u8,
}

impl AccessPoint {
    pub const EMPTY: Self = Self { ssid: [0; 33], rssi: 0, channel: 0, auth: 0 };

    pub fn ssid(&self) -> &str {
        let len = self.ssid.iter().position(|&b| b == 0).unwrap_or(32);
        core::str::from_utf8(self.ssid.get(..len).unwrap_or(&[])).unwrap_or("?")
    }
}

/// Link state change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkEvent {
    Connected,
    Disconnected { reason: u32 },
    GotIp([u8; 4]),
}

/// Current IPv4 address, if connected.
pub fn ip() -> Option<[u8; 4]> {
    None
}

/// Never constructed yet.
pub struct Wifi(());

impl Wifi {
    /// Start the station.
    pub async fn init() -> Result<Self, EspError> {
        static WARNED: AtomicBool = AtomicBool::new(false);
        if !WARNED.swap(true, Ordering::Relaxed) {
            log::warn!("wifi: not implemented yet (PLAN.md Later)");
        }
        Err(NOT_SUPPORTED)
    }

    /// Scan all channels; returns the number of entries filled in `out`.
    pub async fn scan(&mut self, _out: &mut [AccessPoint; MAX_APS]) -> Result<usize, EspError> {
        Err(NOT_SUPPORTED)
    }

    /// Start connecting; progress arrives through [`Wifi::next_event`].
    pub fn connect(&mut self, _ssid: &str, _password: &str) -> Result<(), EspError> {
        Err(NOT_SUPPORTED)
    }

    /// Also run an access point at the given IPv4 address.
    pub async fn start_access_point(&mut self, _ssid: &str, _password: &str, _address: &str) -> Result<(), EspError> {
        Err(NOT_SUPPORTED)
    }

    pub async fn next_event(&mut self) -> LinkEvent {
        core::future::pending().await
    }
}
