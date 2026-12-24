/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The app's zgui interface: find a frame, send it files, change its
//! settings. Network work runs on worker threads and posts results back to
//! the UI thread (`ui().post`).

mod choice;
pub mod games;
pub mod shelf;
pub mod photos;
pub mod platform;
mod recipes;

use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use zgui::prelude::*;
use zgui_ui::prelude::*;
use zgui_ui_tokens::prelude::*;

use crate::core::link::{Link, Settings};
use kameno_settings_model::{Entry, Kind};
use crate::core::{Frame, find, firmware, http, update};
#[allow(unused_imports, reason = "the view macro names the components through their props types")]
use games::{GamesTab, GamesTabProps};
use shelf::ShelfTabProps;
#[allow(unused_imports, reason = "the view macro names the components through their props types")]
use photos::{PhotosTab, PhotosTabProps};

/// How often the app looks after its connection, and how many of those
/// rounds pass between checks that a connected frame still answers.
const ROUND: Duration = Duration::from_secs(3);
const CHECK_ROUNDS: u32 = 5;

/// Application state. Signals that worker threads update are thread-safe;
/// text being edited stays local.
#[derive(Clone, Copy)]
pub struct State {
    tab: RwSignal<String, LocalStorage>,
    frame: RwSignal<Option<Frame>>,
    /// The frames on the phone's network, as last looked for.
    found: RwSignal<Vec<Ipv4Addr>>,
    searching: RwSignal<bool>,
    /// The address of the frame used last, connected to without asking.
    known: RwSignal<Option<Ipv4Addr>>,
    /// The frame answered the last time it was asked.
    online: RwSignal<bool>,
    /// A frame is being asked.
    contacting: RwSignal<bool>,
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
            searching: RwSignal::new(false),
            known: RwSignal::new(None),
            online: RwSignal::new(false),
            contacting: RwSignal::new(false),
            find_status: RwSignal::new(String::new()),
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

/// Look for frames on the phone's network.
fn search(s: State) {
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

/// Look after the connection: every [`ROUND`], check on the frame in use, or
/// try the known one and look for others.
fn keep_connected(s: State, round: u32) {
    if s.contacting.get_untracked() || s.sending.get_untracked() {
        return;
    }
    let online = s.online.get_untracked();
    if online && round % CHECK_ROUNDS != 0 {
        return;
    }
    if let Some(frame) = s.frame.get_untracked().or(s.known.get_untracked().map(Frame::at)) {
        use_frame(s, frame);
    }
    if !online && !s.on_hotspot.get_untracked() {
        search(s);
    }
}

fn connection_line(s: State) -> &'static str {
    match (s.online.get(), s.frame.get(), s.known.get()) {
        (true, Some(frame), _) if frame.hotspot => "Connected to the frame's own network",
        (true, _, _) => "Connected over Wi-Fi",
        (false, None, None) => "Looking for your frame...",
        (false, _, _) => "Can't reach your frame",
    }
}

fn connection_detail(s: State) -> String {
    let status = s.find_status.get();
    if !status.is_empty() {
        return status;
    }
    match (s.online.get(), s.known.get()) {
        (true, _) => s.frame.get().map(|f| f.ip.to_string()).unwrap_or_default(),
        (false, Some(_)) => format!("Still trying. Is it on, and your {} on the same Wi-Fi?", platform::DEVICE),
        (false, None) => format!("Turn it on, with your {} on the same Wi-Fi.", platform::DEVICE),
    }
}

/// A card's heading with a button that opens and closes the rest of it.
#[component]
fn OpenRow(title: &'static str, open: RwSignal<bool, LocalStorage>) -> impl IntoView {
    view! {
        row(class = "setting") {
            text(class = "section-title") {{title}}
            spacer()
            Button(variant = ButtonVariant::Outline, on:click = move |_| open.update(|open| *open = !*open)) {
                {move || if open.get() { "Close" } else { "Open" }}
            }
        }
    }
}

#[component]
fn FindTab() -> impl IntoView {
    let s = State::current();
    let manual = move |_: &mut EventCx<'_, events::Click>| match s.manual_ip.get_untracked().trim().parse::<Ipv4Addr>() {
        Ok(ip) => use_frame(s, Frame::at(ip)),
        Err(_) => s.find_status.set("That is not an IPv4 address, like 192.168.1.20.".into()),
    };
    let set_up = move |_: &mut EventCx<'_, events::Click>| {
        s.find_status.set(if cfg!(target_os = "android") {
            "Joining the frame's network (confirm on the phone)...".into()
        } else {
            "Looking for the frame's network...".into()
        });
        join_then_use(s, Frame::hotspot());
    };
    // The frames to choose from: all but the one in use.
    let others = move || {
        let used = s.frame.get().filter(|_| s.online.get()).map(|f| f.ip);
        s.found.get().into_iter().filter(|&ip| Some(ip) != used).collect::<Vec<_>>()
    };
    let setting_up = RwSignal::new_local(s.known.with_untracked(Option::is_none));
    let details = RwSignal::new_local(false);
    view! {
        column(class = "stack") {
            column(class = "card", class:connected = move || s.online.get()) {
                text(class = "section-title") {{move || connection_line(s)}}
                text(class = "detail") {{move || connection_detail(s)}}
                if move || s.frame.get().is_some() {
                    text(class = "detail") {{move || update_line(s)}}
                }
                if move || s.update_progress.get().is_some() {
                    Progress(value = Signal::derive_local(move || s.update_progress.get().map(|v| v * 100.0)), max = 100.0, label = "Sending the update")
                }
                if move || can_install(s) {
                    Button(class = "wide", on:click = move |_| install(s)) {
                        {move || s.newest.get().map_or("Install".to_string(), |b| format!("Install build {}", b.number))}
                    }
                }
            }
            if move || s.on_hotspot.get() && s.online.get() {
                WifiCard()
            }
            if move || !others().is_empty() {
                column(class = "card") {
                    text(class = "section-title") {"Frames on your Wi-Fi"}
                    column(class = "list") {
                        for ip in move || others(), key = |ip: &Ipv4Addr| *ip {
                            row(class = "frame-row", on:click = move |_| use_frame(s, Frame::at(ip))) {
                                column(class = "frame-text") {
                                    text {"Kameno"}
                                    text(class = "muted") {{ip.to_string()}}
                                }
                                spacer()
                                text(class = "chevron") {"›"}
                            }
                        }
                    }
                }
            }
            column(class = "card") {
                OpenRow(title = "Set up a new frame", open = setting_up)
                if move || setting_up.get() {
                    text(class = "muted") {{if cfg!(target_os = "android") { "Plug the frame in and wait a minute. Tap below, let the phone join \"Kameno\", then pick your Wi-Fi from the list. Also for a frame that shows \"Not connected\"." } else { "Plug the frame in and wait a minute. Join the Wi-Fi \"Kameno\" on this computer, press below, then pick your Wi-Fi from the list. Also for a frame that shows \"Not connected\"." }}}
                    Button(on:click = set_up) {"Set up frame"}
                }
            }
            column(class = "card") {
                OpenRow(title = "Connection details", open = details)
                if move || details.get() {
                    text(class = "muted") {"The address the frame shows, if the app cannot find it."}
                    row(class = "actions") {
                        Input(value = s.manual_ip, label = "Frame address", placeholder = "192.168.1.20", class = "touch-input grow")
                        Button(variant = ButtonVariant::Outline, on:click = manual) {"Connect"}
                    }
                    Button(variant = ButtonVariant::Outline, on:click = move |_| search(s)) {
                        {move || if s.searching.get() { "Looking..." } else { "Look for other frames" }}
                    }
                }
            }
        }
    }
}

/// Join the frame's hotspot, then use `frame` once Android routes to it, to
/// give it the home Wi-Fi.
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

/// The frame joins `ssid`: back to the phone's own network, and find it
/// there.
fn find_after_joining(s: State, ssid: &str) {
    platform::leave_hotspot();
    s.on_hotspot.set(false);
    s.online.set(false);
    s.frame.set(None);
    s.found.set(Vec::new());
    s.find_status.set(format!("The frame joins {ssid}. With your {} on {ssid} too, the app finds it in a moment.", platform::DEVICE));
    s.tab.set("frame".into());
}

fn last_frame_file() -> std::path::PathBuf {
    platform::data_dir().join("last-frame")
}

fn remember(s: State, ip: Ipv4Addr) {
    if s.known.get_untracked() != Some(ip) {
        let _ = std::fs::write(last_frame_file(), ip.to_string());
        s.manual_ip.set(ip.to_string());
        s.known.set(Some(ip));
    }
}

/// Ask whether `frame` answers, and use it if so.
fn use_frame(s: State, frame: Frame) {
    s.contacting.set(true);
    let fresh = s.frame.get_untracked() != Some(frame);
    in_background(
        move || {
            let hello = Link::connect(frame.protocol()).and_then(|mut link| link.hello());
            if fresh && hello.is_ok() {
                let _ = http::tell_time(frame.http());
            }
            hello
        },
        move |hello| {
            s.contacting.set(false);
            match hello {
                Ok(hello) => {
                    s.online.set(true);
                    s.find_status.set(String::new());
                    s.frame_build.set(Some(hello.fw_version));
                    if s.frame.get_untracked() == Some(frame) {
                        return;
                    }
                    s.frame.set(Some(frame));
                    if !frame.hotspot {
                        remember(s, frame.ip);
                    }
                    s.settings.set(None);
                    s.photos.forget_frame();
                    s.games.forget_frame();
                    s.music.forget_frame();
                    s.recipes.forget_frame();
                    load_settings(s);
                    photos::refresh(s.photos, frame);
                    games::refresh(s.games, frame);
                    shelf::refresh(s.music, frame);
                    shelf::refresh(s.recipes, frame);
                }
                // Another frame was asked than the one in use.
                Err(e) if s.online.get_untracked() && s.frame.get_untracked() != Some(frame) => s.find_status.set(e),
                Err(_) => {
                    s.online.set(false);
                    if frame.hotspot && platform::vpn_active() {
                        s.find_status.set(
                            "Joined the frame's network, but a VPN (such as Tailscale) is carrying this app's traffic. \
                             Exclude Kameno in the VPN app's settings, or pause the VPN."
                                .into(),
                        );
                    }
                }
            }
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
        (None, _) | (_, None) => format!("Build {n} is ready. It installs once a frame is connected."),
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

/// Choose the Wi-Fi network the frame joins, from those it sees.
#[component]
fn WifiCard() -> impl IntoView {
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
    let send = move |name: String, secret: String| {
        let Some(frame) = s.frame.get_untracked() else { return };
        busy.set(true);
        s.sending.set(true);
        status.set(format!("The frame joins {name}..."));
        let (to, key) = (name.clone(), secret);
        in_background(
            move || join_network(frame, &to, &key),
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
    let typed = move || chosen.get().is_some_and(|(name, _)| name.is_empty());
    let locked = move || chosen.get().is_some_and(|(_, lock)| lock);
    view! {
        column(class = "card") {
            text(class = "section-title") {{move || match chosen.get() {
                Some((name, _)) if !name.is_empty() => format!("Join {name}"),
                _ => "Choose the frame's Wi-Fi".to_string(),
            }}}
            if move || chosen.get().is_none() {
                text(class = "muted") {"Pick your home Wi-Fi. The frame remembers the last five networks, so it also works where you take it."}
                column(class = "list") {
                    for network in move || networks.get(), key = |network: &(String, bool)| network.0.clone() {
                        row(class = "frame-row", on:click = { let network = network.clone(); move |_| choose(network.clone()) }) {
                            text {{network.0.clone()}}
                            spacer()
                            text(class = "muted") {{if network.1 { "" } else { "open" }}}
                            text(class = "chevron") {"›"}
                        }
                    }
                }
                Button(variant = ButtonVariant::Outline, on:click = move |_| choose((String::new(), true))) {"Another network"}
            } else {
                if move || typed() {
                    Input(value = ssid, label = "Network name", placeholder = "network name", class = "touch-input")
                }
                if move || locked() {
                    Input(value = password, label = "Password", placeholder = "password", class = "touch-input")
                }
                row(class = "actions") {
                    Button(disabled = Signal::derive_local(move || busy.get()), on:click = move |_| {
                        let name = ssid.get_untracked();
                        if name.is_empty() {
                            status.set("Type the network's name.".into());
                        } else {
                            send(name, password.get_untracked());
                        }
                    }) {"Join"}
                    Button(variant = ButtonVariant::Outline, disabled = Signal::derive_local(move || busy.get()), on:click = move |_| chosen.set(None)) {"Back"}
                }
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
    if let Some(ip) = std::fs::read_to_string(last_frame_file()).ok().and_then(|line| line.trim().parse().ok()) {
        remember(s, ip);
    }
    let ui = ui();
    platform::on_shared(move |shared| {
        ui.post(move || match shared {
            Ok(platform::Shared::Text(text)) => {
                s.tab.set("recipes".into());
                recipes::import(s, s.recipes, text);
            }
            Ok(platform::Shared::Files(files)) => {
                s.tab.set("photos".into());
                photos::shared(s.photos, Ok(files));
            }
            Err(e) => photos::shared(s.photos, Err(e)),
        })
    });
    keep_connected(s, 0);
    let mut round = 0;
    let rounds = set_interval(ROUND, move || {
        round += 1;
        keep_connected(s, round);
    });
    on_cleanup_local(move || drop(rounds));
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
    #[cfg(not(target_os = "android"))]
    let fonts = Fonts::system();
    #[cfg(target_os = "android")]
    let fonts = Fonts::shipped_only();
    #[cfg(target_os = "android")]
    for file in ["/system/fonts/Roboto-Regular.ttf", "/system/fonts/NotoSans-Regular.ttf"] {
        if let Ok(bytes) = std::fs::read(file) {
            let _ = fonts.register(std::sync::Arc::new(bytes), Some("Body"));
            break;
        }
    }
    app()
        .with_title("Kameno")
        .with_application_id("dev.kameno.companion")
        .with_size(900.0, 860.0)
        .with_min_size(420.0, 560.0)
        .with_fonts(fonts)
        .with_stylesheet(STYLE)
        .with_context(|| provide_local_context(State::new()))
        .run_on(driver, || view! { App() })
        .expect("the app runs");
}
