/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A tab of the frame's files of one kind in one folder: the Music tab
//! (MP3s for its player) and the Recipes tab (`.txt` recipes). Send them,
//! delete the ones it has. Songs go in playlists (`.m3u` files, a song in
//! as many as you like); recipes are written and changed here, with their
//! tags and pictures.

use std::sync::Arc;

use zgui::prelude::*;
use zgui_ui::prelude::*;

use super::choice::{self, Choice, ChoiceRowProps};
use super::games::{size_text, title};
use super::platform::{self, Picked};
use super::recipes::{RecipeEditorProps, RecipeStartProps, open_recipe};
use super::{State, in_background};
use crate::core::link::{FileInfo, Link};
use crate::core::recipe::Recipe;
use crate::core::{FileKind, Frame, http, list};

/// What a tab holds, and its words.
pub struct Spec {
    /// The frame's folder.
    pub(super) folder: &'static str,
    kind: FileKind,
    /// For the file picker.
    mime: &'static str,
    /// The largest file the frame takes, bytes.
    limit: usize,
    limit_text: &'static str,
    /// "not an MP3".
    wrong_kind: &'static str,
    /// "track", "tracks".
    one: &'static str,
    many: &'static str,
    heading: &'static str,
    pub(super) add: &'static str,
    pub(super) blurb: &'static str,
    pub(super) choose: &'static str,
    empty: &'static str,
    no_frame: &'static str,
}

pub const MUSIC: Spec = Spec {
    folder: "MUSIC",
    kind: FileKind::Music,
    mime: "audio/mpeg",
    limit: 64 * 1024 * 1024,
    limit_text: "64 MB",
    wrong_kind: "not an MP3",
    one: "track",
    many: "tracks",
    heading: "Music",
    add: "Add music",
    blurb: "MP3s play on the frame while photos or menus are showing. Tap a photo on the frame for the controls.",
    choose: "Choose MP3s",
    empty: "No music yet.",
    no_frame: "Connect to a frame to send it music.",
};

pub const RECIPES: Spec = Spec {
    folder: "RECIPES",
    kind: FileKind::Recipe,
    mime: "text/plain",
    limit: 16 * 1024,
    limit_text: "16 KB",
    wrong_kind: "not a .txt file",
    one: "recipe",
    many: "recipes",
    heading: "Recipes",
    add: "Add a recipe",
    blurb: "Paste a link to a recipe, or the whole recipe as text. It is sorted into ingredients and steps for you to check.",
    choose: "Send recipe files",
    empty: "No recipes yet.",
    no_frame: "Connect to a frame to send it recipes.",
};

/// A picture not sent yet, made for the frame's screen.
#[derive(Clone)]
pub struct Waiting {
    pub name: String,
    pub jpeg: Arc<Vec<u8>>,
}

/// A photo a recipe was read from: a file, and its width over its height.
#[derive(Clone, PartialEq)]
pub struct Scan {
    pub file: String,
    pub ratio: f32,
}

#[derive(Clone, Copy)]
pub struct Shelf {
    pub(super) spec: &'static Spec,
    /// Files on the frame; `None` until listed.
    pub(super) tracks: RwSignal<Option<Vec<FileInfo>>>,
    pub(super) status: RwSignal<String>,
    /// 0..=1 while sending.
    pub(super) progress: RwSignal<Option<f64>>,
    /// The recipe being written: its file on the frame ("" for a new one).
    pub(super) editing: RwSignal<Option<String>>,
    pub(super) title: RwSignal<String>,
    pub(super) tags: RwSignal<String>,
    pub(super) notes: RwSignal<String>,
    pub(super) ingredients: RwSignal<String>,
    pub(super) steps: RwSignal<String>,
    /// Recipes: the pictures in the folder (`<recipe>.jpg`, `<recipe>_2.jpg`).
    pub(super) pictures: RwSignal<Vec<String>>,
    /// Pictures to send once the recipe is saved.
    pub(super) waiting: RwSignal<Vec<Waiting>>,
    /// The photos it was read from, to check it against.
    pub(super) scans: RwSignal<Vec<Scan>>,
    /// Music: the playlists to send to (folders and playlist files), the
    /// files, the one being changed, and its songs.
    places: RwSignal<Vec<String>>,
    playlists: RwSignal<Vec<String>>,
    playlist: RwSignal<Option<String>>,
    members: RwSignal<Vec<String>>,
    /// The playlist sent songs go in.
    into: Choice,
}

impl Shelf {
    pub(super) fn new(spec: &'static Spec) -> Self {
        let text = || RwSignal::new(String::new());
        let places = RwSignal::new(Vec::new());
        Shelf {
            spec,
            tracks: RwSignal::new(None),
            status: RwSignal::new(String::new()),
            progress: RwSignal::new(None),
            editing: RwSignal::new(None),
            title: text(),
            tags: text(),
            notes: text(),
            ingredients: text(),
            steps: text(),
            pictures: RwSignal::new(Vec::new()),
            waiting: RwSignal::new(Vec::new()),
            scans: RwSignal::new(Vec::new()),
            places,
            playlists: RwSignal::new(Vec::new()),
            playlist: RwSignal::new(None),
            members: RwSignal::new(Vec::new()),
            into: Choice::new(places, list::PLAYLIST),
        }
    }

    pub fn forget_frame(self) {
        self.tracks.set(None);
        self.status.set(String::new());
        // One not saved yet belongs to no frame.
        if self.editing.get_untracked().is_some_and(|file| !file.is_empty()) {
            self.editing.set(None);
        }
        self.playlist.set(None);
        self.into.forget();
    }

    /// Open the editor on `r`, the frame's file `name` ("" for a new one).
    pub(super) fn edit(self, name: String, r: &Recipe) {
        self.waiting.set(Vec::new());
        for scan in self.scans.get_untracked() {
            let _ = std::fs::remove_file(scan.file);
        }
        self.scans.set(Vec::new());
        self.title.set(r.title.clone());
        self.tags.set(r.tags.join(", "));
        self.notes.set(r.notes.join("\n"));
        self.ingredients.set(r.ingredients.join("\n"));
        self.steps.set(r.steps.join("\n"));
        self.editing.set(Some(name));
    }
}

fn check(spec: &Spec, name: &str, bytes: &[u8]) -> Result<(), String> {
    if FileKind::of(name) != Some(spec.kind) {
        return Err(spec.wrong_kind.into());
    }
    if bytes.len() > spec.limit {
        return Err(format!("larger than the {} the frame takes", spec.limit_text));
    }
    Ok(())
}

/// List the frame's files, in the order it shows them.
pub fn refresh(m: Shelf, frame: Frame) {
    let spec = m.spec;
    in_background(
        move || Link::connect(frame.protocol()).and_then(|mut link| match spec.kind {
            FileKind::Music => link.list_all(spec.folder),
            _ => Ok((link.list(spec.folder)?, Vec::new())),
        }),
        move |result| match result {
            Ok((files, folders)) => {
                let named = |keep: &dyn Fn(&str) -> bool| files.iter().filter(|f| keep(&f.name)).map(|f| f.name.clone()).collect::<Vec<_>>();
                m.pictures.set(named(&|n| FileKind::of(n) == Some(FileKind::Photo)));
                m.playlists.set(named(&|n| list::is(n, list::PLAYLIST) && !n.contains('/')));
                m.places.set(folders.into_iter().chain(m.playlists.get_untracked()).collect());
                let mut tracks: Vec<_> = files.into_iter().filter(|f| FileKind::of(&f.name) == Some(spec.kind)).collect();
                tracks.sort_by_key(|f| f.name.to_ascii_lowercase());
                m.tracks.set(Some(tracks));
            }
            // No folder yet: none.
            Err(_) => {
                m.tracks.set(Some(Vec::new()));
                m.pictures.set(Vec::new());
                m.playlists.set(Vec::new());
                m.places.set(Vec::new());
            }
        },
    );
}

fn send(s: State, m: Shelf, frame: Frame, files: Vec<Picked>) {
    let spec = m.spec;
    let into = match m.into.file() {
        Ok(into) => into,
        Err(e) => return m.status.set(e),
    };
    let folder = m.into.folder(&into);
    let total = files.len();
    s.sending.set(true);
    m.progress.set(Some(0.0));
    let ui = ui();
    std::thread::spawn(move || {
        let mut failures = Vec::new();
        let mut names = Vec::new();
        for (n, file) in files.into_iter().enumerate() {
            let name = file.name.clone();
            ui.post({
                let name = name.clone();
                move || m.status.set(format!("Sending {name}..."))
            });
            let progress_ui = ui.clone();
            let size = file.bytes.len().max(1) as f64;
            let result = check(spec, &name, &file.bytes).and_then(|()| {
                let reply = http::upload(frame.http(), &folder, &name, &file.bytes, move |done| {
                    let part = (n as f64 + done as f64 / size) / total as f64;
                    progress_ui.post(move || m.progress.set(Some(part)));
                })?;
                if reply.ok() { Ok(()) } else { Err(reply.body) }
            });
            match result {
                Ok(()) => names.push(name),
                Err(e) => failures.push(format!("{name}: {e}")),
            }
        }
        let put = choice::put(m.into, frame, spec.folder, &into, &names);
        ui.post(move || {
            s.sending.set(false);
            m.progress.set(None);
            m.status.set(match (names.len(), failures.is_empty()) {
                (1, true) => format!("Sent the {}.{put}", spec.one),
                (n, true) => format!("Sent {n} {}.{put}", spec.many),
                (_, false) => format!("{}{put}", failures.join("\n")),
            });
            if let (Some((file, _)), false) = (into, names.is_empty()) {
                // Being changed: its switches need the new songs.
                if m.playlist.get_untracked().as_ref() == Some(&file) {
                    open_playlist(s, m, frame, file.clone());
                }
                m.into.made(file);
            }
            refresh(m, frame);
        });
    });
}

pub(super) fn delete(s: State, m: Shelf, frame: Frame, name: String) {
    let folder = m.spec.folder;
    s.sending.set(true);
    in_background(
        {
            let name = name.clone();
            move || Link::connect(frame.protocol()).and_then(|mut link| link.delete(&format!("{folder}/{name}")))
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

/// Open playlist `file` to change it: its songs, read from the frame.
fn open_playlist(s: State, m: Shelf, frame: Frame, file: String) {
    s.sending.set(true);
    in_background(
        {
            let file = file.clone();
            move || http::list(frame.http(), &file)
        },
        move |result| {
            s.sending.set(false);
            match result {
                Ok(songs) => {
                    m.members.set(songs);
                    m.playlist.set(Some(file));
                }
                Err(e) => m.status.set(format!("{}: {e}", list::title(&file))),
            }
        },
    );
}

/// Put song `name` in the open playlist, or take it out. The file is
/// written at once, and deleted once it is empty.
fn put_song(s: State, m: Shelf, frame: Frame, name: String, on: bool) {
    let Some(file) = m.playlist.get_untracked() else { return };
    let mut songs = m.members.get_untracked();
    songs.retain(|song| !song.eq_ignore_ascii_case(&name));
    if on {
        songs.push(name);
    }
    m.members.set(songs.clone());
    let folder = m.spec.folder;
    let known = m.playlists.with_untracked(|p| p.contains(&file));
    s.sending.set(true);
    in_background(
        move || {
            if songs.is_empty() {
                return Link::connect(frame.protocol())?.delete(&format!("{folder}/{file}"));
            }
            let reply = http::upload(frame.http(), "", &file, list::text(&songs).as_bytes(), |_| {})?;
            if reply.ok() { Ok(()) } else { Err(reply.body) }
        },
        move |result: Result<(), String>| {
            s.sending.set(false);
            if let Err(e) = result {
                m.status.set(e);
            }
            // A playlist made or emptied: list them again.
            if !known || !on {
                refresh(m, frame);
            }
        },
    );
}

/// The playlists, and one to change: its songs get a switch each.
#[component]
fn Playlists(m: Shelf) -> impl IntoView {
    let s = State::current();
    let name = RwSignal::new_local(String::new());
    let make = move |_: &mut EventCx<'_, events::Click>| match list::file_name(&name.get_untracked(), list::PLAYLIST) {
        None => m.status.set("Name the playlist with letters or numbers.".into()),
        Some(file) => {
            let known = m.playlists.with_untracked(|p| p.iter().find(|p| p.eq_ignore_ascii_case(&file)).cloned());
            name.set(String::new());
            match (known, s.frame.get_untracked()) {
                (Some(file), Some(frame)) => open_playlist(s, m, frame, file),
                // Written once it has a song.
                _ => {
                    m.members.set(Vec::new());
                    m.playlist.set(Some(file));
                }
            }
        }
    };
    let changing = move || m.playlist.get().map(|f| list::title(&f).to_string());
    view! {
        column(class = "card") {
            text(class = "section-title") {"Playlists"}
            text(class = "muted") {"A song can be in any number of playlists. On the frame, the playlist button switches between them."}
            row(class = "actions") {
                for file in move || m.playlists.get(), key = |f: &String| f.clone() {
                    PlaylistChip(m = m, file = file)
                }
            }
            row(class = "actions") {
                Input(value = name, label = "New playlist", placeholder = "Road trip", class = "touch-input grow")
                Button(variant = ButtonVariant::Outline, on:click = make) {"Make"}
            }
            if move || changing().is_some() {
                row(class = "actions") {
                    text {{move || format!("Changing {}: switch songs on or off below ({} in it).", changing().unwrap_or_default(), m.members.with(Vec::len))}}
                    spacer()
                    Button(variant = ButtonVariant::Ghost, size = ButtonSize::Sm, on:click = move |_| m.playlist.set(None)) {"Done"}
                }
            }
        }
    }
}

// The view's `if` and `for` need closures, even around a single call.
#[allow(clippy::redundant_closure)]
#[component]
fn PlaylistChip(m: Shelf, file: String) -> impl IntoView {
    let s = State::current();
    let key = RwSignal::new_local(file.clone());
    let open = move || m.playlist.with(|p| key.with(|k| p.as_ref() == Some(k)));
    let on_click = move |_: &mut EventCx<'_, events::Click>| {
        if let Some(frame) = s.frame.get_untracked() {
            open_playlist(s, m, frame, key.get_untracked());
        }
    };
    let label = move || key.with(|f| list::title(f).to_string());
    view! {
        if move || open() {
            Button(size = ButtonSize::Sm, on:click = on_click) {{label}}
        } else {
            Button(variant = ButtonVariant::Outline, size = ButtonSize::Sm, on:click = on_click) {{label}}
        }
    }
}

#[component]
fn TrackRow(m: Shelf, track: FileInfo) -> impl IntoView {
    let s = State::current();
    let one = m.spec.one;
    let name = RwSignal::new_local(track.name.clone());
    let on_delete = move |_: &mut EventCx<'_, events::Click>| {
        if let Some(frame) = s.frame.get_untracked() {
            delete(s, m, frame, name.get_untracked());
        }
    };
    let busy = Signal::derive_local(move || s.sending.get());
    let is_recipe = m.spec.kind == FileKind::Recipe;
    let in_playlist = Signal::derive_local(move || m.members.with(|songs| name.with(|n| songs.iter().any(|song| song.eq_ignore_ascii_case(n)))));
    let put = move |on: bool| {
        if let Some(frame) = s.frame.get_untracked() {
            put_song(s, m, frame, name.get_untracked(), on);
        }
    };
    let on_change = move |_: &mut EventCx<'_, events::Click>| {
        if let Some(frame) = s.frame.get_untracked() {
            open_recipe(s, m, frame, name.get_untracked());
        }
    };
    view! {
        row(class = "rom-row") {
            column(class = "rom-text") {
                text(class = "rom-name") {{title(&track.name)}}
                text(class = "muted") {{size_text(track.size)}}
            }
            if move || is_recipe {
                Button(variant = ButtonVariant::Outline, size = ButtonSize::Sm, disabled = busy, on:click = on_change) {"Change"}
            }
            if move || m.playlist.get().is_some() {
                Switch(checked = Binding::controlled(in_playlist, put), disabled = busy)
            }
            AlertDialog {
                AlertDialogTrigger(variant = ButtonVariant::Ghost, size = ButtonSize::Sm) {"Delete"}
                AlertDialogContent {
                    AlertDialogHeader {
                        AlertDialogTitle {{move || format!("Delete {}?", title(&name.get()))}}
                        AlertDialogDescription {{format!("The {one} is removed from the frame's SD card.")}}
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

/// Pick files of the tab's kind and send them.
pub(super) fn choose_files(s: State, m: Shelf) {
    let Some(frame) = s.frame.get_untracked() else { return };
    let ui = ui();
    platform::pick(m.spec.mime, move |picked| {
        ui.post(move || match picked {
            Err(e) => m.status.set(e),
            Ok(files) if files.is_empty() => {}
            Ok(files) => send(s, m, frame, files),
        });
    });
}

#[component]
pub fn ShelfTab(m: Shelf) -> impl IntoView {
    let s = State::current();
    let spec = m.spec;
    let choose = move |_: &mut EventCx<'_, events::Click>| choose_files(s, m);
    view! {
        column(class = "stack") {
            if move || s.frame.get().is_none() {
                column(class = "card") {
                    text(class = "section-title") {{spec.heading}}
                    text(class = "muted") {{spec.no_frame}}
                    Button(class = "wide", on:click = move |_| s.tab.set("frame".into())) {"Find a frame"}
                }
            } else {
                if move || m.editing.get().is_some() {
                    RecipeEditor(m = m)
                } else {
                    if move || spec.kind == FileKind::Recipe {
                        RecipeStart(m = m)
                    } else {
                        column(class = "card") {
                            text(class = "section-title") {{spec.add}}
                            text(class = "muted") {{spec.blurb}}
                            if move || m.progress.get().is_some() {
                                Progress(value = Signal::derive_local(move || m.progress.get().map(|v| v * 100.0)), max = 100.0, label = "Sending")
                            }
                            if move || !m.status.get().is_empty() {
                                text(class = "muted") {{move || m.status.get()}}
                            }
                            if move || spec.kind == FileKind::Music {
                                ChoiceRow(choice = m.into, none = "No playlist", label = "New playlist", example = "Or type a new playlist")
                            }
                            Button(class = "wide", disabled = Signal::derive_local(move || s.sending.get()), on:click = choose) {{spec.choose}}
                        }
                    }
                    if move || spec.kind == FileKind::Music {
                        Playlists(m = m)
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
                            text(class = "muted") {{spec.empty}}
                        }
                        column(class = "list") {
                            for track in move || m.tracks.get().unwrap_or_default(), key = |t: &FileInfo| (t.name.clone(), t.size) {
                                TrackRow(m = m, track = track)
                            }
                        }
                    }
                }
            }
        }
    }
}
