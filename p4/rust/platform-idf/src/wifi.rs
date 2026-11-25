/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Wi-Fi station through the board's radio (on the CrowPanel, the ESP32-C6
//! co-processor via ESP-Hosted). Events from ESP-IDF's event loop arrive in
//! [`supren_wifi_event`] and are published to async waiters.

use core::sync::atomic::{AtomicU32, Ordering};

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;

use crate::board::EspError;

pub const MAX_APS: usize = 24;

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

unsafe extern "C" {
    fn supren_wifi_init() -> i32;
    fn supren_wifi_scan_start() -> i32;
    fn supren_wifi_scan_results(out: *mut AccessPoint, max: u32) -> i32;
    fn supren_wifi_connect(ssid: *const u8, password: *const u8) -> i32;
    fn supren_wifi_start_ap(ssid: *const u8, password: *const u8, address: *const u8) -> i32;
}

const EVENT_SCAN_DONE: u32 = 1;
const EVENT_CONNECTED: u32 = 2;
const EVENT_DISCONNECTED: u32 = 3;
const EVENT_GOT_IP: u32 = 4;

/// Link state change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkEvent {
    Connected,
    Disconnected { reason: u32 },
    GotIp([u8; 4]),
}

static SCAN_DONE: Signal<CriticalSectionRawMutex, ()> = Signal::new();
static LINK: Signal<CriticalSectionRawMutex, LinkEvent> = Signal::new();
/// Current IPv4 (network byte order as u32), 0 when not connected.
static IP: AtomicU32 = AtomicU32::new(0);

#[unsafe(no_mangle)]
extern "C" fn supren_wifi_event(event: u32, arg: u32) {
    match event {
        EVENT_SCAN_DONE => SCAN_DONE.signal(()),
        EVENT_CONNECTED => LINK.signal(LinkEvent::Connected),
        EVENT_DISCONNECTED => {
            IP.store(0, Ordering::Relaxed);
            LINK.signal(LinkEvent::Disconnected { reason: arg });
        }
        EVENT_GOT_IP => {
            IP.store(arg, Ordering::Relaxed);
            LINK.signal(LinkEvent::GotIp(arg.to_le_bytes()));
        }
        _ => {}
    }
}

/// Current IPv4 address, if connected.
pub fn ip() -> Option<[u8; 4]> {
    match IP.load(Ordering::Relaxed) {
        0 => None,
        ip => Some(ip.to_le_bytes()),
    }
}

pub struct Wifi(());

impl Wifi {
    /// Start the station (brings up the link to the radio co-processor).
    /// Runs on the network lane: the co-processor may take seconds to
    /// answer, or never.
    pub async fn init() -> Result<Self, EspError> {
        // SAFETY: plain driver call.
        let err = crate::offload::run_on(&crate::offload::NET, || unsafe { supren_wifi_init() }).await;
        if err == 0 { Ok(Self(())) } else { Err(EspError(err)) }
    }

    /// Scan all channels; returns the number of entries filled in `out`.
    pub async fn scan(&mut self, out: &mut [AccessPoint; MAX_APS]) -> Result<usize, EspError> {
        SCAN_DONE.reset();
        // SAFETY: plain driver call.
        let err = unsafe { supren_wifi_scan_start() };
        if err != 0 {
            return Err(EspError(err));
        }
        SCAN_DONE.wait().await;
        *out = [AccessPoint::EMPTY; MAX_APS];
        // SAFETY: `out` has room for MAX_APS records.
        let n = unsafe { supren_wifi_scan_results(out.as_mut_ptr(), MAX_APS as u32) };
        if n < 0 { Err(EspError(-n)) } else { Ok(n as usize) }
    }

    /// Start connecting; progress arrives through [`Wifi::next_event`].
    pub fn connect(&mut self, ssid: &str, password: &str) -> Result<(), EspError> {
        let mut s = [0u8; 33];
        let mut p = [0u8; 65];
        let (sl, pl) = (ssid.len().min(32), password.len().min(64));
        s.get_mut(..sl).zip(ssid.as_bytes().get(..sl)).map(|(d, v)| d.copy_from_slice(v));
        p.get_mut(..pl).zip(password.as_bytes().get(..pl)).map(|(d, v)| d.copy_from_slice(v));
        // SAFETY: both buffers are NUL-terminated.
        let err = unsafe { supren_wifi_connect(s.as_ptr(), p.as_ptr()) };
        if err == 0 { Ok(()) } else { Err(EspError(err)) }
    }

    /// Also run an access point at the given IPv4 address (WPA2 when `password` has
    /// at least 8 characters, open otherwise).
    pub async fn start_access_point(&mut self, ssid: &str, password: &str, address: &str) -> Result<(), EspError> {
        let (s, p) = (c_string::<33>(ssid), c_string::<65>(password));
        let ip = c_string::<16>(address);
        // SAFETY: all buffers are NUL-terminated and moved into the call.
        let err = crate::offload::run_on(&crate::offload::NET, move || unsafe {
            supren_wifi_start_ap(s.as_ptr(), p.as_ptr(), ip.as_ptr())
        }).await;
        if err == 0 { Ok(()) } else { Err(EspError(err)) }
    }

    pub async fn next_event(&mut self) -> LinkEvent {
        LINK.wait().await
    }
}

/// `text` truncated to N-1 bytes and NUL-terminated.
fn c_string<const N: usize>(text: &str) -> [u8; N] {
    let mut out = [0u8; N];
    let n = text.len().min(N - 1);
    if let (Some(d), Some(s)) = (out.get_mut(..n), text.as_bytes().get(..n)) {
        d.copy_from_slice(s);
    }
    out
}
