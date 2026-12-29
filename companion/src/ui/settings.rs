/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Settings: updates, screen and sound, the slideshow, clock and weather,
//! the frame's Wi-Fi and name, and everything else under Advanced. Also the
//! first setup, which gives a new frame its Wi-Fi and a name.

use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use zgui::prelude::*;
use zgui_ui::prelude::*;

use super::home::{SettingSliderProps, frame_name};
use super::look::LookChoiceProps;
use super::parts::*;
use super::{Over, State, icons, in_background, platform, use_frame};
use crate::core::link::{Link, Settings};
use crate::core::{Frame, find, firmware, http, update};
use kameno_settings_model::Entry;

/// The time zones the frame knows, in the order of its setting.
const ZONES: [&str; 8] = ["Hawaii", "Alaska", "Pacific", "Arizona", "Mountain", "Central", "Eastern", "UTC"];

/// What Kameno does, as a video.
pub const TOUR: &str = "https://youtu.be/0_JGtj_T5jg";

/// The settings that have a place of their own above Advanced.
const PLACED: [&str; 13] = [
    "backlight", "volume", "slide_seconds", "start_in_photos", "photo_shuffle", "video_sound", "clock_on_photos", "weather_on_photos",
    "weather_place", "clock_zone", "frame_name", "music_playlist", "photo_album",
];

fn entry(s: State, setting: &str) -> Option<Entry> {
    s.settings.with(|st| st.as_ref()?.entries.iter().find(|e| e.name == setting).cloned())
}

/// Setting `setting` as text, once loaded and if the frame has it.
pub fn value(s: State, setting: &str) -> Option<String> {
    s.settings.with(|st| formatted(st.as_ref()?, setting))
}

fn formatted(st: &Settings, setting: &str) -> Option<String> {
    let e = st.entries.iter().find(|e| e.name == setting)?;
    Some(e.format(st.values.get(&e.id)?))
}

/// Load the frame's settings in the background.
pub fn load(s: State) {
    let Some(frame) = s.frame.get_untracked() else { return };
    in_background(
        move || Link::connect(frame.protocol()).and_then(|mut link| link.settings()),
        move |result| match result {
            Ok(settings) => s.settings.set(Some(settings)),
            Err(e) => s.status.set(e),
        },
    );
}

/// Give `setting` its new value: shown at once, then sent.
pub fn save(s: State, setting: &str, text: String) {
    let (Some(frame), Some(e)) = (s.frame.get_untracked(), entry(s, setting)) else { return };
    let Some(bytes) = e.parse(text.trim()) else {
        return s.status.set(format!("{}: {}", e.label(), e.hint().unwrap_or_else(|| "not accepted".into())));
    };
    s.settings.update(|st| {
        if let Some(st) = st {
            st.values.insert(e.id, bytes.clone());
        }
    });
    in_background(
        move || Link::connect(frame.protocol()).and_then(|mut link| link.set(e.id, &bytes)),
        move |result| if let Err(e) = result {
            s.status.set(e);
            load(s);
        },
    );
}

/// Download the newest build (or find it in the cache) while the phone
/// still has internet.
pub fn check_for_update(s: State) {
    s.checking.set(true);
    in_background(
        || update::newest(&platform::cache_dir()),
        move |(build, app)| {
            s.checking.set(false);
            if let Ok(build) = build {
                s.newest.set(Some(Arc::new(build)));
            }
            if app.is_some() {
                s.newest_app.set(app);
            }
        },
    );
}

/// Whether the app itself is older than the newest published one.
fn app_is_old(s: State) -> bool {
    matches!((update::app_build(), s.newest_app.get()), (Some(own), Some(newest)) if own < newest.number)
}

/// Download the newest app and open the phone's installer with it.
#[cfg(target_os = "android")]
fn update_app(s: State) {
    use super::installer;
    let Some(app) = s.newest_app.get_untracked() else { return };
    s.sending.set(true);
    s.progress.set(Some(0.0));
    s.status.set("Downloading the app...".into());
    let ui = ui();
    std::thread::spawn(move || {
        let mut shown = 0.0;
        let progress_ui = ui.clone();
        let result = installer::file()
            .and_then(|file| {
                update::download_app(&app, &file, move |part| {
                    if part >= shown + 0.02 {
                        shown = part;
                        progress_ui.post(move || s.progress.set(Some(part)));
                    }
                })
            })
            .and_then(|()| installer::open());
        ui.post(move || {
            s.sending.set(false);
            s.progress.set(None);
            s.status.set(match result {
                Ok(true) => "Confirm the update, then open Kameno again.".into(),
                Ok(false) => "Allow Kameno to install its updates, then tap Update again.".into(),
                Err(e) => e,
            });
        });
    });
}

#[cfg(not(target_os = "android"))]
fn update_app(_s: State) {
    platform::open_url(update::APP_PAGE);
}

/// Whether an update waits, for the frame or the app.
pub fn update_ready(s: State) -> bool {
    waiting(s).is_some() || app_is_old(s)
}

/// A build's number and how it compares with the newest published.
fn build_state(s: State, own: Option<u32>, newest: Option<u32>) -> String {
    let own_text = own.filter(|b| *b != 0).map_or_else(|| "Built by hand".to_string(), |b| format!("Build {b}"));
    match newest {
        _ if s.checking.get() => format!("{own_text}. Checking..."),
        None => format!("{own_text}. Could not check for a newer one"),
        Some(newest) if own.is_some_and(|b| b < newest) => format!("{own_text}. Build {newest} is ready"),
        Some(_) => format!("{own_text}. Up to date"),
    }
}

/// The frame's build and the app's, always in the same place, each with a
/// button when there is a newer one.
#[component]
fn Updates() -> impl IntoView {
    let s = State::current();
    let busy = Signal::derive_local(move || s.sending.get());
    let frame = move || match (s.frame.get(), s.frame_build.get()) {
        (Some(_), Some(build)) => build_state(s, Some(build), s.newest.get().map(|n| n.number)),
        _ => "Not connected".to_string(),
    };
    view! {
        text(class = "h2") {"Updates"}
        column(class = "card list") {
            row(class = "item") {
                column(class = "words") {
                    text(class = "strong") {"Frame"}
                    text(class = "dim") {{frame}}
                }
                if move || waiting(s).is_some() {
                    Tap(class = "install", disabled = busy, on:click = move |_| install(s)) { text {"Update"} }
                }
            }
            row(class = "item") {
                column(class = "words") {
                    text(class = "strong") {"This app"}
                    text(class = "dim") {{move || build_state(s, update::app_build(), s.newest_app.get().map(|n| n.number))}}
                }
                if move || app_is_old(s) {
                    Tap(class = "install", disabled = busy, on:click = move |_| update_app(s)) { text {"Update"} }
                }
            }
            MoreRow(name = "Check again", text = Signal::stored_local(String::new()), on:click = move |_| check_for_update(s))
            MoreRow(name = "Download page", text = Signal::stored_local(String::from("Install the app by hand")), on:click = move |_| platform::open_url(update::APP_PAGE))
        }
        if move || waiting(s).is_some() {
            text(class = "dim") {"The frame restarts to update, about a minute."}
        }
    }
}

/// A newer build than the frame's, to install.
fn waiting(s: State) -> Option<u32> {
    let newest = s.newest.get()?.number;
    // A local build reports 0, so any published build replaces it.
    (s.frame.get().is_some() && s.frame_build.get()? < newest).then_some(newest)
}

/// Send the newest build, then wait for the frame to come back on it.
fn install(s: State) {
    let (Some(frame), Some(build)) = (s.frame.get_untracked(), s.newest.get_untracked()) else { return };
    s.sending.set(true);
    s.status.set(format!("Sending build {}...", build.number));
    let ui = ui();
    std::thread::spawn(move || {
        let result = upload_firmware(s, frame, "kameno-update.bin", &build.bytes).and_then(|()| {
            ui.post(move || {
                s.progress.set(None);
                s.status.set("Installing. The frame restarts...".into());
            });
            wait_for_build(frame, build.number)
        });
        ui.post(move || {
            s.sending.set(false);
            s.progress.set(None);
            s.status.set(match result {
                Ok(()) => {
                    s.frame_build.set(Some(build.number));
                    format!("The frame runs build {}.", build.number)
                }
                Err(e) => e,
            });
        });
    });
}

/// Upload a signed build, showing progress; call on a worker thread.
fn upload_firmware(s: State, frame: Frame, name: &str, bytes: &[u8]) -> Result<(), String> {
    let ui = ui();
    let total = bytes.len().max(1) as f64;
    let mut shown = 0.0;
    let reply = http::upload(frame.http(), "", name, bytes, move |done| {
        let part = done as f64 / total;
        if part >= shown + 0.02 || part >= 1.0 {
            shown = part;
            ui.post(move || s.progress.set(Some(part)));
        }
    })?;
    if reply.ok() { Ok(()) } else { Err(reply.body) }
}

/// Install a signed build file the user picked (a build not on Pages).
fn install_file(s: State) {
    let Some(frame) = s.frame.get_untracked() else { return };
    let ui = ui();
    platform::pick("*/*", move |picked| {
        ui.post(move || {
            let file = match picked {
                Err(e) => return s.status.set(e),
                Ok(files) => match files.into_iter().next() {
                    Some(file) => file,
                    None => return,
                },
            };
            let info = match firmware::check(&file.bytes) {
                Ok(info) => info,
                Err(e) => return s.status.set(format!("{}: {e}", file.name)),
            };
            s.sending.set(true);
            s.status.set(format!("Sending {}...", file.name));
            in_background(
                move || upload_firmware(s, frame, info.send_as(), &file.bytes),
                move |result| {
                    s.sending.set(false);
                    s.progress.set(None);
                    s.status.set(match result {
                        Ok(()) if info.radio => "Updating the radio. Wi-Fi drops for about a minute; keep the frame on for three.".into(),
                        Ok(()) => "Installing. The frame restarts, and the app connects again by itself.".into(),
                        Err(e) => e,
                    });
                },
            );
        });
    });
}

/// Ask the frame its build until it reports `number` (install and restart
/// take well under a minute).
fn wait_for_build(frame: Frame, number: u32) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(120);
    // Give it time to go down first, so the old build doesn't answer.
    std::thread::sleep(Duration::from_secs(10));
    while Instant::now() < deadline {
        if let Ok(hello) = Link::connect(frame.protocol()).and_then(|mut link| link.hello())
            && hello.fw_version == number
        {
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs(3));
    }
    Err("The frame took the build but has not come back yet.".into())
}

/// Have the frame join `ssid`, and wait until it did, or tell why not.
/// Call on a worker thread.
fn join_network(frame: Frame, ssid: &str, password: &str) -> Result<(), String> {
    let reply = http::set_wifi(frame.http(), ssid, password)?;
    if !reply.ok() {
        return Err(reply.body);
    }
    // From another network, or with older firmware, it restarts to join.
    if !frame.hotspot || ssid.is_empty() {
        return Ok(());
    }
    let mut missed = 0;
    for _ in 0..60 {
        std::thread::sleep(Duration::from_millis(700));
        match http::wifi(frame.http()) {
            Ok(around) => {
                missed = 0;
                match around.joining {
                    http::Joining::Waiting => {}
                    http::Joining::Joined => return Ok(()),
                    http::Joining::Failed(why) => return Err(why),
                }
            }
            // Its own network ends when it has joined.
            Err(_) => {
                missed += 1;
                if missed == 3 {
                    return Ok(());
                }
            }
        }
    }
    Err("The frame is still trying. Look at its Wi-Fi screen.".into())
}

/// The frame joins `ssid`: back to the phone's own network, and find it
/// there.
fn find_after_joining(s: State, ssid: &str) {
    platform::leave_hotspot();
    s.on_hotspot.set(false);
    s.online.set(false);
    s.frame.set(None);
    s.found.set(Vec::new());
    s.joined.set(Some(ssid.to_string()));
}

/// Choose the Wi-Fi network the frame joins, from those it sees.
#[component]
fn WifiList() -> impl IntoView {
    let s = State::current();
    let ssid = RwSignal::new_local(String::new());
    let password = RwSignal::new_local(String::new());
    let networks = RwSignal::new(Vec::<(String, bool)>::new());
    // The network being set up; an empty name is typed.
    let chosen = RwSignal::new_local(None::<(String, bool)>);
    let busy = RwSignal::new(false);
    let status = RwSignal::new(String::new());
    if let Some(frame) = s.frame.get_untracked() {
        in_background(
            move || http::wifi(frame.http()),
            move |around| networks.set(around.map(|a| a.networks).unwrap_or_default()),
        );
    }
    let choose = move |network: (String, bool)| {
        ssid.set(network.0.clone());
        password.set(String::new());
        status.set(String::new());
        chosen.set(Some(network));
    };
    let join = move |_: &mut EventCx<'_, events::Click>| {
        let (name, secret) = (ssid.get_untracked(), password.get_untracked());
        let Some(frame) = s.frame.get_untracked() else { return };
        if name.is_empty() {
            return status.set("Type the network's name.".into());
        }
        busy.set(true);
        s.sending.set(true);
        status.set(format!("The frame joins {name}..."));
        let to = name.clone();
        in_background(
            move || join_network(frame, &to, &secret),
            move |result| {
                busy.set(false);
                s.sending.set(false);
                match result {
                    Ok(()) => find_after_joining(s, &name),
                    Err(e) => status.set(e),
                }
            },
        );
    };
    let waiting = Signal::derive_local(move || busy.get());
    view! {
        if move || chosen.get().is_none() {
            column(class = "card list") {
                for network in move || networks.get(), key = |network: &(String, bool)| network.0.clone() {
                    Tap(class = "item", on:click = { let network = network.clone(); move |_| choose(network.clone()) }) {
                        Icon(d = icons::WIFI, size = 22)
                        text(class = "strong grow") {{network.0.clone()}}
                        text(class = "dim") {{if network.1 { "" } else { "open" }}}
                        Icon(d = icons::NEXT, size = 18)
                    }
                }
                Tap(class = "item", on:click = move |_| choose((String::new(), true))) {
                    text(class = "strong grow") {"Another network"}
                    Icon(d = icons::NEXT, size = 18)
                }
            }
        } else {
            column(class = "card pair") {
                text(class = "strong") {{move || chosen.get().map(|(name, _)| if name.is_empty() { "Another network".into() } else { name }).unwrap_or_default()}}
                if move || chosen.get().is_some_and(|(name, _)| name.is_empty()) {
                    Input(value = ssid, label = "Network name", placeholder = "Network name", class = "input")
                }
                if move || chosen.get().is_some_and(|(_, lock)| lock) {
                    Input(value = password, label = "Password", placeholder = "Password", class = "input")
                }
                row(class = "row two") {
                    Tap(class = "quiet", disabled = waiting, on:click = move |_| chosen.set(None)) { text {"Back"} }
                    Tap(class = "main", disabled = waiting, on:click = join) { text {"Join"} }
                }
            }
        }
        if move || !status.get().is_empty() {
            text(class = "hint") {{move || status.get()}}
        }
    }
}

/// A setting that is on or off, if the frame has it.
#[component]
fn SwitchRow(setting: &'static str, name: &'static str, #[prop(optional)] about: &'static str) -> impl IntoView {
    let s = State::current();
    let on = Signal::derive_local(move || value(s, setting).is_some_and(|v| v != "0"));
    let flip = move |want: bool| save(s, setting, if want { "1" } else { "0" }.into());
    view! {
        if move || value(s, setting).is_some() {
            row(class = "item") {
                column(class = "grow") {
                    text(class = "strong") {{name}}
                    if move || !about.is_empty() {
                        text(class = "dim") {{about}}
                    }
                }
                Switch(checked = Binding::controlled(on, flip))
            }
        }
    }
}

/// A row that opens something, with its value.
#[component]
fn MoreRow(name: &'static str, #[prop(into)] text: Signal<String, LocalStorage>, #[prop(attrs)] attrs: Attrs) -> impl IntoView {
    view! {
        Tap(class = "item", {..attrs}) {
            text(class = "strong grow") {{name}}
            text(class = "dim") {{move || text.get()}}
            Icon(d = icons::NEXT, size = 18)
        }
    }
}

/// Any other setting: its value, and a field to change it.
#[component]
fn PlainRow(id: u16) -> impl IntoView {
    let s = State::current();
    let draft = RwSignal::new_local(String::new());
    let entry = move || s.settings.with(|st| st.as_ref().and_then(|st| st.entries.iter().find(|e| e.id == id).cloned()));
    let shown = move || s.settings.with(|st| st.as_ref().and_then(|st| Some(entry()?.format(st.values.get(&id)?)))).unwrap_or_default();
    let set = move |_: &mut EventCx<'_, events::Click>| {
        if let Some(e) = entry() {
            save(s, &e.name, draft.get_untracked());
            draft.set(String::new());
        }
    };
    view! {
        column(class = "plainrow") {
            row(class = "row") {
                text(class = "strong grow") {{move || entry().map(|e| e.label()).unwrap_or_default()}}
                text(class = "dim") {{shown}}
            }
            if move || entry().is_some_and(|e| !e.readonly()) {
                row(class = "row") {
                    Input(value = draft, label = "New value", placeholder = entry().and_then(|e| e.hint()).unwrap_or_default(), class = "input grow")
                    Tap(class = "quiet", on:click = set) { text {"Set"} }
                }
            }
        }
    }
}

/// Another frame on the Wi-Fi.
#[component]
fn FoundRow(ip: Ipv4Addr) -> impl IntoView {
    let s = State::current();
    let title = RwSignal::new(String::from("Kameno"));
    in_background(
        move || {
            let st = Link::connect(Frame::at(ip).protocol()).ok()?.settings().ok()?;
            formatted(&st, "frame_name")
        },
        move |name| {
            if let Some(name) = name.filter(|n| !n.is_empty()) {
                let _ = title.try_set(name);
            }
        },
    );
    view! {
        Tap(class = "item", on:click = move |_| { s.over.set(Over::Nothing); use_frame(s, Frame::at(ip)) }) {
            Icon(d = icons::PHOTO, size = 22)
            column(class = "grow") {
                text(class = "strong") {{move || title.get()}}
                text(class = "dim") {{ip.to_string()}}
            }
            Icon(d = icons::NEXT, size = 18)
        }
    }
}

/// The frames found that are not in use.
fn others(s: State) -> Vec<Ipv4Addr> {
    let used = s.frame.get().filter(|_| s.online.get()).map(|f| f.ip);
    s.found.get().into_iter().filter(|&ip| Some(ip) != used).collect()
}

#[component]
pub fn FrameChoices() -> impl IntoView {
    let s = State::current();
    view! {
        if move || !others(s).is_empty() {
            text(class = "h2") {{move || if s.online.get() { "Switch frame" } else { "Choose a frame" }}}
            column(class = "card list") {
                for ip in move || others(s), key = |ip: &Ipv4Addr| *ip { FoundRow(ip = ip) }
            }
        }
    }
}

pub fn rename_frame(s: State) {
    name(s, "Rename frame", "Living room", move |n| save(s, "frame_name", n));
    s.typed.set(value(s, "frame_name").unwrap_or_default());
}

#[component]
pub fn SettingsPage() -> impl IntoView {
    let s = State::current();
    let busy = Signal::derive_local(move || s.sending.get());
    let has = move |setting: &'static str| value(s, setting).is_some();
    let seconds = move || value(s, "slide_seconds").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
    let step = move |by: i32| {
        // In fives, from one down to the shortest.
        let to = ((seconds() + by) / 5 * 5).clamp(5, 3600);
        save(s, "slide_seconds", to.to_string());
    };
    let zone = Signal::derive_local(move || value(s, "clock_zone").and_then(|v| ZONES.get(v.parse::<usize>().ok()?).copied()).unwrap_or("").to_string());
    let place = Signal::derive_local(move || value(s, "weather_place").filter(|p| !p.is_empty()).unwrap_or_else(|| "Choose".into()));
    let called = Signal::derive_local(move || frame_name(s));
    let set_place = move |_: &mut EventCx<'_, events::Click>| name(s, "Weather for", "A town or ZIP code", move |n| save(s, "weather_place", n));
    let (zones, wifi, advanced) = (RwSignal::new_local(false), RwSignal::new_local(false), RwSignal::new_local(false));
    let address = RwSignal::new_local(s.known.get_untracked().map(|ip| ip.to_string()).unwrap_or_default());
    let connect = move |_: &mut EventCx<'_, events::Click>| match address.get_untracked().trim().parse::<Ipv4Addr>() {
        Ok(ip) => use_frame(s, Frame::at(ip)),
        Err(_) => s.status.set("That is not an address like 192.168.1.20.".into()),
    };
    view! {
        column(class = "page over") {
            row(class = "top") {
                Round(icon = icons::BACK, label = "Back", on:click = move |_| s.over.set(Over::Nothing))
                text(class = "title") {"Settings"}
            }
            column(class = "body") {
                FrameChoices()
                Updates()
                if move || s.settings.with(Option::is_some) {
                    text(class = "h2") {"Screen and sound"}
                    column(class = "card pair") {
                        SettingSlider(icon = icons::SUN, setting = "backlight", label = "Brightness", min = 5.0)
                        SettingSlider(icon = icons::VOL, setting = "volume", label = "Volume")
                    }
                    text(class = "h2") {"Slideshow"}
                    column(class = "card list") {
                        row(class = "item") {
                            text(class = "strong grow") {"Each photo stays"}
                            row(class = "stepper") {
                                Tap(label = "Shorter", on:click = move |_| step(-5)) { text {"−"} }
                                text(class = "strong") {{move || format!("{} s", seconds())}}
                                Tap(label = "Longer", on:click = move |_| step(5)) { text {"+"} }
                            }
                        }
                        SwitchRow(setting = "start_in_photos", name = "Start in photos")
                        SwitchRow(setting = "photo_shuffle", name = "Shuffle")
                        SwitchRow(setting = "video_sound", name = "Sound of videos", about = "Off: the music plays on")
                    }
                    text(class = "h2") {"Clock and weather"}
                    column(class = "card list") {
                        SwitchRow(setting = "clock_on_photos", name = "Clock on photos")
                        SwitchRow(setting = "weather_on_photos", name = "Weather on photos")
                        MoreRow(name = "Weather for", text = place, on:click = set_place)
                        MoreRow(name = "Time zone", text = zone, on:click = move |_| zones.update(|z| *z = !*z))
                        if move || zones.get() {
                            row(class = "chips wrap inset") {
                                for name in move || ZONES.to_vec(), key = |z: &&'static str| z.to_string() {
                                    Chip(name = name, on = Signal::derive_local(move || zone.with(|z| z.as_str() == name)), on:click = move |_| {
                                        let at = ZONES.iter().position(|z| *z == name).unwrap_or(0);
                                        save(s, "clock_zone", at.to_string());
                                        zones.set(false);
                                    })
                                }
                            }
                        }
                    }
                }
                text(class = "h2") {"This app"}
                LookChoice()
                column(class = "card list") {
                    MoreRow(name = "Watch the tour", text = Signal::stored_local(String::from("2 minutes")), on:click = move |_| platform::open_url(TOUR))
                }
                text(class = "h2") {"Frame"}
                column(class = "card list") {
                    if move || has("frame_name") {
                        MoreRow(name = "Rename frame", text = called, on:click = move |_| rename_frame(s))
                    }
                    if move || s.frame.get().is_some() {
                        MoreRow(name = "Wi-Fi", text = Signal::stored_local(String::new()), on:click = move |_| wifi.update(|w| *w = !*w))
                    }
                    MoreRow(name = "Set up a new frame", text = Signal::stored_local(String::new()), on:click = move |_| s.over.set(Over::Setup))
                    MoreRow(name = "Advanced", text = Signal::stored_local(String::from("Address, builds from a file")), on:click = move |_| advanced.update(|a| *a = !*a))
                }
                if move || wifi.get() && s.frame.get().is_some() {
                    text(class = "h2") {"The Wi-Fi it joins"}
                    text(class = "dim") {"It remembers the last five networks, so it also works where you take it."}
                    WifiList()
                }
                if move || advanced.get() {
                    text(class = "h2") {"Advanced"}
                    column(class = "card pair") {
                        Tap(class = "quiet", disabled = busy, on:click = move |_| install_file(s)) { text {"Install a build from a file"} }
                        text(class = "dim") {"The address the frame shows, if the app cannot find it."}
                        row(class = "row") {
                            Input(value = address, label = "Frame address", placeholder = "192.168.1.20", class = "input grow")
                            Tap(class = "quiet", on:click = connect) { text {"Connect"} }
                        }
                        for id in move || {
                            s.settings.with(|st| st.as_ref().map(|st| st.entries.iter().filter(|e| !e.name.starts_with('_') && !PLACED.contains(&e.name.as_str())).map(|e| e.id).collect::<Vec<_>>())).unwrap_or_default()
                        }, key = |id: &u16| *id { PlainRow(id = id) }
                    }
                }
                box(class = "gap low")
            }
        }
    }
}

/// Look for frames on the phone's network.
pub fn search(s: State) {
    if s.searching.get_untracked() {
        return;
    }
    s.searching.set(true);
    in_background(find::frames, move |found| {
        s.searching.set(false);
        s.found.set(found);
        // The router may have given the known frame a new address. With
        // several frames about, the person chooses.
        if let ([ip], false) = (s.found.get_untracked().as_slice(), s.online.get_untracked()) {
            use_frame(s, Frame::at(*ip));
        }
    });
}

/// Join the frame's hotspot, then use the frame once Android routes to it,
/// to give it the home Wi-Fi.
fn join_hotspot(s: State) {
    s.find_status.set(if cfg!(target_os = "android") { "Joining the frame's network. Confirm on the phone..." } else { "Looking for the frame's network..." }.into());
    let ui = ui();
    platform::join_hotspot(move |result| {
        ui.post(move || match result {
            Ok(true) => {
                s.on_hotspot.set(true);
                use_frame(s, Frame::hotspot());
            }
            Ok(false) => {
                s.on_hotspot.set(false);
                s.find_status.set("Could not join it. Is the frame on and nearby?".into());
            }
            Err(e) => s.find_status.set(e),
        });
    });
}

#[component]
fn Step(n: u8, text: &'static str, now: Signal<u8, LocalStorage>) -> impl IntoView {
    view! {
        row(class = "step", class:on = move || now.get() >= n) {
            box(class = "number") { text {{n.to_string()}} }
            text {{text}}
        }
    }
}

/// A new frame: find it, give it the Wi-Fi, name it.
#[component]
pub fn SetupPage() -> impl IntoView {
    let s = State::current();
    let step = Signal::derive_local(move || match (s.on_hotspot.get() && s.online.get(), s.joined.get()) {
        (true, None) => 2u8,
        (_, Some(_)) => 3,
        _ => 1,
    });
    let called = RwSignal::new_local(String::new());
    let done = move |_: &mut EventCx<'_, events::Click>| {
        let typed = called.get_untracked();
        if !typed.trim().is_empty() {
            save(s, "frame_name", typed);
        }
        s.joined.set(None);
        s.over.set(Over::Nothing);
    };
    let heading = move || ["Set up your frame", "Pick your Wi-Fi", "Give it a name"][usize::from(step.get() - 1)];
    let text = move || match (step.get(), s.joined.get()) {
        (1, _) if cfg!(target_os = "android") => "Plug it in. When its screen shows this, continue.".to_string(),
        (1, _) => "Plug it in. When its screen shows this, join the Wi-Fi \"Kameno\" on this computer, then continue.".to_string(),
        (2, _) => "The frame joins it, and remembers it.".to_string(),
        (_, Some(ssid)) if !s.online.get() => format!("The frame joins {ssid}. With your {} on {ssid} too, the app finds it in a moment.", platform::DEVICE),
        _ => "Handy when there is more than one.".to_string(),
    };
    view! {
        column(class = "page over") {
            row(class = "top") {
                Round(icon = icons::X, label = "Close", on:click = move |_| { s.joined.set(None); s.over.set(Over::Nothing) })
            }
            column(class = "body welcome") {
                if move || step.get() == 1 {
                    FrameChoices()
                }
                box(class = "logo") { vector(class = "fill", prop:svg = include_str!("../../../web/app/icon.svg")) }
                text(class = "title") {{heading}}
                text(class = "hint") {{text}}
                if move || step.get() == 1 {
                    box(class = "frame narrow") {
                        column(class = "newframe") {
                            text(class = "title") {"Kameno"}
                            text(class = "dim") {"Not on a Wi-Fi network yet"}
                        }
                    }
                }
                if move || step.get() == 2 {
                    WifiList()
                }
                if move || step.get() == 3 && value(s, "frame_name").is_some() {
                    Input(value = called, label = "Name", placeholder = "Living room", class = "input")
                }
                if move || !s.find_status.with(String::is_empty) && step.get() == 1 {
                    text(class = "hint") {{move || s.find_status.get()}}
                }
                column(class = "steps") {
                    Step(n = 1, text = "Find the frame", now = step)
                    Step(n = 2, text = "Pick your Wi-Fi", now = step)
                    Step(n = 3, text = "Name it", now = step)
                }
                if move || step.get() == 1 {
                    Tap(class = "main", on:click = move |_| join_hotspot(s)) { text {"Find my frame"} }
                    Tap(class = "plain", on:click = move |_| { search(s); s.over.set(Over::Nothing) }) { text {"It is already on my Wi-Fi"} }
                }
                if move || step.get() == 3 {
                    Tap(class = "main", on:click = done) { text {"Done"} }
                }
                box(class = "gap low")
            }
        }
    }
}
