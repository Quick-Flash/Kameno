/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! What the app needs of the phone (through zgui's Android layer) or the
//! computer it runs on.

/// A file the user picked.
pub struct Picked {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// A video the user picked, not read yet: they are large.
pub struct PickedVideo {
    pub name: String,
    pub source: crate::core::video::Source,
}

/// What another app shared to this one.
pub enum Shared {
    Files(Vec<Picked>),
    /// A link, or text.
    Text(String),
}

/// Keeps a Wi-Fi binding alive; dropping it stops it.
pub struct Handle(#[cfg(target_os = "android")] #[allow(dead_code)] zgui::app::android::Guard);

#[cfg(target_os = "android")]
mod imp {
    use super::*;
    use std::io::Read;
    use zgui::app::android::{document, intent, media, system};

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

    pub fn open_url(url: &str) {
        zgui::app::android::open_url(url);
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

    /// What is shared to this app, also what started it.
    pub fn on_shared(got: impl Fn(Result<Shared, String>) + Send + Sync + 'static) {
        let got = std::sync::Arc::new(got);
        intent::on_intent(move |intent| {
            if intent.streams.is_empty() {
                if let Some(text) = intent.text {
                    got(Ok(Shared::Text(text)));
                }
                return;
            }
            let got = got.clone();
            std::thread::spawn(move || {
                let files: Result<_, _> = intent.streams.iter().map(|uri| read(document::shared(uri)?)).collect();
                got(files.map(Shared::Files));
            });
        });
    }

    pub fn pick_videos(done: impl FnOnce(Vec<PickedVideo>) + Send + 'static) -> Result<(), String> {
        document::open_many("video/*", move |result| match result {
            Ok(docs) => done(docs.unwrap_or_default().into_iter().map(|d| PickedVideo { name: d.name, source: d.file }).collect()),
            Err(e) => tracing::warn!("file picker failed: {e}"),
        })
    }

    /// A photo from the phone's camera; none when it is closed without one.
    pub fn take_photo(done: impl FnOnce(Result<Vec<Picked>, String>) + Send + 'static) {
        let asked = media::capture_photo(move |taken| {
            done(taken.and_then(|path| {
                let Some(path) = path else { return Ok(Vec::new()) };
                let bytes = std::fs::read(&path).map_err(|e| e.to_string());
                let _ = std::fs::remove_file(path);
                Ok(vec![Picked { name: "Photo.jpg".into(), bytes: bytes? }])
            }));
        });
        if let Err(e) = asked {
            tracing::warn!("camera failed: {e}");
        }
    }

    pub fn pick_files(mime: &str, done: impl FnOnce(Result<Vec<(String, std::fs::File)>, String>) + Send + 'static) {
        let asked = document::open_many(mime, move |result| {
            done(result.map(|docs| docs.unwrap_or_default().into_iter().map(|d| (d.name, d.file)).collect()));
        });
        if let Err(e) = asked {
            tracing::warn!("file picker failed: {e}");
        }
    }
}

#[cfg(not(target_os = "android"))]
mod imp {
    use super::*;
    use std::path::PathBuf;

    /// The user joins the hotspot, in the computer's network settings: here
    /// only see whether they have.
    pub fn join_hotspot(report: impl Fn(Result<bool, String>) + Send + Sync + 'static) {
        std::thread::spawn(move || {
            let address = crate::core::Frame::hotspot().protocol();
            report(match std::net::TcpStream::connect_timeout(&address, std::time::Duration::from_secs(4)) {
                Ok(_) => Ok(true),
                Err(_) => Err(format!(
                    "Join the Wi-Fi network \"{}\" (password {}) in this computer's network settings, then press \"Set up frame\" again.",
                    frame_beacon::HOTSPOT_SSID,
                    frame_beacon::HOTSPOT_PASSWORD
                )),
            });
        });
    }

    pub fn pick_files(mime: &str, done: impl FnOnce(Result<Vec<(String, std::fs::File)>, String>) + Send + 'static) {
        let dialog = match mime {
            "image/*" => rfd::AsyncFileDialog::new().add_filter("Pictures", &["jpg", "jpeg", "png", "webp", "gif"]),
            "audio/mpeg" => rfd::AsyncFileDialog::new().add_filter("MP3 songs", &["mp3"]),
            "text/plain" => rfd::AsyncFileDialog::new().add_filter("Recipes", &["txt", "md"]),
            _ => rfd::AsyncFileDialog::new(),
        };
        let chosen = dialog.pick_files();
        std::thread::spawn(move || {
            let files = pollster::block_on(chosen).unwrap_or_default();
            done(files.iter().map(|file| {
                let source = std::fs::File::open(file.path()).map_err(|e| format!("{}: {e}", file.file_name()))?;
                Ok((file.file_name(), source))
            }).collect());
        });
    }

    pub fn pick_videos(done: impl FnOnce(Vec<PickedVideo>) + Send + 'static) -> Result<(), String> {
        let chosen = rfd::AsyncFileDialog::new().add_filter("Videos", &["mp4", "m4v", "mov", "mkv", "webm", "avi", "3gp"]).pick_files();
        std::thread::spawn(move || {
            let files = pollster::block_on(chosen).unwrap_or_default();
            done(files.iter().map(|file| PickedVideo { name: file.file_name(), source: file.path().to_path_buf() }).collect());
        });
        Ok(())
    }

    /// `kameno` in the first of the folders `variables` name, or in the home
    /// folder's `fallback`; made if missing.
    fn folder(variables: &[&str], fallback: &str) -> PathBuf {
        let base = variables
            .iter()
            .filter_map(|name| std::env::var_os(name).map(PathBuf::from))
            .find(|path| path.is_absolute())
            .or_else(|| std::env::home_dir().map(|home| home.join(fallback)))
            .unwrap_or_else(std::env::temp_dir);
        let path = base.join("kameno");
        let _ = std::fs::create_dir_all(&path);
        path
    }

    pub fn on_shared(_got: impl Fn(Result<Shared, String>) + Send + Sync + 'static) {}

    /// Not offered: [`super::CAMERA`].
    pub fn take_photo(_done: impl FnOnce(Result<Vec<Picked>, String>) + Send + 'static) {}

    /// In the browser.
    pub fn open_url(url: &str) {
        match std::process::Command::new("xdg-open").arg(url).spawn() {
            Ok(mut opener) => {
                std::thread::spawn(move || opener.wait());
            }
            Err(e) => tracing::warn!("xdg-open failed: {e}"),
        }
    }

    pub fn vpn_active() -> bool {
        false
    }

    pub fn cache_dir() -> PathBuf {
        folder(&["XDG_CACHE_HOME", "LOCALAPPDATA"], ".cache")
    }

    pub fn data_dir() -> PathBuf {
        folder(&["XDG_DATA_HOME", "APPDATA"], ".local/share")
    }
}

/// What the user holds or sits at.
pub const DEVICE: &str = if cfg!(target_os = "android") { "phone" } else { "computer" };

/// Whether [`take_photo`] works here.
pub const CAMERA: bool = cfg!(target_os = "android");

pub fn pick(mime: &str, done: impl FnOnce(Result<Vec<Picked>, String>) + Send + 'static) {
    use std::io::Read;
    pick_files(mime, move |files| {
        done(files.and_then(|files| files.into_iter().map(|(name, mut file)| {
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).map_err(|e| format!("{name}: {e}"))?;
            Ok(Picked { name, bytes })
        }).collect()));
    });
}

pub use imp::{cache_dir, data_dir, join_hotspot, on_shared, open_url, pick_files, pick_videos, take_photo, vpn_active};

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
