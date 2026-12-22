/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Wi-Fi: bring up the C6 link, scan, and join the saved network (set
//! from the app through `POST /wifi`, see `upload.rs`), else the one given
//! at build time through KAMENO_WIFI_SSID / KAMENO_WIFI_PASSWORD; with
//! neither, become an access point the phone joins.


use embassy_executor::Spawner;
use embassy_time::{Duration, Timer};
use log::{info, warn};
use platform::wifi::{AccessPoint, LinkEvent, MAX_APS, Wifi};

use crate::card::Summary;

pub static STATUS: embassy_sync::blocking_mutex::Mutex<
    embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex,
    core::cell::RefCell<Summary>,
> = embassy_sync::blocking_mutex::Mutex::new(core::cell::RefCell::new(Summary::new()));

fn set_status(args: core::fmt::Arguments<'_>) {
    STATUS.lock(|s| s.borrow_mut().set(args));
}

/// Access point the phone joins when no Wi-Fi network is configured; a
/// range home networks rarely use.
pub const AP_ADDRESS: &str = "192.168.4.1";
const AP_IP: [u8; 4] = [192, 168, 4, 1];

/// What the BLE beacon announces (see `frame-beacon`); the controller task
/// advertises it.
pub static BEACON: embassy_sync::blocking_mutex::Mutex<
    embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex,
    core::cell::Cell<frame_beacon::Beacon>,
> = embassy_sync::blocking_mutex::Mutex::new(core::cell::Cell::new(frame_beacon::Beacon {
    hotspot: false,
    ip: [0; 4],
    tcp_port: crate::protocol::TCP_PORT,
    http_port: 80,
}));

fn announce(hotspot: bool, ip: [u8; 4]) {
    BEACON.lock(|b| b.set(frame_beacon::Beacon { hotspot, ip, ..b.get() }));
}
const AP_SSID: &str = "Kameno";
const AP_PASSWORD: &str = "kameno-photos";

/// The network in a saved Wi-Fi item: name length, name, password length,
/// password. An empty name means none (the access point).
pub fn parse_network(item: &[u8]) -> Option<(&str, &str)> {
    let (&ssid_len, rest) = item.split_first()?;
    let (ssid, rest) = rest.split_at_checked(usize::from(ssid_len))?;
    let (&pass_len, rest) = rest.split_first()?;
    let pass = rest.get(..usize::from(pass_len))?;
    let ssid = core::str::from_utf8(ssid).ok().filter(|s| !s.is_empty())?;
    Some((ssid, core::str::from_utf8(pass).ok()?))
}

/// The saved Wi-Fi item for `ssid` and `password` (WPA2: 8-63 characters,
/// or none for an open network), or why not. An empty `ssid` forgets the
/// network.
pub fn network_item<'a>(ssid: &str, password: &str, out: &'a mut [u8; crate::tasks::storage::WIFI_MAX]) -> Result<&'a [u8], &'static str> {
    if ssid.len() > 32 {
        return Err("The network name is over 32 bytes.");
    }
    if !ssid.is_empty() && !(password.is_empty() || (8..=63).contains(&password.len())) {
        return Err("A Wi-Fi password has 8 to 63 characters.");
    }
    let mut len = 0;
    for part in [ssid.as_bytes(), password.as_bytes()] {
        let slot = out.get_mut(len..len + 1 + part.len()).ok_or("too long")?;
        slot[0] = part.len() as u8;
        slot[1..].copy_from_slice(part);
        len += 1 + part.len();
    }
    Ok(&out[..len])
}

/// Stored as [1] when the network could not be joined: the next boot is
/// the access point.
const FALLBACK_KEY: u16 = 0xF1F2;
/// How long a join may take before the frame falls back.
const JOIN_TIMEOUT: Duration = Duration::from_secs(45);
/// How long the fallback access point waits for someone before trying the
/// network again.
const RETRY_AFTER: Duration = Duration::from_secs(10 * 60);

pub fn spawn(spawner: Spawner) {
    crate::task_stats::spawn(spawner, "wifi", wifi_task().unwrap());
}

#[embassy_executor::task]
async fn wifi_task() {
    // SAFETY: the future holds only Send driver handles and plain data.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    set_status(format_args!("Wi-Fi: starting C6 link..."));
    let start = platform::now_us();
    let mut wifi = match Wifi::init().await {
        Ok(w) => w,
        Err(e) => {
            warn!("Wi-Fi init failed: {:?}", e);
            set_status(format_args!("Wi-Fi: C6 link failed ({})", e.0));
            return;
        }
    };
    info!("Wi-Fi: C6 link up in {} ms", platform::now_us().wrapping_sub(start) / 1000);

    // SAFETY: awaited directly inside an Embassy task.
    let spawner = unsafe { embassy_executor::Spawner::for_current_executor() }.await;
    let mut saved = [0u8; crate::tasks::storage::WIFI_MAX];
    let network = match crate::tasks::storage::load_blob(crate::tasks::storage::WIFI_KEY, &mut saved).await {
        Some(len) => parse_network(saved.get(..len).unwrap_or(&[])),
        None => option_env!("KAMENO_WIFI_SSID").zip(option_env!("KAMENO_WIFI_PASSWORD")),
    };
    // The last boot could not join the network: be the access point once.
    let mut flag = [0u8; crate::tasks::storage::WIFI_MAX];
    let fell_back = crate::tasks::storage::load_blob(FALLBACK_KEY, &mut flag).await == Some(1) && flag[0] == 1;
    if fell_back {
        let _ = crate::tasks::storage::store_blob(FALLBACK_KEY, &[0]).await;
        warn!("Wi-Fi: could not join the network last time; access point until someone uses it");
    }
    let network = network.filter(|_| !fell_back);
    let Some((ssid, pass)) = network else {
        // No network configured: become an access point the phone joins.
        match wifi.start_access_point(AP_SSID, AP_PASSWORD, AP_ADDRESS).await {
            Ok(()) => {
                info!("Wi-Fi: access point {} (password {}), upload page http://{}", AP_SSID, AP_PASSWORD, AP_ADDRESS);
                set_status(format_args!("Join Wi-Fi \"{}\" ({}) and open http://{}", AP_SSID, AP_PASSWORD, AP_ADDRESS));
                crate::task_stats::spawn(spawner, "upload_ap", upload_task(true).unwrap());
                crate::start_tcp_protocol(spawner);
                announce(true, AP_IP);
            }
            Err(e) => {
                warn!("Wi-Fi: access point failed: {:?}", e);
                set_status(format_args!("Wi-Fi: access point failed ({})", e.0));
                crate::controller::bluetooth().await;
                return;
            }
        }
        crate::task_stats::spawn(spawner, "controller_task", controller_task().unwrap());
        // Move frames for the access point. After a failed join, try the
        // network again if nobody came (the router may have been starting).
        let retry = embassy_time::Instant::now() + RETRY_AFTER;
        loop {
            if fell_back && embassy_time::Instant::now() >= retry && !crate::upload::USED.load(core::sync::atomic::Ordering::Relaxed) {
                info!("Wi-Fi: nobody joined; restarting to try the network again");
                platform::restart();
            }
            let _ = embassy_time::with_timeout(Duration::from_secs(5), wifi.next_event()).await;
        }
    };
    let mut aps = [AccessPoint::EMPTY; MAX_APS];
    match wifi.scan(&mut aps).await {
        Ok(n) => {
            info!("Wi-Fi: {} networks", n);
            for ap in aps.iter().take(n) {
                info!("Wi-Fi:   {:>4} dBm ch {:>2} {}", ap.rssi, ap.channel, ap.ssid());
            }
            let best = aps.iter().take(n).max_by_key(|a| a.rssi);
            set_status(format_args!(
                "Wi-Fi: {} networks, strongest \"{}\" {} dBm",
                n,
                best.map_or("", |a| a.ssid()),
                best.map_or(0, |a| a.rssi)
            ));
        }
        Err(e) => {
            warn!("Wi-Fi scan failed: {:?}", e);
            set_status(format_args!("Wi-Fi: scan failed ({})", e.0));
            return;
        }
    }

    if wifi.connect(ssid, pass).is_err() {
        return;
    }
    // Bluetooth controllers alongside the station.
    crate::task_stats::spawn(spawner, "controller_task", controller_task().unwrap());
    let mut tcp_started = false;
    let give_up = embassy_time::Instant::now() + JOIN_TIMEOUT;
    loop {
        let event = if tcp_started {
            wifi.next_event().await
        } else {
            match embassy_time::with_deadline(give_up, wifi.next_event()).await {
                Ok(event) => event,
                Err(_) => {
                    // Wrong password, or the network is gone: restart as the
                    // access point, so the app can set another.
                    warn!("Wi-Fi: no address from {} in {} s; restarting as the access point", ssid, JOIN_TIMEOUT.as_secs());
                    let _ = crate::tasks::storage::store_blob(FALLBACK_KEY, &[1]).await;
                    platform::restart();
                }
            }
        };
        match event {
            LinkEvent::GotIp(ip) => {
                info!("Wi-Fi: connected to {} as {}.{}.{}.{}", ssid, ip[0], ip[1], ip[2], ip[3]);
                announce(false, ip);
                set_status(format_args!(
                    "Wi-Fi: {} {}.{}.{}.{}  protocol on TCP port {}",
                    ssid,
                    ip[0],
                    ip[1],
                    ip[2],
                    ip[3],
                    crate::protocol::TCP_PORT
                ));
                if !tcp_started {
                    crate::start_tcp_protocol(spawner);
                    crate::task_stats::spawn(spawner, "upload_wifi", upload_task(false).unwrap());
                    crate::task_stats::spawn(spawner, "clock", crate::clock::keep_set().unwrap());
                    crate::task_stats::spawn(spawner, "weather", crate::weather::keep().unwrap());
                    tcp_started = true;
                }
            }
            LinkEvent::Disconnected { reason } => {
                warn!("Wi-Fi: disconnected ({}), retrying", reason);
                announce(false, [0; 4]);
                Timer::after(Duration::from_secs(3)).await;
                let _ = wifi.connect(ssid, pass);
            }
            LinkEvent::Connected => {}
        }
    }
}

#[embassy_executor::task]
async fn controller_task() {
    // SAFETY: the future holds only Send data.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    crate::controller::bluetooth().await;
}

#[embassy_executor::task]
async fn upload_task(captive: bool) {
    // SAFETY: the future holds only Send data.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    crate::upload::run(captive).await;
}
