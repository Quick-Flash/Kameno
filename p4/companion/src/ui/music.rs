/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Music tab: send MP3s to the frame's player, delete the ones it has.

use zgui::prelude::*;
use zgui_ui::prelude::*;

use super::games::{size_text, title};
use super::platform::{self, Picked};
use super::{State, in_background};
use crate::core::link::{FileInfo, Link};
use crate::core::{FileKind, Frame, http};

/// The frame's music folder.
const FOLDER: &str = "MUSIC";
/// The largest MP3 the frame takes.
const LIMIT_MB: usize = 64;

#[derive(Clone, Copy)]
pub struct Music {
    /// Tracks on the frame; `None` until listed.
    tracks: RwSignal<Option<Vec<FileInfo>>>,
    status: RwSignal<String>,
    /// 0..=1 while sending.
    progress: RwSignal<Option<f64>>,
}

impl Music {
    pub(super) fn new() -> Self {
        Music { tracks: RwSignal::new(None), status: RwSignal::new(String::new()), progress: RwSignal::new(None) }
    }

    pub fn forget_frame(self) {
        self.tracks.set(None);
        self.status.set(String::new());
    }
}

fn check(name: &str, bytes: &[u8]) -> Result<(), String> {
    if FileKind::of(name) != Some(FileKind::Music) {
        return Err("not an MP3".into());
    }
    if bytes.len() > LIMIT_MB * 1024 * 1024 {
        return Err(format!("larger than the {LIMIT_MB} MB the frame takes"));
    }
    Ok(())
}

/// List the frame's tracks, in the order it plays them.
pub fn refresh(m: Music, frame: Frame) {
    in_background(
        move || Link::connect(frame.protocol()).and_then(|mut link| link.list(FOLDER)),
        move |result| match result {
            Ok(files) => {
                let mut tracks: Vec<_> = files.into_iter().filter(|f| FileKind::of(&f.name) == Some(FileKind::Music)).collect();
                tracks.sort_by_key(|f| f.name.to_ascii_lowercase());
                m.tracks.set(Some(tracks));
            }
            // No folder yet: no music.
            Err(_) => m.tracks.set(Some(Vec::new())),
        },
    );
}

fn send(s: State, m: Music, frame: Frame, files: Vec<Picked>) {
    let total = files.len();
    s.sending.set(true);
    m.progress.set(Some(0.0));
    let ui = ui();
    std::thread::spawn(move || {
        let mut failures = Vec::new();
        for (n, file) in files.into_iter().enumerate() {
            let name = file.name.clone();
            ui.post({
                let name = name.clone();
                move || m.status.set(format!("Sending {name}..."))
            });
            let progress_ui = ui.clone();
            let size = file.bytes.len().max(1) as f64;
            let result = check(&name, &file.bytes).and_then(|()| {
                let reply = http::upload(frame.http(), &name, &file.bytes, move |done| {
                    let part = (n as f64 + done as f64 / size) / total as f64;
                    progress_ui.post(move || m.progress.set(Some(part)));
                })?;
                if reply.ok() { Ok(()) } else { Err(reply.body) }
            });
            if let Err(e) = result {
                failures.push(format!("{name}: {e}"));
            }
        }
        ui.post(move || {
            s.sending.set(false);
            m.progress.set(None);
            m.status.set(match (total - failures.len(), failures.is_empty()) {
                (1, true) => "Sent the track.".into(),
                (n, true) => format!("Sent {n} tracks."),
                (_, false) => failures.join("\n"),
            });
            refresh(m, frame);
        });
    });
}

fn delete(s: State, m: Music, frame: Frame, name: String) {
    s.sending.set(true);
    in_background(
        {
            let name = name.clone();
            move || Link::connect(frame.protocol()).and_then(|mut link| link.delete(&format!("{FOLDER}/{name}")))
        },
        move |result| {
            s.sending.set(false);
            match result {
                Ok(()) => m.status.set(format!("Deleted {}.", title(&name))),
                Err(e) => m.status.set(format!("{}: {e}", title(&name))),
            }
            refresh(m, frame);
        },
    );
}

#[component]
fn TrackRow(track: FileInfo) -> impl IntoView {
    let s = State::current();
    let m = s.music;
    let name = RwSignal::new_local(track.name.clone());
    let on_delete = move |_: &mut EventCx<'_, events::Click>| {
        if let Some(frame) = s.frame.get_untracked() {
            delete(s, m, frame, name.get_untracked());
        }
    };
    let busy = Signal::derive_local(move || s.sending.get());
    view! {
        row(class = "rom-row") {
            column(class = "rom-text") {
                text(class = "rom-name") {{title(&track.name)}}
                text(class = "muted") {{size_text(track.size)}}
            }
            AlertDialog {
                AlertDialogTrigger(variant = ButtonVariant::Ghost, size = ButtonSize::Sm) {"Delete"}
                AlertDialogContent {
                    AlertDialogHeader {
                        AlertDialogTitle {{move || format!("Delete {}?", title(&name.get()))}}
                        AlertDialogDescription {"The track is removed from the frame's SD card."}
                    }
                    AlertDialogFooter {
                        AlertDialogCancel {"Keep"}
                        AlertDialogAction(variant = ButtonVariant::Destructive, disabled = busy, on:click = on_delete) {"Delete"}
                    }
                }
            }
        }
    }
}

#[component]
pub fn MusicTab() -> impl IntoView {
    let s = State::current();
    let m = s.music;
    let choose = move |_: &mut EventCx<'_, events::Click>| {
        let Some(frame) = s.frame.get_untracked() else { return };
        let ui = ui();
        platform::pick("audio/mpeg", move |picked| {
            ui.post(move || match picked {
                Err(e) => m.status.set(e),
                Ok(files) if files.is_empty() => {}
                Ok(files) => send(s, m, frame, files),
            });
        });
    };
    view! {
        column(class = "stack") {
            if move || s.frame.get().is_none() {
                column(class = "card") {
                    text(class = "section-title") {"Music"}
                    text(class = "muted") {"Connect to a frame to send it music."}
                    Button(class = "wide", on:click = move |_| s.tab.set("frame".into())) {"Find a frame"}
                }
            } else {
                column(class = "card") {
                    text(class = "section-title") {"Add music"}
                    text(class = "muted") {"MP3s play on the frame while photos or menus are showing. Tap a photo on the frame for the controls."}
                    if move || m.progress.get().is_some() {
                        Progress(value = Signal::derive_local(move || m.progress.get().map(|v| v * 100.0)), max = 100.0, label = "Sending music")
                    }
                    if move || !m.status.get().is_empty() {
                        text(class = "muted") {{move || m.status.get()}}
                    }
                    Button(class = "wide", disabled = Signal::derive_local(move || s.sending.get()), on:click = choose) {"Choose MP3s"}
                }
                column(class = "card") {
                    row(class = "card-head") {
                        text(class = "section-title") {"On the frame"}
                        spacer()
                        Button(variant = ButtonVariant::Ghost, size = ButtonSize::Sm, on:click = move |_| {
                            if let Some(frame) = s.frame.get_untracked() { refresh(m, frame) }
                        }) {"Refresh"}
                    }
                    if move || m.tracks.with(|t| t.as_ref().is_some_and(Vec::is_empty)) {
                        text(class = "muted") {"No music yet."}
                    }
                    column(class = "list") {
                        for track in move || m.tracks.get().unwrap_or_default(), key = |t: &FileInfo| (t.name.clone(), t.size) {
                            TrackRow(track = track)
                        }
                    }
                }
            }
        }
    }
}
