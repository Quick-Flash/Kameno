/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A tab of the frame's files of one kind in one folder: the Music tab
//! (MP3s for its player) and the Recipes tab (`.txt` recipes). Send them,
//! delete the ones it has. Songs go in playlists (`.m3u` files, a song in
//! as many as you like); recipes are written and changed here, with their
//! tags and pictures.

use zgui::prelude::*;
use zgui_ui::prelude::*;

use super::choice::{self, Choice, ChoiceRowProps};
use super::games::{size_text, title};
use super::platform::{self, Picked};
use super::{State, in_background};
use crate::core::link::{FileInfo, Link};
use crate::core::recipe::{self, Recipe};
use crate::core::{FileKind, Frame, http, list, photo};

/// What a tab holds, and its words.
pub struct Spec {
    /// The frame's folder.
    folder: &'static str,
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
    add: &'static str,
    blurb: &'static str,
    choose: &'static str,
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
    add: "Add recipes",
    blurb: "Write one here, or send plain-text files: the title on the first line, then an \"Ingredients\" heading with one per line, then a \"Steps\" heading with one step per line. A step that names a time (\"bake 25 minutes\") gets a timer on the frame. A line \"Tags: dinner, quick\" under the title lets the frame filter by them.",
    choose: "Send recipe files",
    empty: "No recipes yet.",
    no_frame: "Connect to a frame to send it recipes.",
};

#[derive(Clone, Copy)]
pub struct Shelf {
    spec: &'static Spec,
    /// Files on the frame; `None` until listed.
    tracks: RwSignal<Option<Vec<FileInfo>>>,
    status: RwSignal<String>,
    /// 0..=1 while sending.
    progress: RwSignal<Option<f64>>,
    /// The recipe being written: its file on the frame ("" for a new one).
    editing: RwSignal<Option<String>>,
    title: RwSignal<String>,
    tags: RwSignal<String>,
    notes: RwSignal<String>,
    ingredients: RwSignal<String>,
    steps: RwSignal<String>,
    /// Recipes: the pictures in the folder (`<recipe>.jpg`, `<recipe>_2.jpg`).
    pictures: RwSignal<Vec<String>>,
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
        self.editing.set(None);
        self.playlist.set(None);
        self.into.forget();
    }

    /// Open the editor on `r`, the frame's file `name` ("" for a new one).
    fn edit(self, name: String, r: &Recipe) {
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

fn delete(s: State, m: Shelf, frame: Frame, name: String) {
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

/// Read recipe `name` from the frame into the editor.
fn open_recipe(s: State, m: Shelf, frame: Frame, name: String) {
    s.sending.set(true);
    m.status.set(format!("Opening {}...", title(&name)));
    in_background(
        {
            let name = name.clone();
            move || http::recipe(frame.http(), &name)
        },
        move |result| {
            s.sending.set(false);
            match result {
                Ok(text) => {
                    m.status.set(String::new());
                    m.edit(name, &Recipe::parse(&text));
                }
                Err(e) => m.status.set(format!("{}: {e}", title(&name))),
            }
        },
    );
}

/// Send the recipe in the editor; a renamed one replaces its old file.
fn save_recipe(s: State, m: Shelf, frame: Frame, r: Recipe) {
    let Some(old) = m.editing.get_untracked() else { return };
    if r.title.is_empty() {
        m.status.set("Give it a title first.".into());
        return;
    }
    // Not over another recipe.
    let taken: Vec<String> = m.tracks.get_untracked().unwrap_or_default().into_iter().map(|t| t.name.to_ascii_lowercase()).collect();
    let base = r.file_name();
    let stem = base.trim_end_matches(".txt").to_string();
    let name = (1..100)
        .map(|k| if k == 1 { base.clone() } else { format!("{stem}_{k}.txt") })
        .find(|n| n.eq_ignore_ascii_case(&old) || !taken.contains(&n.to_ascii_lowercase()))
        .unwrap_or(base);
    let folder = m.spec.folder;
    let pictures = m.pictures.get_untracked();
    s.sending.set(true);
    m.status.set("Saving...".into());
    in_background(
        {
            let name = name.clone();
            move || {
                let reply = http::upload(frame.http(), "", &name, r.text().as_bytes(), |_| {})?;
                if !reply.ok() {
                    return Err(reply.body);
                }
                if !old.is_empty() && !old.eq_ignore_ascii_case(&name) {
                    let mut link = Link::connect(frame.protocol())?;
                    link.delete(&format!("{folder}/{old}"))?;
                    // Its pictures follow it.
                    for p in pictures.iter().filter(|p| recipe::picture_of(&old, p)) {
                        link.rename(&format!("{folder}/{p}"), &format!("{folder}/{}", recipe::renamed_picture(&old, &name, p)))?;
                    }
                }
                Ok(())
            }
        },
        move |result: Result<(), String>| {
            s.sending.set(false);
            match result {
                Ok(()) => {
                    m.editing.set(None);
                    m.status.set(format!("Saved {}.", title(&name)));
                }
                Err(e) => m.status.set(e),
            }
            refresh(m, frame);
        },
    );
}

/// Send `picked` as pictures of the recipe in `file`, each fitted to the
/// frame's screen.
fn add_pictures(s: State, m: Shelf, frame: Frame, file: String, picked: Vec<Picked>) {
    let mut taken = m.pictures.get_untracked();
    s.sending.set(true);
    m.status.set("Sending pictures...".into());
    in_background(
        move || {
            let mut failures = Vec::new();
            for p in picked {
                let sent = photo::prepare(&p.name, &p.bytes).and_then(|(_, jpeg)| {
                    let name = recipe::picture_name(&file, &taken);
                    let reply = http::upload_recipe_picture(frame.http(), &name, &jpeg)?;
                    if !reply.ok() {
                        return Err(reply.body);
                    }
                    taken.push(name);
                    Ok(())
                });
                if let Err(e) = sent {
                    failures.push(format!("{}: {e}", p.name));
                }
            }
            failures
        },
        move |failures: Vec<String>| {
            s.sending.set(false);
            m.status.set(if failures.is_empty() { "Pictures sent.".into() } else { failures.join("\n") });
            refresh(m, frame);
        },
    );
}

/// The pictures of the recipe being changed: add and delete them.
// The view's `if` and `for` need closures, even around a single call.
#[allow(clippy::redundant_closure)]
#[component]
fn RecipePictures(m: Shelf) -> impl IntoView {
    let s = State::current();
    let busy = Signal::derive_local(move || s.sending.get());
    let file = move || m.editing.get().unwrap_or_default();
    let mine = move || {
        let file = file();
        m.pictures.get().into_iter().filter(|p| recipe::picture_of(&file, p)).collect::<Vec<_>>()
    };
    let choose = move |_: &mut EventCx<'_, events::Click>| {
        let Some(frame) = s.frame.get_untracked() else { return };
        let file = file();
        let ui = ui();
        platform::pick("image/*", move |picked| {
            ui.post(move || match picked {
                Err(e) => m.status.set(e),
                Ok(files) if files.is_empty() => {}
                Ok(files) => add_pictures(s, m, frame, file, files),
            });
        });
    };
    view! {
        column(class = "list") {
            text(class = "section-title") {"Pictures"}
            if move || file().is_empty() {
                text(class = "muted") {"Save the recipe first, then change it to add pictures."}
            } else {
                text(class = "muted") {"Shown on the frame with the recipe's Photos button."}
                for picture in move || mine(), key = |p: &String| p.clone() {
                    PictureRow(m = m, name = picture)
                }
                Button(variant = ButtonVariant::Outline, disabled = busy, on:click = choose) {"Add pictures"}
            }
        }
    }
}

#[component]
fn PictureRow(m: Shelf, name: String) -> impl IntoView {
    let s = State::current();
    let busy = Signal::derive_local(move || s.sending.get());
    let key = RwSignal::new_local(name.clone());
    let on_delete = move |_: &mut EventCx<'_, events::Click>| {
        if let Some(frame) = s.frame.get_untracked() {
            delete(s, m, frame, key.get_untracked());
        }
    };
    view! {
        row(class = "rom-row") {
            text(class = "rom-name") {{name}}
            spacer()
            Button(variant = ButtonVariant::Ghost, size = ButtonSize::Sm, disabled = busy, on:click = on_delete) {"Delete"}
        }
    }
}

/// Writing or changing a recipe.
#[component]
fn RecipeEditor(m: Shelf) -> impl IntoView {
    let s = State::current();
    let busy = Signal::derive_local(move || s.sending.get());
    let heading = move || if m.editing.get().is_some_and(|n| n.is_empty()) { "New recipe" } else { "Change recipe" };
    // The fields edit local copies (the text boxes need local signals).
    let field = |from: RwSignal<String>| RwSignal::new_local(from.get_untracked());
    let (title, tags, notes, ingredients, steps) = (field(m.title), field(m.tags), field(m.notes), field(m.ingredients), field(m.steps));
    let save = move |_: &mut EventCx<'_, events::Click>| {
        let Some(frame) = s.frame.get_untracked() else { return };
        let r = Recipe::from_fields(&title.get_untracked(), &tags.get_untracked(), &notes.get_untracked(), &ingredients.get_untracked(), &steps.get_untracked());
        save_recipe(s, m, frame, r);
    };
    view! {
        column(class = "card") {
            text(class = "section-title") {{heading}}
            Input(value = title, label = "Title", placeholder = "Fluffy pancakes", class = "touch-input")
            Input(value = tags, label = "Tags, separated by commas (the frame filters by them)", placeholder = "breakfast, quick", class = "touch-input")
            Textarea(value = notes, label = "Notes", placeholder = "Serves 4. From Grandma's card.", class = "touch-input")
            Textarea(value = ingredients, label = "Ingredients, one per line", placeholder = "2 cups flour\n2 eggs", class = "touch-input")
            Textarea(value = steps, label = "Steps, one per line", placeholder = "Whisk the flour and eggs.\nRest the batter 10 minutes.", class = "touch-input")
            text(class = "muted") {"A step that names a time (\"bake 25 minutes\") gets a timer on the frame."}
            RecipePictures(m = m)
            if move || !m.status.get().is_empty() {
                text(class = "muted") {{move || m.status.get()}}
            }
            row(class = "actions") {
                Button(disabled = busy, on:click = save) {"Save to the frame"}
                Button(variant = ButtonVariant::Outline, on:click = move |_| { m.editing.set(None); m.status.set(String::new()) }) {"Cancel"}
            }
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

#[component]
pub fn ShelfTab(m: Shelf) -> impl IntoView {
    let s = State::current();
    let spec = m.spec;
    let choose = move |_: &mut EventCx<'_, events::Click>| {
        let Some(frame) = s.frame.get_untracked() else { return };
        let ui = ui();
        platform::pick(spec.mime, move |picked| {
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
                    text(class = "section-title") {{spec.heading}}
                    text(class = "muted") {{spec.no_frame}}
                    Button(class = "wide", on:click = move |_| s.tab.set("frame".into())) {"Find a frame"}
                }
            } else {
                if move || m.editing.get().is_some() {
                    RecipeEditor(m = m)
                } else {
                    if move || spec.kind == FileKind::Recipe {
                        column(class = "card") {
                            text(class = "section-title") {"Write a recipe"}
                            text(class = "muted") {"Type it here and save it to the frame. Recipes can be written and changed on the frame too."}
                            Button(class = "wide", disabled = Signal::derive_local(move || s.sending.get()), on:click = move |_| m.edit(String::new(), &Recipe::default())) {"New recipe"}
                        }
                    }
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
