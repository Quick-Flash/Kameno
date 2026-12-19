/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The app's zgui interface: find a frame, send it files, change its
//! settings. Network work runs on worker threads and posts results back to
//! the UI thread (`ui().post`).

pub mod editor;
pub mod platform;

use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use zgui::prelude::*;
use zgui_ui::prelude::*;
use zgui_ui_tokens::prelude::*;

use crate::core::link::{Link, Settings};
use crate::core::{FileKind, Frame, firmware, http, photo, update};
#[allow(unused_imports, reason = "the view macro names the component through its props type")]
use editor::{Editor, EditorProps};
use platform::Found;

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
    send_log: RwSignal<Vec<(u64, String)>>,
    sending: RwSignal<bool>,
    settings: RwSignal<Option<Settings>>,
    settings_status: RwSignal<String>,
    editor: editor::Queue,
    /// The newest published build, downloaded at start.
    newest: RwSignal<Option<Arc<update::Build>>>,
    /// Build the selected frame reported (0: a local build).
    frame_build: RwSignal<Option<u32>>,
    update_status: RwSignal<String>,
}

impl State {
    fn new() -> Self {
        State {
            tab: RwSignal::new_local("frame".into()),
            frame: RwSignal::new(None),
            found: RwSignal::new(Vec::new()),
            scanning: RwSignal::new(false),
            find_status: RwSignal::new("Look for frames nearby, or enter an address.".into()),
            manual_ip: RwSignal::new_local(String::new()),
            on_hotspot: RwSignal::new(false),
            send_log: RwSignal::new(Vec::new()),
            sending: RwSignal::new(false),
            settings: RwSignal::new(None),
            settings_status: RwSignal::new(String::new()),
            editor: editor::Queue::new(),
            newest: RwSignal::new(None),
            frame_build: RwSignal::new(None),
            update_status: RwSignal::new("Checking for the newest build...".into()),
        }
    }

    fn current() -> Self {
        use_local_context().expect("the app provides its state")
    }

    fn log(self, line: String) {
        self.send_log.update(|log| {
            let id = log.last().map_or(0, |(id, _)| id + 1);
            log.push((id, line));
            if log.len() > 40 {
                log.remove(0);
            }
        });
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
            column(class = "card") {
                text(class = "section-title") {"Find your frame"}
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
            if move || s.frame.get().is_some() {
                column(class = "card connected") {
                    text(class = "eyebrow") {"CONNECTED"}
                    text(class = "section-title") {{move || s.frame.get().map(|f| describe(&f)).unwrap_or_default()}}
                    row(class = "actions") {
                        Button(on:click = move |_| s.tab.set("send".into())) {"Send files"}
                        Button(variant = ButtonVariant::Outline, on:click = move |_| s.tab.set("settings".into())) {"Settings"}
                    }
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
                s.find_status.set(format!("Connected to {}.", describe(&frame)));
                load_settings(s);
            }
            Err(_) if frame.hotspot && platform::vpn_active() => s.find_status.set(
                "Joined the frame's hotspot, but a VPN (such as Tailscale) is carrying this app's traffic. \
                 Exclude Supren in the VPN app's settings, or pause the VPN, then try again."
                    .into(),
            ),
            Err(e) => s.find_status.set(format!("{} did not answer: {e}", frame.ip)),
        },
    );
}

#[component]
fn SendTab() -> impl IntoView {
    let s = State::current();
    // Photos go through the editor; ROMs and firmware are sent as they are.
    // Arranging photos needs no frame; sending them does.
    let send_photos = move |_: &mut EventCx<'_, events::Click>| {
        let ui = ui();
        platform::pick("image/*", move |picked| {
            ui.post(move || match picked {
                Err(e) => s.log(e),
                Ok(files) if files.is_empty() => {}
                Ok(files) => editor::begin(s.editor, files),
            });
        });
    };
    let send = move |mime: &'static str| {
        let Some(frame) = s.frame.get_untracked() else {
            s.tab.set("frame".into());
            return;
        };
        let ui = ui();
        platform::pick(mime, move |picked| {
            ui.post(move || match picked {
                Err(e) => s.log(e),
                Ok(files) if files.is_empty() => {}
                Ok(files) => {
                    s.sending.set(true);
                    let ui = zgui::prelude::ui();
                    std::thread::spawn(move || {
                        for file in files {
                            let line = send_one(frame, file);
                            ui.post(move || s.log(line));
                        }
                        ui.post(move || s.sending.set(false));
                    });
                }
            });
        });
    };
    view! {
        column(class = "stack") {
            if move || s.frame.get().is_none() {
                column(class = "card") {
                    text(class = "muted") {"Find a frame first."}
                    Button(on:click = move |_| s.tab.set("frame".into())) {"Find a frame"}
                }
            }
            if move || s.editor.shown.with(Option::is_some) || s.editor.pending.with(|p| !p.is_empty()) {
                Editor(queue = s.editor)
            }
            column(class = "card") {
                text(class = "section-title") {"Photos and games"}
                text(class = "muted") {"Photos are turned upright and placed on the frame's screen before sending; you choose the crop. Game Boy, NES, and GBA ROMs start in the emulator."}
                row(class = "actions") {
                    Button(disabled = Signal::derive_local(move || s.sending.get()), on:click = send_photos) {"Send photos"}
                    Button(variant = ButtonVariant::Outline, disabled = Signal::derive_local(move || s.sending.get()), on:click = move |_| send("*/*")) {"Send ROMs"}
                }
            }
            column(class = "card") {
                text(class = "section-title") {"Update the frame"}
                text(class = "muted") {{move || update_line(s)}}
                row(class = "actions") {
                    Button(disabled = Signal::derive_local(move || !can_install(s)), on:click = move |_| install(s)) {
                        {move || s.newest.get().map_or("Install".to_string(), |b| format!("Install build {}", b.number))}
                    }
                    Button(variant = ButtonVariant::Outline, disabled = Signal::derive_local(move || s.sending.get()), on:click = move |_| send("*/*")) {"Send a firmware file"}
                }
            }
            column(class = "card") {
                text(class = "section-title") {{move || if s.sending.get() { "Sending..." } else { "Activity" }}}
                column(class = "log") {
                    for line in move || s.send_log.get().into_iter().rev().collect::<Vec<_>>(), key = |l: &(u64, String)| l.0 {
                        text(class = "muted") {{line.1.clone()}}
                    }
                }
            }
        }
    }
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
    s.frame.get().is_some() && newest.is_some() && s.frame_build.get() != newest && !s.sending.get()
}

/// Send the newest build, then wait for the frame to come back on it.
fn install(s: State) {
    let (Some(frame), Some(build)) = (s.frame.get_untracked(), s.newest.get_untracked()) else { return };
    s.sending.set(true);
    s.update_status.set("Sending...".into());
    let ui = ui();
    std::thread::spawn(move || {
        let total = build.bytes.len().max(1);
        let mut shown = 0;
        let progress_ui = ui.clone();
        let sent = http::upload(frame.http(), "supren_p4.signed.bin", &build.bytes, move |done| {
            let percent = done * 100 / total;
            if percent >= shown + 5 {
                shown = percent;
                progress_ui.post(move || s.update_status.set(format!("Sending... {percent}%")));
            }
        });
        let result = match sent {
            Ok(reply) if reply.ok() => {
                ui.post(move || s.update_status.set("Installing; the frame restarts...".into()));
                wait_for_build(frame, build.number)
            }
            Ok(reply) => Err(reply.body),
            Err(e) => Err(e),
        };
        ui.post(move || {
            s.sending.set(false);
            match result {
                Ok(()) => {
                    s.frame_build.set(Some(build.number));
                    s.update_status.set(String::new());
                    s.log(format!("Updated the frame to build {}", build.number));
                }
                Err(e) => {
                    s.update_status.set(e.clone());
                    s.log(e);
                }
            }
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

/// Prepare and upload one picked file; the line to show.
fn send_one(frame: Frame, file: platform::Picked) -> String {
    let name = if file.name.is_empty() { "file".to_string() } else { file.name };
    let prepared = match FileKind::of(&name) {
        Some(FileKind::Photo) => photo::prepare(&name, &file.bytes),
        Some(FileKind::Rom) => {
            let is_gba = name
                .rsplit_once('.')
                .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("gba"));
            let limit = if is_gba {
                16 * 1024 * 1024
            } else {
                8 * 1024 * 1024
            };
            if file.bytes.len() > limit {
                return format!(
                    "{name}: ROM exceeds the {} MiB limit",
                    limit / (1024 * 1024)
                );
            }
            Ok((name.clone(), file.bytes))
        }
        Some(FileKind::Firmware) => firmware::check(&file.bytes).map(|_| (name.clone(), file.bytes)),
        None => Err("not a photo, Game Boy/NES/GBA ROM or firmware file".into()),
    };
    let (send_name, data) = match prepared {
        Ok(p) => p,
        Err(e) => return format!("{name}: {e}"),
    };
    match http::upload(frame.http(), &send_name, &data, |_| {}) {
        Ok(reply) if reply.ok() && reply.body == "installing" => format!("{name}: installing; the frame restarts"),
        Ok(reply) if reply.ok() => format!("{name}: sent"),
        Ok(reply) => format!("{name}: {}", reply.body),
        Err(e) => format!("{name}: {e}"),
    }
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
        let (Some(frame), Some(e)) = (s.frame.get_untracked(), entry()) else { return };
        let Some(bytes) = e.parse(draft.get_untracked().trim()) else {
            status.set(format!("Not accepted: {}", e.hint().unwrap_or_else(|| "invalid value".into())));
            return;
        };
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
                    draft.set(String::new());
                }
                Err(e) => status.set(e),
            },
        );
    };
    view! {
        column(class = "card setting-card") {
            row(class = "setting") {
                column(class = "setting-text") {
                    text {{move || entry().map(|e| e.label()).unwrap_or_default()}}
                    text(class = "muted") {{move || entry().and_then(|e| e.hint()).unwrap_or_default()}}
                }
                spacer()
                text(class = "value") {{value}}
            }
            if move || entry().is_some_and(|e| !e.readonly()) {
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
    view! {
        ThemeProvider(scheme = Signal::derive_local(|| ColorScheme::System)) {
            column(class = "app") {
                row(class = "masthead") {
                    column(class = "heading") {
                        text(class = "eyebrow") {"SUPREN"}
                        text(class = "title") {"Frame companion"}
                    }
                }
                Tabs(value = s.tab, label = "Sections", class = "app-tabs") {
                    TabsList(class = "navigation") {
                        TabsTrigger(value = "frame") {"Frame"}
                        TabsTrigger(value = "send") {"Send"}
                        TabsTrigger(value = "settings") {"Settings"}
                    }
                    TabsContent(value = "frame", class = "panel") { FindTab() }
                    TabsContent(value = "send", class = "panel") { SendTab() }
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
        .with_application_id("dev.supren.companion")
        .with_fonts(fonts)
        .with_stylesheet(STYLE)
        .with_context(|| provide_local_context(State::new()))
        .run_on(driver, || view! { App() })
        .expect("the app runs");
}
