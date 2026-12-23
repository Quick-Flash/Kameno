/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The phone services the app uses, through zgui's Android layer. Off
//! Android they report that they are unavailable, so the UI still runs on a
//! desktop for development.

/// A file the user picked.
pub struct Picked {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// Keeps a Wi-Fi binding alive; dropping it stops it.
pub struct Handle(#[cfg(target_os = "android")] #[allow(dead_code)] zgui::app::android::Guard);

#[cfg(target_os = "android")]
mod imp {
    use super::*;
    use std::io::Read;
    use zgui::app::android::{document, intent, system};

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

    fn read(mut d: document::Document) -> Result<Picked, String> {
        let mut bytes = Vec::new();
        d.file.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        Ok(Picked { name: d.name, bytes })
    }

    /// Pictures shared to this app, also those that started it.
    pub fn on_shared(got: impl Fn(Result<Vec<Picked>, String>) + Send + Sync + 'static) {
        let got = std::sync::Arc::new(got);
        intent::on_intent(move |intent| {
            if intent.streams.is_empty() {
                return;
            }
            let got = got.clone();
            std::thread::spawn(move || got(intent.streams.iter().map(|uri| read(document::shared(uri)?)).collect()));
        });
    }

    pub fn pick(mime: &str, done: impl FnOnce(Result<Vec<Picked>, String>) + Send + 'static) {
        let asked = document::open_many(mime, move |result| {
            done(result.and_then(|docs| docs.unwrap_or_default().into_iter().map(read).collect()));
        });
        if let Err(e) = asked {
            tracing::warn!("file picker failed: {e}");
        }
    }
}

#[cfg(not(target_os = "android"))]
mod imp {
    use super::*;

    pub fn join_hotspot(report: impl Fn(Result<bool, String>) + Send + Sync + 'static) {
        report(Err("joining the hotspot needs the Android app; join it in your network settings".into()));
    }

    pub fn pick(_mime: &str, done: impl FnOnce(Result<Vec<Picked>, String>) + Send + 'static) {
        done(Err("the file picker needs the Android app".into()));
    }

    pub fn on_shared(_got: impl Fn(Result<Vec<Picked>, String>) + Send + Sync + 'static) {}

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

pub use imp::{cache_dir, data_dir, join_hotspot, on_shared, pick, vpn_active};

static WIFI: std::sync::Mutex<Option<Handle>> = std::sync::Mutex::new(None);

#[allow(dead_code)]
fn keep_wifi(handle: Handle) {
    if let Ok(mut slot) = WIFI.lock() {
        *slot = Some(handle);
    }
}

/// Leave the frame's hotspot; sockets use the phone's normal network again.
pub fn leave_hotspot() {
    if let Ok(mut slot) = WIFI.lock() {
        slot.take();
    }
}
