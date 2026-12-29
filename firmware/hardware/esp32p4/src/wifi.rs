/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Wi-Fi through the C6: ESP-Hosted RPC (protobuf in a small TLV envelope on
//! the serial interface) for control, Ethernet frames on the station (or
//! access point) interface for data, which go to the TCP/IP stack in `net`.
//!
//! [`Wifi`] owns the link. Its methods, and above all [`Wifi::next_event`],
//! run the pump that moves frames, so keep one task waiting in
//! `next_event` once connected.

use alloc::collections::VecDeque;
use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU32, Ordering};

use embassy_futures::select::select3;
use embassy_time::{Duration, Instant, Timer};

use crate::board::EspError;
use crate::hosted::{IF_AP, IF_SERIAL, IF_STA, Link, boot_event};
use crate::net;

pub const MAX_APS: usize = 24;

/// `ESP_ERR_INVALID_ARG`.
const INVALID_ARG: EspError = EspError(0x102);
/// `ESP_FAIL`.
const FAIL: EspError = EspError(-1);
/// `ESP_ERR_INVALID_STATE`: the C6 restarted on its own.
const C6_RESTARTED: EspError = EspError(0x103);
/// The router stopped answering ([`net::Lease::Unheard`]).
const UNHEARD: EspError = EspError(110);
/// `ESP_ERR_TIMEOUT`.
const TIMEOUT: EspError = EspError(0x107);

// RPC message ids (requests; responses are +0x100, events from 0x300).
const REQ_GET_MAC: u32 = 257;
const REQ_SET_MODE: u32 = 260;
const REQ_WIFI_SET_PS: u32 = 270;
const REQ_WIFI_INIT: u32 = 278;
const REQ_WIFI_START: u32 = 280;
const REQ_WIFI_CONNECT: u32 = 282;
const REQ_WIFI_DISCONNECT: u32 = 283;
const REQ_WIFI_SET_CONFIG: u32 = 284;
const REQ_SCAN_START: u32 = 286;
const REQ_SCAN_GET_AP_RECORDS: u32 = 289;
const EVENT_ESP_INIT: u32 = 769;
const EVENT_AP_STA_CONNECTED: u32 = 771;
const EVENT_AP_STA_DISCONNECTED: u32 = 772;
const EVENT_NO_ARGS: u32 = 773;
const EVENT_STA_CONNECTED: u32 = 775;
const EVENT_STA_DISCONNECTED: u32 = 776;

const RPC_TIMEOUT: Duration = Duration::from_secs(15);
const REQ_OTA_ACTIVATE: u32 = 266;
const REQ_OTA_BEGIN: u32 = 272;
const REQ_OTA_WRITE: u32 = 273;
const REQ_OTA_END: u32 = 274;
const REQ_CUSTOM: u32 = 388;
/// Our custom message telling new radio firmware to stay (`tools/radio`).
const KEEP_MESSAGE: u64 = 0x4B4D_0001;
const TRIAL: Duration = Duration::from_secs(120);
/// A pump that takes longer is stuck on the link.
const PUMP_TIMEOUT: Duration = Duration::from_secs(5);
/// How long the pump waits for something to move.
const IDLE_WAIT: Duration = Duration::from_millis(500);
/// Link errors in a row before the C6 is reset.
const MAX_ERRORS: u32 = 3;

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

/// IPv4 address as big-endian u32; 0 when none.
static IP: AtomicU32 = AtomicU32::new(0);

/// Current IPv4 address, if connected.
pub fn ip() -> Option<[u8; 4]> {
    let ip = IP.load(Ordering::Relaxed);
    (ip != 0).then(|| ip.to_be_bytes())
}

/// Minimal protobuf: the few field kinds the RPC messages use.
mod pb {
    use alloc::vec::Vec;

    fn varint(out: &mut Vec<u8>, mut v: u64) {
        while v >= 0x80 {
            out.push(v as u8 | 0x80);
            v >>= 7;
        }
        out.push(v as u8);
    }

    pub fn uint(out: &mut Vec<u8>, field: u32, v: u64) {
        varint(out, u64::from(field) << 3);
        varint(out, v);
    }

    pub fn int(out: &mut Vec<u8>, field: u32, v: i32) {
        uint(out, field, i64::from(v) as u64);
    }

    pub fn bytes(out: &mut Vec<u8>, field: u32, b: &[u8]) {
        varint(out, u64::from(field) << 3 | 2);
        varint(out, b.len() as u64);
        out.extend_from_slice(b);
    }

    pub enum Val<'a> {
        Int(u64),
        Bytes(&'a [u8]),
    }

    fn read_varint(buf: &mut &[u8]) -> Option<u64> {
        let mut v = 0u64;
        for shift in (0..64).step_by(7) {
            let (&b, rest) = buf.split_first()?;
            *buf = rest;
            v |= u64::from(b & 0x7F) << shift;
            if b & 0x80 == 0 {
                return Some(v);
            }
        }
        None
    }

    /// Next field of a message, skipping fixed-width ones.
    pub fn next<'a>(buf: &mut &'a [u8]) -> Option<(u32, Val<'a>)> {
        loop {
            let key = read_varint(buf)?;
            let field = (key >> 3) as u32;
            match key & 7 {
                0 => return Some((field, Val::Int(read_varint(buf)?))),
                2 => {
                    let len = usize::try_from(read_varint(buf)?).ok()?;
                    let (v, rest) = buf.split_at_checked(len)?;
                    *buf = rest;
                    return Some((field, Val::Bytes(v)));
                }
                1 => *buf = buf.get(8..)?,
                5 => *buf = buf.get(4..)?,
                _ => return None,
            }
        }
    }

    pub fn int_field(mut msg: &[u8], field: u32) -> Option<i64> {
        while let Some((f, v)) = next(&mut msg) {
            if let (true, Val::Int(i)) = (f == field, v) {
                return Some(i as i64);
            }
        }
        None
    }

    pub fn bytes_field(mut msg: &[u8], field: u32) -> Option<&[u8]> {
        while let Some((f, v)) = next(&mut msg) {
            if let (true, Val::Bytes(b)) = (f == field, v) {
                return Some(b);
            }
        }
        None
    }
}

/// Wi-Fi through the C6.
pub struct Wifi {
    link: Link,
    uid: u32,
    /// Serial-interface bytes of a message still arriving in fragments.
    serial: Vec<u8>,
    /// Last RPC response: message id and payload.
    response: Option<(u32, Vec<u8>)>,
    events: VecDeque<LinkEvent>,
    /// Credentials `connect` asked for, applied by the pump.
    join: Option<(String, String)>,
    /// New radio firmware not yet kept, and since when it has had a network.
    trial: Option<Option<Instant>>,
    /// Interface the data frames use: station, or access point.
    data_if: u8,
    /// The station's MAC address.
    mac: [u8; 6],
    /// The access point to bring back after a C6 reset.
    access_point: Option<(String, String)>,
    /// Link errors in a row.
    errors: u32,
}

impl Wifi {
    /// Bring up the C6 and start the station.
    pub async fn init() -> Result<Self, EspError> {
        let (link, boot) = Link::open().await.map_err(|_| FAIL)?;
        let v = boot.version;
        log::info!(
            "wifi: C6 up: chip {:#x}, caps {:#x}/{:#x}, firmware {}.{}.{}",
            boot.chip,
            boot.capabilities,
            boot.ext_capabilities,
            v >> 16,
            (v >> 8) & 0xFF,
            v & 0xFF
        );
        let mut wifi =
            Self {
                link,
                uid: 0,
                serial: Vec::new(),
                response: None,
                events: VecDeque::new(),
                join: None,
            trial: None,
                data_if: IF_STA,
                mac: [0; 6],
                access_point: None,
                errors: 0,
            };
        wifi.start_radio().await?;
        wifi.mac = wifi.mac(0).await?; // WIFI_IF_STA
        net::start(wifi.mac);
        Ok(wifi)
    }

    /// Initialize and start the C6's Wi-Fi as a station.
    async fn start_radio(&mut self) -> Result<(), EspError> {
        // WIFI_INIT_CONFIG_DEFAULT as ESP-IDF builds it for the C6.
        let mut cfg = Vec::new();
        for (field, value) in [
            (1, 16),  // static_rx_buf_num
            (2, 64),  // dynamic_rx_buf_num
            (3, 1),   // tx_buf_type: dynamic
            (5, 32),  // dynamic_tx_buf_num
            (8, 1),   // ampdu_rx_enable
            (9, 1),   // ampdu_tx_enable
            (11, 1),  // nvs_enable
            (13, 32), // rx_ba_win
            (15, 752), // beacon_max_len
            (16, 32), // mgmt_sbuf_num
            (17, 1),  // feature_caps: WPA3-SAE
            (18, 1),  // sta_disconnected_pm
            (19, 7),  // espnow_max_encrypt_num
            (20, 0x1F2F_3F4F), // magic
            (22, 5),  // rx_mgmt_buf_num
            (23, 3),  // tx_hetb_queue_num
        ] {
            pb::uint(&mut cfg, field, value);
        }
        let mut req = Vec::new();
        pb::bytes(&mut req, 1, &cfg);
        self.call(REQ_WIFI_INIT, &req).await?;

        let mut req = Vec::new();
        pb::int(&mut req, 1, 1); // WIFI_MODE_STA
        self.call(REQ_SET_MODE, &req).await?;
        self.call(REQ_WIFI_START, &[]).await?;
        // No modem sleep: dozing between beacons put ~100 ms on every round
        // trip, which capped what the frame could send.
        let mut req = Vec::new();
        pb::int(&mut req, 1, 0); // WIFI_PS_NONE
        self.call(REQ_WIFI_SET_PS, &req).await?;
        Ok(())
    }

    /// Reset the C6 and bring back what it was doing. The station reports
    /// `Disconnected` (its owner connects again); an access point comes back
    /// with the same name, address and sockets.
    ///
    /// Without `reset`, the C6 is restarting itself into new firmware: only
    /// connect. True if it came up that way, without a reset.
    async fn recover(&mut self, reset: bool) -> bool {
        let mut pulse = reset;
        loop {
            if pulse {
                log::warn!("wifi: resetting the C6");
                // New firmware not yet kept gives way to the one before it.
                if self.trial.take().is_some() {
                    log::warn!("c6: the new firmware was not kept; the old one returns");
                }
            }
            IP.store(0, Ordering::Relaxed);
            net::link_down();
            self.serial.clear();
            self.response = None;
            self.join = None;
            let result = async {
                self.link.restart(pulse).await.map_err(|_| FAIL)?;
                self.start_radio().await?;
                if let Some((ssid, password)) = self.access_point.clone() {
                    self.configure_access_point(&ssid, &password).await?;
                }
                Ok::<(), EspError>(())
            }
            .await;
            match result {
                Ok(()) => break,
                Err(e) => {
                    log::warn!("wifi: C6 reset failed: {e:?}");
                    Timer::after_secs(2).await;
                }
            }
            pulse = true;
        }
        self.errors = 0;
        if self.data_if == IF_AP {
            IP.store(net::address().map_or(0, u32::from_be_bytes), Ordering::Relaxed);
            log::info!("wifi: access point back");
        }
        self.events.push_back(LinkEvent::Disconnected { reason: 0 });
        !pulse
    }

    /// Write radio firmware (an ESP32-C6 ESP-Hosted image with Kameno's
    /// one-start patch, `tools/radio`) and start it on trial: it stays once it
    /// has been on a network for [`TRIAL`], else a reset brings the old back.
    pub async fn update_radio(&mut self, image: &[u8]) {
        if self.trial.is_some() {
            // Writing now would erase the firmware to fall back to.
            log::warn!("c6: the last update is still on trial; send this again later");
            return;
        }
        log::info!("c6: sending {} bytes", image.len());
        if let Err(e) = self.send_radio(image).await {
            log::error!("c6: update failed: {e:?}; nothing changed");
            return;
        }
        // Factory firmware restarts 5 s after the image, ESP-Hosted 2 s after
        // being told to.
        Timer::after_secs(8).await;
        if self.recover(false).await {
            self.trial = Some(None);
            log::info!("c6: new firmware on trial");
        } else {
            log::error!("c6: the new firmware did not start");
        }
    }

    async fn send_radio(&mut self, image: &[u8]) -> Result<(), EspError> {
        self.call(REQ_OTA_BEGIN, &[]).await?;
        for chunk in image.chunks(1400) {
            let mut req = Vec::new();
            pb::bytes(&mut req, 1, chunk);
            self.call(REQ_OTA_WRITE, &req).await?;
        }
        self.call(REQ_OTA_END, &[]).await?;
        // Factory firmware has no such request and restarts by itself.
        let _ = self.call(REQ_OTA_ACTIVATE, &[]).await;
        Ok(())
    }

    /// Keep firmware on trial once it has held a network for [`TRIAL`].
    async fn judge_trial(&mut self) {
        let Some(since) = self.trial else { return };
        if IP.load(Ordering::Relaxed) == 0 {
            self.trial = Some(None);
        } else if since.is_none() {
            self.trial = Some(Some(Instant::now()));
        } else if since.is_some_and(|at| at.elapsed() >= TRIAL) {
            self.trial = None;
            let mut req = Vec::new();
            pb::uint(&mut req, 1, KEEP_MESSAGE);
            match self.call(REQ_CUSTOM, &req).await {
                Ok(_) => log::info!("c6: new firmware kept"),
                Err(e) => log::warn!("c6: could not keep it: {e:?}"),
            }
        }
    }

    /// MAC address of interface `iface` (0 station, 1 access point).
    async fn mac(&mut self, iface: i32) -> Result<[u8; 6], EspError> {
        let mut req = Vec::new();
        pb::int(&mut req, 1, iface);
        let resp = self.rpc(REQ_GET_MAC, &req).await?;
        let mac: [u8; 6] = pb::bytes_field(&resp, 1).and_then(|m| m.try_into().ok()).ok_or(FAIL)?;
        log::info!(
            "wifi: {} MAC {:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
            if iface == 0 { "station" } else { "access point" },
            mac[0],
            mac[1],
            mac[2],
            mac[3],
            mac[4],
            mac[5]
        );
        Ok(mac)
    }

    /// Scan all channels (not while joining); returns the number of entries filled in `out`.
    pub async fn scan(&mut self, out: &mut [AccessPoint; MAX_APS]) -> Result<usize, EspError> {
        let mut req = Vec::new();
        pb::uint(&mut req, 2, 1); // block until done
        self.call(REQ_SCAN_START, &req).await?;
        let mut req = Vec::new();
        pb::int(&mut req, 1, MAX_APS as i32);
        let resp = self.call(REQ_SCAN_GET_AP_RECORDS, &req).await?;
        let mut n = 0;
        let mut msg = resp.as_slice();
        while let Some((field, value)) = pb::next(&mut msg) {
            let (3, pb::Val::Bytes(rec), Some(ap)) = (field, value, out.get_mut(n)) else { continue };
            *ap = AccessPoint::EMPTY;
            let ssid = pb::bytes_field(rec, 2).unwrap_or(&[]);
            let len = ssid.len().min(32);
            ap.ssid[..len].copy_from_slice(&ssid[..len]);
            ap.rssi = pb::int_field(rec, 5).unwrap_or(0) as i8;
            ap.channel = pb::int_field(rec, 3).unwrap_or(0) as u8;
            ap.auth = pb::int_field(rec, 6).unwrap_or(0) as u8;
            n += 1;
        }
        Ok(n)
    }

    /// Start connecting; progress arrives through [`Wifi::next_event`].
    pub fn connect(&mut self, ssid: &str, password: &str) -> Result<(), EspError> {
        self.join = Some((ssid.into(), password.into()));
        Ok(())
    }

    /// Become a WPA2 access point at `address` (a.b.c.d, a /24 of its
    /// own), handing out addresses to who joins. Data goes to who joined
    /// it; the station can still scan and [`connect`](Self::connect).
    /// Keep a task in [`Wifi::next_event`] afterwards to move frames.
    pub async fn start_access_point(&mut self, ssid: &str, password: &str, address: &str) -> Result<(), EspError> {
        let mut ip = [0u8; 4];
        let mut parts = address.split('.');
        for b in &mut ip {
            *b = parts.next().and_then(|p| p.parse().ok()).ok_or(INVALID_ARG)?;
        }
        // An unfinished join would refuse the next one.
        self.join = None;
        let _ = self.call(REQ_WIFI_DISCONNECT, &[]).await;
        self.configure_access_point(ssid, password).await?;
        let mac = self.mac(1).await?;
        net::become_access_point(mac, ip);
        self.data_if = IF_AP;
        self.access_point = Some((ssid.into(), password.into()));
        IP.store(u32::from_be_bytes(ip), Ordering::Relaxed);
        Ok(())
    }

    /// End the access point once the station has connected
    /// ([`LinkEvent::Connected`]) and ask for an address there.
    pub async fn become_station(&mut self) -> Result<(), EspError> {
        let mut req = Vec::new();
        pb::int(&mut req, 1, 1); // WIFI_MODE_STA
        self.call(REQ_SET_MODE, &req).await?;
        self.access_point = None;
        self.data_if = IF_STA;
        IP.store(0, Ordering::Relaxed);
        net::become_station(self.mac);
        Ok(())
    }

    async fn configure_access_point(&mut self, ssid: &str, password: &str) -> Result<(), EspError> {
        let mut req = Vec::new();
        pb::int(&mut req, 1, 3); // WIFI_MODE_APSTA
        self.call(REQ_SET_MODE, &req).await?;

        let mut pmf = Vec::new();
        pb::uint(&mut pmf, 1, 1); // PMF capable
        let mut ap = Vec::new();
        pb::bytes(&mut ap, 1, ssid.as_bytes());
        pb::bytes(&mut ap, 2, password.as_bytes());
        pb::uint(&mut ap, 3, ssid.len() as u64);
        pb::uint(&mut ap, 4, 1); // channel
        pb::int(&mut ap, 5, 3); // WIFI_AUTH_WPA2_PSK
        pb::uint(&mut ap, 7, 4); // stations at once
        pb::uint(&mut ap, 8, 100); // beacon interval (TU)
        pb::bytes(&mut ap, 11, &pmf);
        let mut cfg = Vec::new();
        pb::bytes(&mut cfg, 1, &ap);
        let mut req = Vec::new();
        pb::int(&mut req, 1, 1); // WIFI_IF_AP
        pb::bytes(&mut req, 2, &cfg);
        self.call(REQ_WIFI_SET_CONFIG, &req).await?;
        Ok(())
    }

    /// Run the link until the next state change, or until `deadline`.
    pub async fn next_event(&mut self, deadline: Instant) -> Option<LinkEvent> {
        loop {
            if let Some(e) = self.events.pop_front() {
                return Some(e);
            }
            // Between packets: dropping a transfer half done loses its data.
            if Instant::now() >= deadline {
                return None;
            }
            if let Some((ssid, password)) = self.join.take()
                && let Err(e) = self.join_network(&ssid, &password).await
            {
                log::warn!("wifi: connect failed: {e:?}");
                return Some(LinkEvent::Disconnected { reason: 0 });
            }
            self.judge_trial().await;
            match embassy_time::with_timeout(PUMP_TIMEOUT, self.pump()).await {
                Ok(Ok(())) => self.errors = 0,
                Ok(Err(C6_RESTARTED)) => {
                    log::warn!("wifi: the C6 restarted");
                    self.recover(true).await;
                }
                Ok(Err(UNHEARD)) => {
                    log::warn!("wifi: the router stopped answering");
                    self.recover(true).await;
                }
                Ok(Err(e)) => {
                    self.errors += 1;
                    log::warn!("wifi: link error {e:?} ({} in a row)", self.errors);
                    if self.errors >= MAX_ERRORS {
                        self.recover(true).await;
                    } else {
                        Timer::after_millis(100).await;
                    }
                }
                Err(_) => {
                    log::warn!("wifi: link stuck");
                    self.recover(true).await;
                }
            }
        }
    }

    async fn join_network(&mut self, ssid: &str, password: &str) -> Result<(), EspError> {
        let mut threshold = Vec::new();
        // Weakest auth: WPA2-PSK, or none for a network without a password.
        pb::int(&mut threshold, 2, if password.is_empty() { 0 } else { 3 });
        let mut pmf = Vec::new();
        pb::uint(&mut pmf, 1, 1); // PMF capable
        let mut sta = Vec::new();
        pb::bytes(&mut sta, 1, ssid.as_bytes());
        pb::bytes(&mut sta, 2, password.as_bytes());
        pb::int(&mut sta, 3, 1); // scan all channels, pick the strongest
        pb::bytes(&mut sta, 9, &threshold);
        pb::bytes(&mut sta, 10, &pmf);
        let mut cfg = Vec::new();
        pb::bytes(&mut cfg, 2, &sta);
        let mut req = Vec::new();
        pb::int(&mut req, 1, 0); // WIFI_IF_STA
        pb::bytes(&mut req, 2, &cfg);
        self.call(REQ_WIFI_SET_CONFIG, &req).await?;
        self.call(REQ_WIFI_CONNECT, &[]).await?;
        Ok(())
    }

    /// An RPC whose response carries `int32 resp = 1` (0 = OK).
    async fn call(&mut self, id: u32, body: &[u8]) -> Result<Vec<u8>, EspError> {
        let resp = self.rpc(id, body).await?;
        match pb::int_field(&resp, 1).unwrap_or(0) as i32 {
            0 => Ok(resp),
            e => {
                log::warn!("wifi: RPC {id} failed: {e:#x}");
                Err(EspError(e))
            }
        }
    }

    /// Send a request and pump the link until its response arrives.
    async fn rpc(&mut self, id: u32, body: &[u8]) -> Result<Vec<u8>, EspError> {
        self.uid = self.uid.wrapping_add(1);
        let mut msg = Vec::new();
        pb::uint(&mut msg, 1, 1); // Req
        pb::uint(&mut msg, 2, u64::from(id));
        pb::uint(&mut msg, 3, u64::from(self.uid));
        pb::bytes(&mut msg, id, body);
        let mut frame = Vec::with_capacity(msg.len() + 12);
        frame.push(1);
        frame.extend_from_slice(&6u16.to_le_bytes());
        frame.extend_from_slice(b"RPCRsp");
        frame.push(2);
        frame.extend_from_slice(&(msg.len() as u16).to_le_bytes());
        frame.extend_from_slice(&msg);
        self.response = None;
        self.link.send(IF_SERIAL, 0, 0, &frame).await.map_err(|_| FAIL)?;
        let deadline = Instant::now() + RPC_TIMEOUT;
        loop {
            if let Some((rid, resp)) = self.response.take()
                && rid == id + 0x100
            {
                return Ok(resp);
            }
            if Instant::now() > deadline {
                log::warn!("wifi: RPC {id} timed out");
                return Err(TIMEOUT);
            }
            self.pump().await?;
        }
    }

    /// Move whatever is waiting between the C6 and the stack, or wait for
    /// something to move.
    async fn pump(&mut self) -> Result<(), EspError> {
        let mut busy = false;
        loop {
            let mut complete = false;
            match self.link.recv().await.map_err(|_| FAIL)? {
                None => break,
                Some(p) if boot_event(&p).is_some() => return Err(C6_RESTARTED),
                Some(p) if p.if_type == self.data_if => net::receive(p.payload),
                Some(p) if p.if_type == IF_SERIAL => {
                    self.serial.extend_from_slice(p.payload);
                    complete = p.flags & 1 == 0;
                }
                Some(p) => log::debug!("wifi: ignored packet on interface {}", p.if_type),
            }
            busy = true;
            if complete {
                let msg = core::mem::take(&mut self.serial);
                self.on_serial(&msg);
            }
        }

        let (lease, delay) = net::poll();
        match lease {
            Some(net::Lease::Got(ip)) => {
                IP.store(u32::from_be_bytes(ip), Ordering::Relaxed);
                self.events.push_back(LinkEvent::GotIp(ip));
            }
            Some(net::Lease::Lost) => IP.store(0, Ordering::Relaxed),
            Some(net::Lease::Unheard) => return Err(UNHEARD),
            None => {}
        }
        while let Some(frame) = net::transmit() {
            self.link.send(self.data_if, 0, 0, &frame).await.map_err(|_| FAIL)?;
            busy = true;
        }
        if !busy {
            // The stack may have nothing due for hours, but a wait past
            // PUMP_TIMEOUT counts as a stuck link.
            let delay = delay.unwrap_or(IDLE_WAIT).min(IDLE_WAIT);
            select3(self.link.wait(), net::WAKE.wait(), Timer::after(delay)).await;
        }
        Ok(())
    }

    /// A complete serial-interface message: an RPC response or event.
    fn on_serial(&mut self, msg: &[u8]) {
        // TLV: endpoint name, then the protobuf.
        let Some(data) = (|| {
            let (&[1, a, b], rest) = msg.split_first_chunk::<3>()? else { return None };
            let rest = rest.get(usize::from(u16::from_le_bytes([a, b]))..)?;
            let (&[2, a, b], rest) = rest.split_first_chunk::<3>()? else { return None };
            rest.get(..usize::from(u16::from_le_bytes([a, b])))
        })() else {
            log::warn!("wifi: bad serial message ({} bytes)", msg.len());
            return;
        };
        let kind = pb::int_field(data, 1).unwrap_or(0);
        let id = pb::int_field(data, 2).unwrap_or(0) as u32;
        let body = pb::bytes_field(data, id).unwrap_or(&[]);
        match (kind, id) {
            (2, _) => self.response = Some((id, body.to_vec())),
            (3, EVENT_STA_CONNECTED) => {
                log::info!("wifi: associated");
                self.events.push_back(LinkEvent::Connected);
            }
            (3, EVENT_STA_DISCONNECTED) => {
                let reason =
                    pb::bytes_field(body, 2).and_then(|d| pb::int_field(d, 4)).unwrap_or(0) as u32;
                if self.data_if == IF_STA {
                    IP.store(0, Ordering::Relaxed);
                    net::link_down();
                }
                self.events.push_back(LinkEvent::Disconnected { reason });
            }
            (3, EVENT_AP_STA_CONNECTED) => log::info!("wifi: a device joined"),
            (3, EVENT_AP_STA_DISCONNECTED) => log::info!("wifi: a device left"),
            (3, EVENT_NO_ARGS) => log::debug!("wifi: event {}", pb::int_field(body, 2).unwrap_or(-1)),
            (3, EVENT_ESP_INIT) => log::info!("wifi: C6 RPC ready"),
            _ => log::debug!("wifi: message type {kind} id {id} ignored"),
        }
    }
}
