/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The app's zgui interface: find a frame, send it files, change its
//! settings. Network work runs on worker threads and posts results back to
//! the UI thread (`ui().post`).

pub mod games;
pub mod shelf;
pub mod photos;
pub mod platform;

use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use zgui::prelude::*;
use zgui_ui::prelude::*;
use zgui_ui_tokens::prelude::*;

use crate::core::link::{Link, Settings};
use kameno_settings_model::{Entry, Kind};
use crate::core::{Frame, firmware, http, update};
#[allow(unused_imports, reason = "the view macro names the components through their props types")]
use games::{GamesTab, GamesTabProps};
use shelf::{ShelfTab, ShelfTabProps};
#[allow(unused_imports, reason = "the view macro names the components through their props types")]
use photos::{PhotosTab, PhotosTabProps};
use platform::Found;

const FIND_HINT: &str = "Look for frames nearby, or enter an address.";

/// Application state. Signals that worker threads update are thread-safe;
/// text being edited stays local.
#[derive(Clone, Copy)]
pub struct State {
    tab: RwSignal<String, LocalStorage>,
    frame: RwSignal<Option<Frame>>,
    found: RwSignal<Vec<Found>>,
    scanning: RwSignal<bool>,
    find_status: RwSignal<String>,
    manual_ip: RwSignal<String, LocalStorage>,
    on_hotspot: RwSignal<bool>,
    /// An upload or delete is running; others wait.
    sending: RwSignal<bool>,
    settings: RwSignal<Option<Settings>>,
    settings_status: RwSignal<String>,
    photos: photos::Photos,
    games: games::Games,
    music: shelf::Shelf,
    recipes: shelf::Shelf,
    /// The newest published build, downloaded at start.
    newest: RwSignal<Option<Arc<update::Build>>>,
    /// Build the selected frame reported (0: a local build).
    frame_build: RwSignal<Option<u32>>,
    update_status: RwSignal<String>,
    /// 0..=1 while a build is being sent.
    update_progress: RwSignal<Option<f64>>,
}

impl State {
    fn new() -> Self {
        State {
            tab: RwSignal::new_local("frame".into()),
            frame: RwSignal::new(None),
            found: RwSignal::new(Vec::new()),
            scanning: RwSignal::new(false),
            find_status: RwSignal::new(FIND_HINT.into()),
            manual_ip: RwSignal::new_local(String::new()),
            on_hotspot: RwSignal::new(false),
            sending: RwSignal::new(false),
            settings: RwSignal::new(None),
            settings_status: RwSignal::new(String::new()),
            photos: photos::Photos::new(),
            games: games::Games::new(),
            music: shelf::Shelf::new(&shelf::MUSIC),
            recipes: shelf::Shelf::new(&shelf::RECIPES),
            newest: RwSignal::new(None),
            frame_build: RwSignal::new(None),
            update_status: RwSignal::new("Checking for the newest build...".into()),
            update_progress: RwSignal::new(None),
        }
    }

    fn current() -> Self {
        use_local_context().expect("the app provides its state")
    }
}

/// Run `work` on a worker thread and hand its result to `then` on the UI thread.
fn in_background<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static, then: impl FnOnce(T) + Send + 'static) {
    let ui = ui();
    std::thread::spawn(move || {
        let result = work();
        ui.post(move || then(result));
    });
}

fn found_line(found: &Found) -> String {
    match found.frame() {
        Some(frame) => format!("{}  •  {} dBm", describe(&frame), found.rssi),
        None => format!("starting up  •  {} dBm", found.rssi),
    }
}

fn describe(frame: &Frame) -> String {
    format!("{} {}", frame.ip, if frame.hotspot { "(its hotspot)" } else { "(your network)" })
}

#[component]
fn FindTab() -> impl IntoView {
    let s = State::current();
    let scan = move |_: &mut EventCx<'_, events::Click>| {
        if s.scanning.get_untracked() {
            platform::stop_scan();
            s.scanning.set(false);
            return;
        }
        s.found.set(Vec::new());
        s.scanning.set(true);
        s.find_status.set("Looking for frames over Bluetooth...".into());
        let ui = ui();
        let ui_fail = ui.clone();
        platform::scan(
            move |found| {
                ui.post(move || {
                    s.found.update(|all| match all.iter_mut().find(|f| f.address == found.address) {
                        Some(known) => *known = found,
                        None => all.push(found),
                    });
                })
            },
            move |error| {
                ui_fail.post(move || {
                    s.scanning.set(false);
                    s.find_status.set(error);
                })
            },
        );
    };
    let pick = move |found: Found| {
        platform::stop_scan();
        s.scanning.set(false);
        match found.frame() {
            Some(frame) if frame.hotspot && !s.on_hotspot.get_untracked() => {
                s.find_status.set("This frame runs its own hotspot: joining it (confirm on the phone)...".into());
                join_then_use(s, frame);
            }
            Some(frame) => use_frame(s, frame),
            None => s.find_status.set("The frame has no network address yet; try again shortly.".into()),
        }
    };
    let manual = move |_: &mut EventCx<'_, events::Click>| match s.manual_ip.get_untracked().trim().parse::<Ipv4Addr>() {
        Ok(ip) => use_frame(s, Frame::at(ip)),
        Err(_) => s.find_status.set("That is not an IPv4 address, like 192.168.1.20.".into()),
    };
    let hotspot = move |_: &mut EventCx<'_, events::Click>| {
        s.find_status.set("Joining Kameno (confirm on the phone)...".into());
        join_then_use(s, Frame::hotspot());
    };
    view! {
        column(class = "stack") {
            if move || s.frame.get().is_some() {
                column(class = "card connected") {
                    text(class = "eyebrow") {"CONNECTED"}
                    text(class = "section-title") {{move || s.frame.get().map(|f| describe(&f)).unwrap_or_default()}}
                    text(class = "detail") {{move || update_line(s)}}
                    if move || s.update_progress.get().is_some() {
                        Progress(value = Signal::derive_local(move || s.update_progress.get().map(|v| v * 100.0)), max = 100.0, label = "Sending the update")
                    }
                    if move || can_install(s) {
                        Button(class = "wide", on:click = move |_| install(s)) {
                            {move || s.newest.get().map_or("Install".to_string(), |b| format!("Install build {}", b.number))}
                        }
                    }
                }
            }
            column(class = "card") {
                text(class = "section-title") {{move || if s.frame.get().is_some() { "Use another frame" } else { "Find your frame" }}}
                text(class = "muted") {{move || s.find_status.get()}}
                row(class = "actions") {
                    Button(on:click = scan) {{move || if s.scanning.get() { "Stop looking" } else { "Look nearby" }}}
                }
                column(class = "list") {
                    for found in move || s.found.get(), key = |f: &Found| f.address.clone() {
                        row(class = "frame-row", on:click = { let f = found.clone(); move |_| pick(f.clone()) }) {
                            column(class = "frame-text") {
                                text {"Kameno"}
                                text(class = "muted") {{found_line(&found)}}
                            }
                            spacer()
                            text(class = "chevron") {"›"}
                        }
                    }
                }
            }
            column(class = "card") {
                text(class = "section-title") {"Other ways"}
                text(class = "muted") {"A frame without your Wi-Fi details runs the hotspot Kameno. Or type the address the frame shows."}
                Button(variant = ButtonVariant::Outline, on:click = hotspot) {"Join the frame's hotspot"}
                row(class = "actions") {
                    Input(value = s.manual_ip, label = "Frame address", placeholder = "192.168.1.20", class = "touch-input grow")
                    Button(variant = ButtonVariant::Outline, on:click = manual) {"Use"}
                }
            }
        }
    }
}

/// Join the frame's hotspot, then use `frame` once Android routes to it.
fn join_then_use(s: State, frame: Frame) {
    let ui = ui();
    platform::join_hotspot(move |result| {
        ui.post(move || match result {
            Ok(true) => {
                s.on_hotspot.set(true);
                use_frame(s, frame);
            }
            Ok(false) => {
                s.on_hotspot.set(false);
                s.find_status.set("Could not join Kameno. Is the frame on and nearby?".into());
            }
            Err(e) => s.find_status.set(e),
        });
    });
}

fn last_frame_file() -> std::path::PathBuf {
    platform::data_dir().join("last-frame")
}

/// Connect to the frame used last time, if it was on the home network.
fn reconnect(s: State) {
    let Some(ip) = std::fs::read_to_string(last_frame_file()).ok().and_then(|t| t.trim().parse::<Ipv4Addr>().ok()) else {
        return;
    };
    s.manual_ip.set(ip.to_string());
    use_frame(s, Frame::at(ip));
}

/// Check that `frame` answers, then select it.
fn use_frame(s: State, frame: Frame) {
    s.find_status.set(format!("Contacting {}...", frame.ip));
    in_background(
        move || Link::connect(frame.protocol()).and_then(|mut link| link.hello()),
        move |hello| match hello {
            Ok(hello) => {
                s.frame_build.set(Some(hello.fw_version));
                s.frame.set(Some(frame));
                s.settings.set(None);
                s.photos.forget_frame();
                s.games.forget_frame();
                s.music.forget_frame();
                s.recipes.forget_frame();
                s.find_status.set(FIND_HINT.into());
                load_settings(s);
                photos::refresh(s.photos, frame);
                games::refresh(s.games, frame);
                shelf::refresh(s.music, frame);
                shelf::refresh(s.recipes, frame);
                if !frame.hotspot {
                    let _ = std::fs::write(last_frame_file(), frame.ip.to_string());
                }
            }
            Err(_) if frame.hotspot && platform::vpn_active() => s.find_status.set(
                "Joined the frame's hotspot, but a VPN (such as Tailscale) is carrying this app's traffic. \
                 Exclude Kameno in the VPN app's settings, or pause the VPN, then try again."
                    .into(),
            ),
            Err(e) => s.find_status.set(format!("{} did not answer: {e}", frame.ip)),
        },
    );
}

/// Download the newest build (or find it in the cache) while the phone
/// still has internet.
fn check_for_update(s: State) {
    in_background(
        || update::newest(&platform::cache_dir()),
        move |result| match result {
            Ok(build) => {
                s.update_status.set(String::new());
                s.newest.set(Some(Arc::new(build)));
            }
            Err(e) => s.update_status.set(e),
        },
    );
}

fn update_line(s: State) -> String {
    let Some(newest) = s.newest.get() else { return s.update_status.get() };
    let n = newest.number;
    let line = match (s.frame.get(), s.frame_build.get()) {
        (None, _) | (_, None) => format!("Build {n} is ready. Find a frame to install it."),
        (_, Some(0)) => format!("The frame runs a local build; build {n} is ready."),
        (_, Some(b)) if b == n => format!("The frame runs the newest build ({n})."),
        (_, Some(b)) if b > n => format!("The frame runs build {b}, newer than the published {n}."),
        (_, Some(b)) => format!("The frame runs build {b}; build {n} is ready."),
    };
    match s.update_status.get() {
        status if status.is_empty() => line,
        status => format!("{line} {status}"),
    }
}

fn can_install(s: State) -> bool {
    let newest = s.newest.get().map(|b| b.number);
    // A local build reports 0, so any published build replaces it.
    let older = matches!((s.frame_build.get(), newest), (Some(frame), Some(newest)) if frame < newest);
    s.frame.get().is_some() && older && !s.sending.get()
}

/// Send the newest build, then wait for the frame to come back on it.
fn install(s: State) {
    let (Some(frame), Some(build)) = (s.frame.get_untracked(), s.newest.get_untracked()) else { return };
    s.sending.set(true);
    s.update_status.set(format!("Sending build {}...", build.number));
    let ui = ui();
    std::thread::spawn(move || {
        let sent = upload_firmware(s, frame, &build.bytes);
        let result = sent.and_then(|()| {
            ui.post(move || s.update_status.set("Installing. The frame restarts...".into()));
            wait_for_build(frame, build.number)
        });
        ui.post(move || {
            s.sending.set(false);
            s.update_progress.set(None);
            match result {
                Ok(()) => {
                    s.frame_build.set(Some(build.number));
                    s.update_status.set(String::new());
                }
                Err(e) => s.update_status.set(e),
            }
        });
    });
}

/// Upload a signed build, showing progress; call on a worker thread.
fn upload_firmware(s: State, frame: Frame, bytes: &[u8]) -> Result<(), String> {
    let ui = ui();
    let total = bytes.len().max(1) as f64;
    let mut shown = 0.0;
    let reply = http::upload(frame.http(), "", "kameno-update.bin", bytes, move |done| {
        let part = done as f64 / total;
        if part >= shown + 0.02 || part >= 1.0 {
            shown = part;
            ui.post(move || s.update_progress.set(Some(part)));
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
                Err(e) => return s.update_status.set(e),
                Ok(files) => match files.into_iter().next() {
                    Some(file) => file,
                    None => return,
                },
            };
            if let Err(e) = firmware::check(&file.bytes) {
                return s.update_status.set(format!("{}: {e}", file.name));
            }
            s.sending.set(true);
            s.tab.set("frame".into());
            s.update_status.set(format!("Sending {}...", file.name));
            in_background(
                move || upload_firmware(s, frame, &file.bytes),
                move |result| {
                    s.sending.set(false);
                    s.update_progress.set(None);
                    s.update_status.set(match result {
                        Ok(()) => "Installing. The frame restarts; find it again in a minute.".into(),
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
    Err("The frame took the build but has not come back yet. Find it again in a minute.".into())
}

#[component]
fn SettingsTab() -> impl IntoView {
    let s = State::current();
    let load = move || load_settings(s);
    view! {
        column(class = "stack") {
            if move || s.frame.get().is_none() {
                column(class = "card") {
                    text(class = "muted") {"Find a frame first."}
                    Button(on:click = move |_| s.tab.set("frame".into())) {"Find a frame"}
                }
            } else {
                column(class = "card") {
                    row(class = "actions") {
                        text(class = "section-title") {"Frame settings"}
                        spacer()
                        Button(variant = ButtonVariant::Outline, on:click = move |_| load()) {"Refresh"}
                    }
                    if move || !s.settings_status.get().is_empty() {
                        text(class = "muted") {{move || s.settings_status.get()}}
                    }
                }
                for id in move || s.settings.get().map(|st| st.entries.iter().filter(|e| !e.name.starts_with('_')).map(|e| e.id).collect::<Vec<_>>()).unwrap_or_default(), key = |id: &u16| *id {
                    SettingRow(id = id)
                }
                WifiCard()
                column(class = "card") {
                    text(class = "section-title") {"Firmware file"}
                    text(class = "muted") {"Install a signed Kameno build from a file, such as a test build. The newest published build installs from the Frame tab."}
                    Button(variant = ButtonVariant::Outline, disabled = Signal::derive_local(move || s.sending.get()), on:click = move |_| install_file(s)) {"Install from a file"}
                }
            }
        }
    }
}

/// The Wi-Fi network the frame joins. Sent over the frame's upload page;
/// it restarts to join it.
#[component]
fn WifiCard() -> impl IntoView {
    let s = State::current();
    let ssid = RwSignal::new_local(String::new());
    let password = RwSignal::new_local(String::new());
    let status = RwSignal::new(String::new());
    let send = move |ssid: String, password: String| {
        let Some(frame) = s.frame.get_untracked() else { return };
        status.set("Sending...".into());
        in_background(
            move || crate::core::http::set_wifi(frame.http(), &ssid, &password),
            move |result| match result {
                Ok(reply) if reply.ok() => status.set(
                    "Saved. The frame restarts and joins it; if it cannot, it makes its own network \"Kameno\" again. Find it again in a minute."
                        .into(),
                ),
                Ok(reply) => status.set(reply.body),
                Err(e) => status.set(e),
            },
        );
    };
    view! {
        column(class = "card") {
            text(class = "section-title") {"Frame Wi-Fi"}
            text(class = "muted") {"The network the frame joins. Your phone must be on the same one to find it there."}
            Input(value = ssid, label = "Network name", placeholder = "network name", class = "touch-input")
            Input(value = password, secure = true, label = "Password", placeholder = "password", class = "touch-input")
            row(class = "actions") {
                Button(on:click = move |_| send(ssid.get_untracked(), password.get_untracked())) {"Join"}
                Button(variant = ButtonVariant::Outline, on:click = move |_| send(String::new(), String::new())) {"Use the frame's own network"}
            }
            if move || !status.get().is_empty() {
                text(class = "muted") {{move || status.get()}}
            }
        }
    }
}

/// Load the selected frame's settings in the background.
fn load_settings(s: State) {
    let Some(frame) = s.frame.get_untracked() else { return };
    s.settings_status.set("Loading...".into());
    in_background(
        move || Link::connect(frame.protocol()).and_then(|mut link| link.settings()),
        move |result| match result {
            Ok(settings) => {
                s.settings_status.set(String::new());
                s.settings.set(Some(settings));
            }
            Err(e) => s.settings_status.set(e),
        },
    );
}

/// Send setting `id`'s new value, then reload the settings.
fn store(s: State, id: u16, bytes: Vec<u8>, status: RwSignal<String>, saved: impl FnOnce() + Send + 'static) {
    let Some(frame) = s.frame.get_untracked() else { return };
    status.set("Saving...".into());
    in_background(
        move || {
            let mut link = Link::connect(frame.protocol())?;
            link.set(id, &bytes)?;
            link.settings()
        },
        move |result| match result {
            Ok(settings) => {
                status.set("Saved.".into());
                s.settings.set(Some(settings));
                saved();
            }
            Err(e) => status.set(e),
        },
    );
}

/// On or off: a boolean, or a whole number from 0 to 1.
fn is_switch(e: &Entry) -> bool {
    match e.kind() {
        Kind::Bool => true,
        Kind::Number { float: false, min: Some(min), max: Some(max) } => min == 0.0 && max == 1.0,
        _ => false,
    }
}

// The view's `if` needs a closure, even around a single call.
#[allow(clippy::redundant_closure)]
#[component]
fn SettingRow(id: u16) -> impl IntoView {
    let s = State::current();
    let draft = RwSignal::new_local(String::new());
    // Shown under this setting, where the user is looking.
    let status = RwSignal::new(String::new());
    let entry = move || s.settings.get().and_then(|st| st.entries.iter().find(|e| e.id == id).cloned());
    let value = move || {
        s.settings
            .get()
            .and_then(|st| Some(st.entries.iter().find(|e| e.id == id)?.format(st.values.get(&id)?)))
            .unwrap_or_default()
    };
    let save = move |_: &mut EventCx<'_, events::Click>| {
        let Some(e) = entry() else { return };
        let Some(bytes) = e.parse(draft.get_untracked().trim()) else {
            status.set(format!("Not accepted: {}", e.hint().unwrap_or_else(|| "invalid value".into())));
            return;
        };
        store(s, id, bytes, status, move || draft.set(String::new()));
    };
    let switch = move || entry().is_some_and(|e| !e.readonly() && is_switch(&e));
    let on = Signal::derive_local(move || {
        s.settings.with(|st| st.as_ref().and_then(|st| st.values.get(&id)).is_some_and(|b| b.iter().any(|&v| v != 0)))
    });
    let flip = move |want: bool| {
        if let Some(bytes) = entry().and_then(|e| e.parse(if want { "1" } else { "0" })) {
            store(s, id, bytes, status, || {});
        }
    };
    view! {
        column(class = "card setting-card") {
            row(class = "setting") {
                column(class = "setting-text") {
                    text {{move || entry().map(|e| e.label()).unwrap_or_default()}}
                    if move || !switch() {
                        text(class = "muted") {{move || entry().and_then(|e| e.hint()).unwrap_or_default()}}
                    }
                }
                spacer()
                if move || switch() {
                    Switch(checked = Binding::controlled(on, flip))
                } else {
                    text(class = "value") {{value}}
                }
            }
            if move || entry().is_some_and(|e| !e.readonly() && !is_switch(&e)) {
                row(class = "actions") {
                    Input(value = draft, label = "New value", placeholder = "new value", class = "touch-input grow")
                    Button(variant = ButtonVariant::Outline, on:click = save) {"Set"}
                }
            }
            if move || !status.get().is_empty() {
                text(class = "row-status") {{move || status.get()}}
            }
        }
    }
}

#[component]
pub fn App() -> impl IntoView {
    let s = State::current();
    check_for_update(s);
    reconnect(s);
    view! {
        ThemeProvider(scheme = Signal::derive_local(|| ColorScheme::System)) {
            column(class = "app") {
                row(class = "masthead") {
                    column(class = "heading") {
                        text(class = "eyebrow") {"KAMENO"}
                        text(class = "title") {"Frame companion"}
                    }
                }
                Tabs(value = s.tab, label = "Sections", class = "app-tabs") {
                    TabsList(class = "navigation") {
                        TabsTrigger(value = "frame") {"Frame"}
                        TabsTrigger(value = "photos") {"Photos"}
                        TabsTrigger(value = "games") {"Games"}
                        TabsTrigger(value = "music") {"Music"}
                        TabsTrigger(value = "recipes") {"Recipes"}
                        TabsTrigger(value = "settings") {"Settings"}
                    }
                    TabsContent(value = "frame", class = "panel") { FindTab() }
                    TabsContent(value = "photos", class = "panel") { PhotosTab() }
                    TabsContent(value = "games", class = "panel") { GamesTab() }
                    TabsContent(value = "music", class = "panel") { ShelfTab(m = s.music) }
                    TabsContent(value = "recipes", class = "panel") { ShelfTab(m = s.recipes) }
                    TabsContent(value = "settings", class = "panel") { SettingsTab() }
                }
            }
        }
    }
}

pub const STYLE: &str = include_str!("style.css");

/// Start the app on `driver` (Android's NativeActivity or a desktop window).
pub fn run(driver: impl FnOnce(Box<dyn zgui::platform::AppHandler>) -> Result<(), zgui::platform::PlatformError>) {
    let _ = tracing_subscriber::fmt().with_max_level(tracing::Level::INFO).with_ansi(false).try_init();
    let fonts = Fonts::shipped_only();
    for file in ["/system/fonts/Roboto-Regular.ttf", "/system/fonts/NotoSans-Regular.ttf"] {
        if let Ok(bytes) = std::fs::read(file) {
            let _ = fonts.register(std::sync::Arc::new(bytes), Some("Body"));
            break;
        }
    }
    app()
        .with_title("Kameno")
        .with_application_id("dev.kameno.companion")
        .with_fonts(fonts)
        .with_stylesheet(STYLE)
        .with_context(|| provide_local_context(State::new()))
        .run_on(driver, || view! { App() })
        .expect("the app runs");
}
