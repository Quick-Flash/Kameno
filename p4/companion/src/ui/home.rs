/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Home: the frame as it looks now, what is changed most (brightness,
//! volume, the music), and the ways to send something.

use std::time::Duration;

use zgui::prelude::*;
use zgui::reactive::RenderEffect;
use zgui_ui::prelude::*;

use super::library::{self, CoverProps, GameCardProps, song};
use super::parts::*;
use super::photos::{ThumbProps, frame_thumb, is_video};
use super::settings::{self, FrameChoicesProps, save, value};
use super::{Over, State, icons, in_background, platform};
use crate::core::{http, list, photo};

/// Have the frame do `what` ([`http::command`]).
pub fn do_now(s: State, what: String) {
    let Some(frame) = s.frame.get_untracked() else { return };
    in_background(
        move || http::command(frame.http(), &what),
        move |result| match result {
            Ok(now) => s.now.set(Some(now)),
            Err(e) => s.status.set(e),
        },
    );
}

/// Where the frame's photo `name` is kept in its full size.
pub fn large_file(name: &str) -> std::path::PathBuf {
    frame_thumb(name).with_extension("jpg")
}

/// A photo in the frame's own shape. `large`: its full size is fetched.
#[component]
pub fn FrameView(name: Signal<Option<String>, LocalStorage>, #[prop(default = false)] large: bool, #[prop(optional)] children: Option<Children>) -> impl IntoView {
    let s = State::current();
    let arrived = RwSignal::new(0u32);
    let fetching = RenderEffect::new(move |_| {
        let (Some(name), Some(frame), true) = (name.get(), s.frame.get_untracked(), large) else { return };
        let to = large_file(&name);
        if is_video(&name) || to.exists() {
            return;
        }
        in_background(
            move || {
                let jpeg = http::photo(frame.http(), &name)?;
                photo::open(&name, &jpeg)?;
                if let Some(dir) = to.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                std::fs::write(&to, jpeg).map_err(|e| e.to_string())
            },
            move |kept: Result<(), String>| if kept.is_ok() { arrived.update(|n| *n += 1) },
        );
    });
    on_cleanup_local(move || drop(fetching));
    let file = move || {
        arrived.track();
        name.get().map(|n| large_file(&n)).filter(|f| f.exists()).map(|f| f.to_string_lossy().into_owned())
    };
    view! {
        box(class = "frame") {
            if move || file().is_some() {
                image(class = "fill", src = file)
            } else {
                Thumb(name = name)
            }
            {children.map(|c| c.into_view_once())}
        }
    }
}

/// A slider that keeps setting `id` of the frame: sent when it rests.
#[component]
pub fn SettingSlider(icon: &'static str, setting: &'static str, label: &'static str, #[prop(default = 0.0)] min: f64) -> impl IntoView {
    let s = State::current();
    let at = RwSignal::new_local(0.0);
    // Dropped, so not run, when it moves again.
    let resting = StoredValue::new_local(None::<zgui::view::TimeoutHandle>);
    let follow = RenderEffect::new(move |_| {
        if let Some(v) = value(s, setting).and_then(|v| v.parse::<f64>().ok()) {
            at.set(v);
        }
    });
    on_cleanup_local(move || drop(follow));
    let moved = move |v: f64| {
        at.set(v);
        resting.set_value(Some(set_timeout(Duration::from_millis(150), move || save(s, setting, v.round().to_string()))));
    };
    view! {
        row(class = "slider") {
            Icon(d = icon, size = 22)
            Slider(value = Binding::controlled(Signal::derive_local(move || at.get()), moved), min = min, max = 100.0, label = label)
        }
    }
}

/// The song, with play, pause and skip; without them on older firmware.
#[component]
pub fn Player() -> impl IntoView {
    let s = State::current();
    let name = Signal::derive_local(move || s.now.with(|now| now.as_ref().map(|now| now.song.clone()).unwrap_or_default()));
    let playing = move || s.now.with(|now| now.as_ref().is_some_and(|now| now.playing));
    let sub = move || {
        let artist = song(&name.get()).1;
        let playlist = s.now.with(|now| now.as_ref().map(|now| list::title(&now.playlist).to_string()).unwrap_or_default());
        if artist.is_empty() { playlist } else { artist }
    };
    view! {
        if move || !name.with(String::is_empty) {
            row(class = "card player") {
                box(class = "art") { Icon(d = icons::MUSIC, size = 26) }
                column(class = "grow") {
                    text(class = "strong") {{move || song(&name.get()).0}}
                    text(class = "dim") {{sub}}
                }
                Round(
                    class = "go",
                    icon = Signal::derive_local(move || if playing() { icons::PAUSE } else { icons::PLAY }),
                    label = "Play or pause",
                    on:click = move |_| do_now(s, "pause".into())
                )
                Round(icon = icons::SKIP, label = "Next song", size = 22, on:click = move |_| do_now(s, "song-next".into()))
            }
        }
    }
}

#[component]
fn SendTile(icon: &'static str, colour: &'static str, name: &'static str, text: &'static str, #[prop(attrs)] attrs: Attrs) -> impl IntoView {
    view! {
        Tap(class = "tile", {..attrs}) {
            Tint(icon = icon, colour = colour)
            text(class = "strong") {{name}}
            text(class = "dim") {{text}}
        }
    }
}

/// What to call the frame.
pub fn frame_name(s: State) -> String {
    value(s, "frame_name").filter(|n| !n.is_empty()).unwrap_or_else(|| "Kameno".into())
}

fn connection(s: State) -> &'static str {
    match (s.online.get(), s.known.get(), s.asleep.get()) {
        (_, _, true) => "Asleep. Tap its screen to wake it",
        (true, ..) if s.frame.get().is_some_and(|f| f.hotspot) => "Connected to its own network",
        (true, ..) => "Connected",
        (false, ..) if s.found.with(|ips| !ips.is_empty()) => "Choose a frame",
        (false, None, _) => "Looking for your frame...",
        (false, Some(_), _) => "Can't reach it. Is it on?",
    }
}

/// Present once the tour was opened.
fn toured_file() -> std::path::PathBuf {
    platform::data_dir().join("toured")
}

/// The video of what Kameno does: on top of Home until it was opened once.
#[component]
fn TourCard(toured: RwSignal<bool>) -> impl IntoView {
    let watch = move |_: &mut EventCx<'_, events::Click>| {
        platform::open_url(settings::TOUR);
        let _ = std::fs::write(toured_file(), "");
        toured.set(true);
    };
    view! {
        column(class = "card list") {
            OptionRow(icon = icons::PLAY, colour = "blue", title = "Watch the tour", text = "Everything it does, in a 2 minute video", on:click = watch)
        }
    }
}

#[component]
pub fn HomePage() -> impl IntoView {
    let s = State::current();
    let toured = RwSignal::new(toured_file().exists());
    let part = move |of: fn(&http::Now) -> &String| s.now.with(|now| now.as_ref().map(|now| of(now).clone()).unwrap_or_default());
    let showing = Signal::derive_local(move || Some(part(|n| &n.showing)).filter(|n| !n.is_empty()));
    let game = Signal::derive_local(move || part(|n| &n.game));
    let album = move || match part(|n| &n.album) {
        a if a.is_empty() => "All photos".to_string(),
        a => list::title(&a).to_string(),
    };
    let new = move || s.now.with(Option::is_some);
    let sleep = move |_: &mut EventCx<'_, events::Click>| {
        s.asleep.set(true);
        do_now(s, "sleep".into());
    };
    let dark = move || s.asleep.get() || !s.online.get();
    let glow = move || {
        let level = value(s, "backlight").and_then(|v| v.parse::<f64>().ok()).unwrap_or(80.0);
        Some(format!("brightness({:.2})", 0.45 + level / 100.0 * 0.55))
    };
    view! {
        column(class = "page") {
            row(class = "top") {
                column(class = "grow") {
                    text(class = "title") {{move || frame_name(s)}}
                    row(class = "online", class:away = dark) {
                        box(class = "dot")
                        text(class = "dim") {{move || connection(s)}}
                    }
                }
                if move || s.online.get() && value(s, "frame_name").is_some() {
                    Round(icon = icons::PEN, label = "Rename frame", on:click = move |_| settings::rename_frame(s))
                }
                if move || new() && s.online.get() && !s.asleep.get() {
                    Round(icon = icons::MOON, label = "Put the frame to sleep", on:click = sleep)
                }
                Round(icon = icons::GEAR, label = "Settings", on:click = move |_| s.over.set(Over::Settings))
            }
            column(class = "body") {
                if move || !s.online.get() && s.frame.get().is_some() && s.over.get() == Over::Nothing {
                    FrameChoices()
                }
                if move || settings::update_ready(s) {
                    column(class = "card list") {
                        OptionRow(icon = icons::UP, colour = "mint", title = "Update ready", text = "Install it in Settings", on:click = move |_| s.over.set(Over::Settings))
                    }
                }
                if move || !toured.get() {
                    TourCard(toured = toured)
                }
                if move || s.frame.get().is_none() {
                    NoFrame(text = "Plug your frame in. On the same Wi-Fi, the app finds it by itself.")
                } else {
                    // What is on it: today's firmware cannot say.
                    if move || new() {
                        box(class = "live-frame", class:off = dark, style:filter = glow) {
                            if move || !game.with(String::is_empty) {
                                box(class = "frame") { box(class = "playing") { Cover(name = game) } }
                            } else {
                                FrameView(name = showing, large = true) {
                                    column(class = "clock") {
                                        text(class = "big") {{move || part(|n| &n.clock)}}
                                        text {{move || part(|n| &n.date)}}
                                    }
                                    text(class = "weather big") {{move || part(|n| &n.weather)}}
                                }
                            }
                        }
                        if move || game.with(String::is_empty) {
                            row(class = "row") {
                                text(class = "grow") {{move || format!("On the frame: {}", album())}}
                                Round(icon = icons::BACK, size = 20, class = "small", label = "Previous photo", on:click = move |_| do_now(s, "previous".into()))
                                Round(icon = icons::NEXT, size = 20, class = "small", label = "Next photo", on:click = move |_| do_now(s, "next".into()))
                            }
                        } else {
                            GameCard()
                        }
                    }
                    if move || s.settings.with(Option::is_some) {
                        column(class = "card pair") {
                            SettingSlider(icon = icons::SUN, setting = "backlight", label = "Brightness", min = 5.0)
                            SettingSlider(icon = icons::VOL, setting = "volume", label = "Volume")
                        }
                    }
                    Player()
                    text(class = "h2") {"Send something"}
                    row(class = "tiles") {
                        SendTile(icon = icons::PHOTO, colour = "blue", name = "Photos", text = "and videos", on:click = move |_| s.photos.adding.set(true))
                        SendTile(icon = icons::RECIPE, colour = "green", name = "Recipe", text = "link or card", on:click = move |_| s.recipes.adding.set(true))
                        SendTile(icon = icons::MUSIC, colour = "mint", name = "Music", text = "MP3s", on:click = move |_| library::choose_files(s, s.music))
                        SendTile(icon = icons::GAME, colour = "red", name = "Game", text = "ROM files", on:click = move |_| library::choose_files(s, s.games))
                    }
                }
                if move || toured.get() {
                    TourCard(toured = toured)
                }
                box(class = "gap low")
            }
        }
    }
}
