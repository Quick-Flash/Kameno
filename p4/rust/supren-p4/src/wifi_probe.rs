/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Phase 0 Wi-Fi gate: bring up the C6 link, scan, and (if credentials were
//! given at build time through SUPREN_WIFI_SSID / SUPREN_WIFI_PASSWORD)
//! connect and report the address.


use embassy_executor::Spawner;
use embassy_time::{Duration, Timer};
use log::{info, warn};
use platform::wifi::{AccessPoint, LinkEvent, MAX_APS, Wifi};

use crate::sd_probe::Summary;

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

pub fn spawn(spawner: Spawner) {
    crate::task_stats::spawn(spawner, "wifi_probe", wifi_probe().unwrap());
}

#[embassy_executor::task]
async fn wifi_probe() {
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
    let (Some(ssid), Some(pass)) = (option_env!("SUPREN_WIFI_SSID"), option_env!("SUPREN_WIFI_PASSWORD")) else {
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
                crate::controller::run().await;
                return;
            }
        }
        crate::task_stats::spawn(spawner, "controller_task", controller_task().unwrap());
        // Move frames for the access point.
        loop {
            let _ = wifi.next_event().await;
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
    loop {
        match wifi.next_event().await {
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
    crate::controller::run().await;
}

#[embassy_executor::task]
async fn upload_task(captive: bool) {
    // SAFETY: the future holds only Send data.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    crate::upload::run(captive).await;
}
