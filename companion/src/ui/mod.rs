/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The app's zgui interface: Home, Photos, Music, Recipes and Games, with
//! Settings and the first setup over them. Network work runs on worker
//! threads and posts results back to the UI thread (`ui().post`).

mod groups;
mod home;
mod icons;
#[cfg(target_os = "android")]
pub mod installer;
mod library;
mod look;
mod parts;
mod outbox;
mod photos;
pub mod platform;
mod recipes;
mod settings;

use std::cell::RefCell;
use std::net::Ipv4Addr;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use zgui::prelude::*;
use zgui::reactive::RenderEffect;
use zgui::vocab::{Key, NamedKey};
use zgui_ui_tokens::prelude::*;

use crate::core::link::{Link, Settings};
use crate::core::{Frame, http, update};
use home::HomePageProps;
use library::LibraryPageProps;
use parts::*;
use photos::{AddSheetProps, FittingProps, PhotosPageProps};
use recipes::{AddRecipeSheetProps, PictureSheetProps, RecipePagesProps, RecipesPageProps};
use settings::{SettingsPageProps, SetupPageProps};

/// How often the app looks after its connection, and how many of those
/// rounds pass between checks that a connected frame still answers.
const ROUND: Duration = Duration::from_secs(3);
const CHECK_ROUNDS: u32 = 5;
/// How many rounds a message stays.
const MESSAGE_ROUNDS: u32 = 3;
/// How old the last look for an update may get. The site's answers are kept
/// as long on the way here. By the clock: a phone may hold the app for days.
const CHECK_EVERY: Duration = Duration::from_secs(600);

/// The tabs at the bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Home,
    Photos,
    Music,
    Recipes,
    Games,
}

/// What covers the tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    Nothing,
    Settings,
    Setup,
}

/// Application state. Signals that worker threads update are thread-safe;
/// text being edited stays local.
#[derive(Clone, Copy)]
pub struct State {
    tab: RwSignal<Tab>,
    over: RwSignal<Over>,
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
    /// It was put to sleep from here and has not answered since.
    asleep: RwSignal<bool>,
    find_status: RwSignal<String>,
    on_hotspot: RwSignal<bool>,
    /// The Wi-Fi network a new frame was just given.
    joined: RwSignal<Option<String>>,
    /// An upload or delete is running; others wait.
    sending: RwSignal<bool>,
    /// What the app does or did last, for the person.
    status: RwSignal<String>,
    /// 0..=1 while something takes long.
    progress: RwSignal<Option<f64>>,
    pending: RwSignal<Vec<String>>,
    /// What the frame does; `None` when its firmware cannot tell.
    now: RwSignal<Option<http::Now>>,
    settings: RwSignal<Option<Settings>>,
    photos: photos::Photos,
    games: library::Library,
    music: library::Library,
    recipes: recipes::Recipes,
    /// The newest published build, downloaded at start.
    newest: RwSignal<Option<Arc<update::Build>>>,
    /// The newest published app.
    newest_app: RwSignal<Option<update::App>>,
    /// It is being looked for.
    checking: RwSignal<bool>,
    /// Build the selected frame reported (0: a local build).
    frame_build: RwSignal<Option<u32>>,
    /// Light or dark, or as the device is.
    look: RwSignal<ColorScheme, LocalStorage>,
    /// The questions over a screen: delete this, and what name.
    ask: RwSignal<Option<parts::Ask>, LocalStorage>,
    asking: RwSignal<bool, LocalStorage>,
    naming: RwSignal<Option<parts::Naming>, LocalStorage>,
    naming_open: RwSignal<bool, LocalStorage>,
    typed: RwSignal<String, LocalStorage>,
}

impl State {
    fn new() -> Self {
        State {
            tab: RwSignal::new(Tab::Home),
            over: RwSignal::new(Over::Nothing),
            frame: RwSignal::new(None),
            found: RwSignal::new(Vec::new()),
            searching: RwSignal::new(false),
            known: RwSignal::new(None),
            online: RwSignal::new(false),
            contacting: RwSignal::new(false),
            asleep: RwSignal::new(false),
            find_status: RwSignal::new(String::new()),
            on_hotspot: RwSignal::new(false),
            joined: RwSignal::new(None),
            sending: RwSignal::new(false),
            status: RwSignal::new(String::new()),
            progress: RwSignal::new(None),
            pending: RwSignal::new(crate::core::pending::list(&outbox::root()).unwrap_or_default()),
            now: RwSignal::new(None),
            settings: RwSignal::new(None),
            photos: photos::Photos::new(),
            games: library::Library::new(&library::GAMES),
            music: library::Library::new(&library::MUSIC),
            recipes: recipes::Recipes::new(),
            newest: RwSignal::new(None),
            newest_app: RwSignal::new(None),
            checking: RwSignal::new(false),
            frame_build: RwSignal::new(None),
            look: RwSignal::new_local(ColorScheme::System),
            ask: RwSignal::new_local(None),
            asking: RwSignal::new_local(false),
            naming: RwSignal::new_local(None),
            naming_open: RwSignal::new_local(false),
            typed: RwSignal::new_local(String::new()),
        }
    }

    fn current() -> Self {
        use_local_context().expect("the app provides its state")
    }

    /// Ask what the frame does just now.
    fn ask_now(self) {
        let Some(frame) = self.frame.get_untracked() else { return };
        in_background(
            move || http::now(frame.http()),
            move |now| if let Ok(now) = now && self.frame.get_untracked() == Some(frame) && self.now.get_untracked() != now {
                self.now.set(now);
            },
        );
    }

    /// Open the first setup.
    fn set_up(self) {
        self.find_status.set(String::new());
        self.over.set(Over::Setup);
    }

    /// Whether a page covers the tab, so the tabs at the bottom go.
    fn deep(self) -> bool {
        self.over.get() != Over::Nothing || self.photos.items_open() || match self.tab.get() {
            Tab::Photos => self.photos.deep(),
            Tab::Games => self.games.deep(),
            Tab::Music => self.music.deep(),
            _ => false,
        } || self.recipes.deep()
    }

    /// One page back. False on Home: then the app is left.
    fn back(self) -> bool {
        if self.over.get_untracked() != Over::Nothing {
            self.over.set(Over::Nothing);
            return true;
        }
        let page = self.recipes.back() || match self.tab.get_untracked() {
            _ if self.photos.items_open() => self.photos.back(),
            Tab::Photos => self.photos.back(),
            Tab::Games => self.games.back(),
            Tab::Music => self.music.back(),
            _ => false,
        };
        if !page && self.tab.get_untracked() != Tab::Home {
            self.tab.set(Tab::Home);
            return true;
        }
        page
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

/// Look after the connection: every [`ROUND`], check on the frame in use and
/// what it does, or try the known one and look for others.
fn keep_connected(s: State, round: u32) {
    if s.contacting.get_untracked() || s.sending.get_untracked() {
        return;
    }
    let online = s.online.get_untracked();
    if online && !round.is_multiple_of(CHECK_ROUNDS) {
        // Older firmware is asked once.
        if s.now.with_untracked(Option::is_some) {
            s.ask_now();
        }
        return;
    }
    if let Some(frame) = s.frame.get_untracked().or(s.known.get_untracked().map(Frame::at)) {
        use_frame(s, frame);
    }
    if !online && !s.on_hotspot.get_untracked() {
        settings::search(s);
    }
}

fn last_frame_file() -> std::path::PathBuf {
    platform::data_dir().join("last-frame")
}

fn remember(s: State, ip: Ipv4Addr) {
    if s.known.get_untracked() != Some(ip) {
        let _ = std::fs::write(last_frame_file(), ip.to_string());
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
                    let back = !s.online.get_untracked();
                    s.online.set(true);
                    s.asleep.set(false);
                    s.find_status.set(String::new());
                    let other_build = s.frame_build.get_untracked() != Some(hello.fw_version);
                    s.frame_build.set(Some(hello.fw_version));
                    if fresh || back || other_build {
                        s.now.set(None);
                    }
                    if !fresh {
                        if back || other_build || s.now.with_untracked(Option::is_some) {
                            s.ask_now();
                        }
                        // Another build may have other settings.
                        if other_build || s.settings.with_untracked(Option::is_none) {
                            settings::load(s);
                        }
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
                    s.ask_now();
                    settings::load(s);
                    photos::refresh(s, frame);
                    library::refresh(s, s.games, frame);
                    library::refresh(s, s.music, frame);
                    recipes::refresh(s, frame);
                }
                // Another frame was asked than the one in use.
                Err(e) if s.online.get_untracked() && s.frame.get_untracked() != Some(frame) => s.status.set(e),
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

#[component]
fn NavTab(tab: Tab, icon: &'static str, name: &'static str) -> impl IntoView {
    let s = State::current();
    view! {
        Tap(class = "navtab", class:on = move || s.tab.get() == tab, on:click = move |_| s.tab.set(tab)) {
            box(class = "pill") { Icon(d = icon) }
            text {{name}}
        }
    }
}

#[component]
pub fn App() -> impl IntoView {
    let s = State::current();
    look::follow(s);
    settings::check_for_update(s);
    match std::fs::read_to_string(last_frame_file()).ok().and_then(|line| line.trim().parse().ok()) {
        Some(ip) => remember(s, ip),
        None => s.set_up(),
    }
    let ui = ui();
    platform::on_shared(move |shared| {
        ui.post(move || match shared {
            Ok(platform::Shared::Text(text)) => {
                s.over.set(Over::Nothing);
                s.tab.set(Tab::Recipes);
                recipes::import(s, text);
            }
            Ok(platform::Shared::Files(files)) => {
                s.over.set(Over::Nothing);
                photos::shared(s, Ok(files));
            }
            Err(e) => photos::shared(s, Err(e)),
        })
    });
    keep_connected(s, 0);
    let mut round = 0;
    let mut said = (String::new(), 0);
    let mut checked = SystemTime::now();
    let rounds = set_interval(ROUND, move || {
        round += 1;
        keep_connected(s, round);
        if checked.elapsed().map_or(true, |age| age >= CHECK_EVERY) && !s.sending.get_untracked() {
            checked = SystemTime::now();
            settings::check_for_update(s);
        }
        // A message goes by itself, once nothing runs.
        let status = s.status.get_untracked();
        if status != said.0 || s.sending.get_untracked() {
            said = (status, round);
        } else if !status.is_empty() && round - said.1 >= MESSAGE_ROUNDS {
            s.status.set(String::new());
        }
    });
    on_cleanup_local(move || drop(rounds));
    // The phone's Back goes one page back before it leaves the app.
    let root = NodeRef::new();
    let heard: Rc<RefCell<Option<ListenerGuard>>> = Rc::default();
    let listening = {
        let heard = Rc::clone(&heard);
        RenderEffect::new(move |_| {
            if root.get().is_none() || heard.borrow().is_some() {
                return;
            }
            let Some(window) = root.window_root() else { return };
            *heard.borrow_mut() = window.listen(events::KEY_DOWN, ListenerOptions::default(), move |ev: &mut EventCx<'_, events::KeyDown>| {
                if matches!(ev.key, Key::Named(NamedKey::BrowserBack | NamedKey::Escape)) && s.back() {
                    ev.prevent_default();
                }
            });
        })
    };
    on_cleanup_local(move || drop((listening, heard)));
    view! {
        ThemeProvider(scheme = s.look) {
            column(class = "app", node_ref = root) {
                box(class = "pages") {
                    if move || s.tab.get() == Tab::Home { HomePage() }
                    if move || s.tab.get() == Tab::Photos { PhotosPage() }
                    if move || s.tab.get() == Tab::Music { LibraryPage(m = s.music) }
                    if move || s.tab.get() == Tab::Recipes { RecipesPage() }
                    if move || s.tab.get() == Tab::Games { LibraryPage(m = s.games) }
                    RecipePages()
                    Fitting()
                    if move || s.over.get() == Over::Settings { SettingsPage() }
                    if move || s.over.get() == Over::Setup { SetupPage() }
                    StatusBar()
                }
                if move || !s.deep() {
                    row(class = "nav") {
                        NavTab(tab = Tab::Home, icon = icons::HOME, name = "Home")
                        NavTab(tab = Tab::Photos, icon = icons::PHOTO, name = "Photos")
                        NavTab(tab = Tab::Music, icon = icons::MUSIC, name = "Music")
                        NavTab(tab = Tab::Recipes, icon = icons::RECIPE, name = "Recipes")
                        NavTab(tab = Tab::Games, icon = icons::GAME, name = "Games")
                    }
                }
                AddSheet()
                AddRecipeSheet()
                PictureSheet()
                NameDialog()
                DeleteDialog()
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
        .with_min_size(360.0, 560.0)
        .with_fonts(fonts)
        .with_stylesheet(STYLE)
        .with_context(|| provide_local_context(State::new()))
        .run_on(driver, || view! { App() })
        .expect("the app runs");
}
