/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A tab of the frame's files of one kind in one folder: the Music tab
//! (MP3s for its player) and the Recipes tab (`.txt` recipes). Send them,
//! delete the ones it has; recipes are also written and changed here.

use zgui::prelude::*;
use zgui_ui::prelude::*;

use super::games::{size_text, title};
use super::platform::{self, Picked};
use super::{State, in_background};
use crate::core::link::{FileInfo, Link};
use crate::core::recipe::Recipe;
use crate::core::{FileKind, Frame, http};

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
    blurb: "Write one here, or send plain-text files: the title on the first line, then an \"Ingredients\" heading with one per line, then a \"Steps\" heading with one step per line. A step that names a time (\"bake 25 minutes\") gets a timer on the frame.",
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
    notes: RwSignal<String>,
    ingredients: RwSignal<String>,
    steps: RwSignal<String>,
}

impl Shelf {
    pub(super) fn new(spec: &'static Spec) -> Self {
        let text = || RwSignal::new(String::new());
        Shelf {
            spec,
            tracks: RwSignal::new(None),
            status: RwSignal::new(String::new()),
            progress: RwSignal::new(None),
            editing: RwSignal::new(None),
            title: text(),
            notes: text(),
            ingredients: text(),
            steps: text(),
        }
    }

    pub fn forget_frame(self) {
        self.tracks.set(None);
        self.status.set(String::new());
        self.editing.set(None);
    }

    /// Open the editor on `r`, the frame's file `name` ("" for a new one).
    fn edit(self, name: String, r: &Recipe) {
        self.title.set(r.title.clone());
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
        move || Link::connect(frame.protocol()).and_then(|mut link| link.list(spec.folder)),
        move |result| match result {
            Ok(files) => {
                let mut tracks: Vec<_> = files.into_iter().filter(|f| FileKind::of(&f.name) == Some(spec.kind)).collect();
                tracks.sort_by_key(|f| f.name.to_ascii_lowercase());
                m.tracks.set(Some(tracks));
            }
            // No folder yet: none.
            Err(_) => m.tracks.set(Some(Vec::new())),
        },
    );
}

fn send(s: State, m: Shelf, frame: Frame, files: Vec<Picked>) {
    let spec = m.spec;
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
            let result = check(spec, &name, &file.bytes).and_then(|()| {
                let reply = http::upload(frame.http(), "", &name, &file.bytes, move |done| {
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
                (1, true) => format!("Sent the {}.", spec.one),
                (n, true) => format!("Sent {n} {}.", spec.many),
                (_, false) => failures.join("\n"),
            });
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
                    Link::connect(frame.protocol())?.delete(&format!("{folder}/{old}"))?;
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

/// Writing or changing a recipe.
#[component]
fn RecipeEditor(m: Shelf) -> impl IntoView {
    let s = State::current();
    let busy = Signal::derive_local(move || s.sending.get());
    let heading = move || if m.editing.get().is_some_and(|n| n.is_empty()) { "New recipe" } else { "Change recipe" };
    // The fields edit local copies (the text boxes need local signals).
    let field = |from: RwSignal<String>| RwSignal::new_local(from.get_untracked());
    let (title, notes, ingredients, steps) = (field(m.title), field(m.notes), field(m.ingredients), field(m.steps));
    let save = move |_: &mut EventCx<'_, events::Click>| {
        let Some(frame) = s.frame.get_untracked() else { return };
        let r = Recipe::from_fields(&title.get_untracked(), &notes.get_untracked(), &ingredients.get_untracked(), &steps.get_untracked());
        save_recipe(s, m, frame, r);
    };
    view! {
        column(class = "card") {
            text(class = "section-title") {{heading}}
            Input(value = title, label = "Title", placeholder = "Fluffy pancakes", class = "touch-input")
            Textarea(value = notes, label = "Notes", placeholder = "Serves 4. From Grandma's card.", class = "touch-input")
            Textarea(value = ingredients, label = "Ingredients, one per line", placeholder = "2 cups flour\n2 eggs", class = "touch-input")
            Textarea(value = steps, label = "Steps, one per line", placeholder = "Whisk the flour and eggs.\nRest the batter 10 minutes.", class = "touch-input")
            text(class = "muted") {"A step that names a time (\"bake 25 minutes\") gets a timer on the frame."}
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
                        Button(class = "wide", disabled = Signal::derive_local(move || s.sending.get()), on:click = choose) {{spec.choose}}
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
