/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The phone services the app uses, through zgui's Android layer. Off
//! Android they report that they are unavailable, so the UI still runs on a
//! desktop for development.

use crate::core::Frame;

/// A frame found by its BLE beacon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub address: String,
    pub rssi: i32,
    pub beacon: frame_beacon::Beacon,
}

impl Found {
    pub fn frame(&self) -> Option<Frame> {
        Frame::from_beacon(self.beacon)
    }
}

/// A file the user picked.
pub struct Picked {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// Keeps a scan or a Wi-Fi binding alive; dropping it stops it.
pub struct Handle(#[cfg(target_os = "android")] #[allow(dead_code)] zgui::app::android::Guard);

#[cfg(target_os = "android")]
mod imp {
    use super::*;
    use std::io::Read;
    use zgui::app::android::{bluetooth, document, permission, system};

    pub fn scan(found: impl Fn(Found) + Send + Sync + 'static, failed: impl Fn(String) + Send + 'static) {
        let found = std::sync::Arc::new(found);
        let asked = permission::request(&[permission::BLUETOOTH_SCAN, permission::BLUETOOTH_CONNECT, permission::FINE_LOCATION], move |granted| {
            if !granted {
                failed("Bluetooth permission was not granted".into());
                return;
            }
            let found = found.clone();
            match bluetooth::scan(move |device| {
                let beacon = device
                    .manufacturer_data(frame_beacon::COMPANY_ID)
                    .and_then(frame_beacon::Beacon::decode);
                if let Some(beacon) = beacon {
                    found(Found { address: device.address, rssi: device.rssi, beacon });
                }
            }) {
                Ok(guard) => super::keep(Handle(guard)),
                Err(e) => failed(e),
            }
        });
        if let Err(e) = asked {
            tracing::warn!("permission request failed: {e}");
        }
    }

    pub fn join_hotspot(report: impl Fn(Result<bool, String>) + Send + Sync + 'static) {
        let report = std::sync::Arc::new(report);
        let on_link = report.clone();
        match system::join_wifi(frame_beacon::HOTSPOT_SSID, frame_beacon::HOTSPOT_PASSWORD, move |link| {
            on_link(Ok(link == system::WifiLink::Available));
        }) {
            Ok(guard) => super::keep_wifi(Handle(guard)),
            Err(e) => report(Err(e)),
        }
    }

    /// A private directory for preview images.
    pub fn cache_dir() -> std::path::PathBuf {
        system::dirs().map(|(_, cache)| cache).unwrap_or_else(|_| std::env::temp_dir())
    }

    /// Kept until the app is uninstalled.
    pub fn data_dir() -> std::path::PathBuf {
        system::dirs().map(|(files, _)| files).unwrap_or_else(|_| std::env::temp_dir())
    }

    /// A VPN carries this app's traffic. A VPN that does not let apps
    /// bypass it (Tailscale, for one) keeps the app off the frame's hotspot.
    pub fn vpn_active() -> bool {
        system::network().ok().flatten().is_some_and(|n| n.vpn)
    }

    pub fn pick(mime: &str, done: impl FnOnce(Result<Vec<Picked>, String>) + Send + 'static) {
        let asked = document::open_many(mime, move |result| {
            done(result.and_then(|docs| {
                docs.unwrap_or_default()
                    .into_iter()
                    .map(|mut d| {
                        let mut bytes = Vec::new();
                        d.file.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
                        Ok(Picked { name: d.name, bytes })
                    })
                    .collect()
            }));
        });
        if let Err(e) = asked {
            tracing::warn!("file picker failed: {e}");
        }
    }
}

#[cfg(not(target_os = "android"))]
mod imp {
    use super::*;

    pub fn scan(_found: impl Fn(Found) + Send + Sync + 'static, failed: impl Fn(String) + Send + 'static) {
        failed("Bluetooth scanning needs the Android app".into());
    }

    pub fn join_hotspot(report: impl Fn(Result<bool, String>) + Send + Sync + 'static) {
        report(Err("joining the hotspot needs the Android app; join it in your network settings".into()));
    }

    pub fn pick(_mime: &str, done: impl FnOnce(Result<Vec<Picked>, String>) + Send + 'static) {
        done(Err("the file picker needs the Android app".into()));
    }

    pub fn vpn_active() -> bool {
        false
    }

    pub fn cache_dir() -> std::path::PathBuf {
        std::env::temp_dir()
    }

    pub fn data_dir() -> std::path::PathBuf {
        std::env::temp_dir()
    }
}

pub use imp::{cache_dir, data_dir, join_hotspot, pick, scan, vpn_active};

static SCAN: std::sync::Mutex<Option<Handle>> = std::sync::Mutex::new(None);
static WIFI: std::sync::Mutex<Option<Handle>> = std::sync::Mutex::new(None);

#[allow(dead_code)]
fn keep(handle: Handle) {
    if let Ok(mut slot) = SCAN.lock() {
        *slot = Some(handle);
    }
}

#[allow(dead_code)]
fn keep_wifi(handle: Handle) {
    if let Ok(mut slot) = WIFI.lock() {
        *slot = Some(handle);
    }
}

/// Stop scanning.
pub fn stop_scan() {
    if let Ok(mut slot) = SCAN.lock() {
        slot.take();
    }
}

/// Leave the frame's hotspot; sockets use the phone's normal network again.
pub fn leave_hotspot() {
    if let Ok(mut slot) = WIFI.lock() {
        slot.take();
    }
}
