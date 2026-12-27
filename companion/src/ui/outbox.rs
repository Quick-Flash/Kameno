/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use zgui::prelude::*;

use super::parts::*;
use super::{State, icons, in_background, library, photos, platform, recipes};
use crate::core::{FileKind, pending};

pub fn root() -> std::path::PathBuf {
    platform::data_dir().join("pending")
}

pub fn reload(s: State) {
    match pending::list(&root()) {
        Ok(files) => s.pending.set(files),
        Err(e) => s.status.set(e),
    }
}

fn send(s: State, kind: FileKind, files: Vec<String>) {
    let Some(frame) = s.frame.get_untracked().filter(|_| s.online.get_untracked()) else { return };
    s.sending.set(true);
    s.progress.set(Some(0.0));
    let ui = ui();
    in_background(
        move || {
            let dir = root();
            for (i, file) in files.iter().enumerate() {
                let title = library::title(file);
                let part = i as f64 / files.len() as f64;
                ui.post(move || {
                    s.status.set(format!("Sending {title}..."));
                    s.progress.set(Some(part));
                });
                pending::send(&dir, file, frame).map_err(|e| format!("{file}: {e}"))?;
            }
            Ok(files.len())
        },
        move |result: Result<usize, String>| {
            s.sending.set(false);
            s.progress.set(None);
            s.status.set(result.map_or_else(|e| e, |n| format!("Sent {n} to the frame.")));
            reload(s);
            if s.frame.get_untracked() == Some(frame) {
                if kind == FileKind::Photo {
                    photos::refresh(s, frame);
                } else {
                    recipes::refresh(s, frame);
                }
            }
        },
    );
}

#[component]
pub fn Outbox(kind: FileKind) -> impl IntoView {
    let s = State::current();
    let files = Signal::derive_local(move || s.pending.with(|all| all.iter().filter(|f| FileKind::of(f) == Some(kind)).cloned().collect::<Vec<_>>()));
    let busy = Signal::derive_local(move || s.sending.get());
    view! {
        if move || !files.get().is_empty() {
            column(class = "card") {
                text(class = "strong") {{format!("Saved on this {}", platform::DEVICE)}}
                for file in move || files.get(), key = |f: &String| f.clone() {
                    SavedItem(file = file)
                }
                if move || s.online.get() {
                    Tap(class = "main", disabled = busy, on:click = move |_| send(s, kind, files.get_untracked())) {
                        text {{move || format!("Send to frame ({})", files.get().len())}}
                    }
                } else {
                    text(class = "dim") {"Connect to a frame to send these."}
                }
            }
        }
    }
}

#[component]
fn SavedItem(file: String) -> impl IntoView {
    let s = State::current();
    let title = library::title(&file);
    let photo = FileKind::of(&file) == Some(FileKind::Photo);
    let preview = root().join(&file).join(&file).to_string_lossy().into_owned();
    let delete = move |_: &mut EventCx<'_, events::Click>| {
        let name = file.clone();
        ask(s, format!("Delete {}?", library::title(&name)), "This removes the saved copy from this device.", move || {
            match pending::remove(&root(), &name) {
                Ok(()) => reload(s),
                Err(e) => s.status.set(e),
            }
        });
    };
    view! {
        row(class = "row") {
            if move || photo {
                box(class = "thumb") { image(class = "fill", src = preview.clone()) }
            }
            text(class = "grow") {{title}}
            Round(icon = icons::TRASH, label = "Delete saved copy", disabled = Signal::derive_local(move || s.sending.get()), on:click = delete)
        }
    }
}
