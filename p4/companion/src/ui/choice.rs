/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Choosing the album or playlist that what is sent next goes in: a folder
//! on the frame, or a list file (`core::list`); and changing such a file.

use zgui::prelude::*;
use zgui_ui::prelude::*;

use crate::core::link::Link;
use crate::core::{Frame, http, list};

/// Where sent files go.
#[derive(Clone, Copy)]
pub struct Choice {
    /// The folders and list files on the frame.
    lists: RwSignal<Vec<String>>,
    /// The one chosen, if any.
    chosen: RwSignal<Option<String>>,
    /// The name of a new one; it goes before `chosen`.
    typed: RwSignal<String, LocalStorage>,
    /// [`list::ALBUM`] or [`list::PLAYLIST`].
    ext: &'static str,
}

impl Choice {
    pub fn new(lists: RwSignal<Vec<String>>, ext: &'static str) -> Self {
        Choice { lists, chosen: RwSignal::new(None), typed: RwSignal::new_local(String::new()), ext }
    }

    /// Another frame was chosen.
    pub fn forget(self) {
        self.chosen.set(None);
    }

    /// The folder or file to put things in, and whether the frame has it.
    pub fn file(self) -> Result<Option<(String, bool)>, String> {
        let lists = self.lists.get_untracked();
        let typed = self.typed.get_untracked();
        let file = if typed.trim().is_empty() {
            self.chosen.get_untracked().filter(|c| lists.contains(c))
        } else {
            Some(list::file_name(&typed, self.ext).ok_or("Use letters or numbers in the new name.")?)
        };
        Ok(file.map(|file| match lists.into_iter().find(|l| list::title(l).eq_ignore_ascii_case(list::title(&file))) {
            Some(known) => (known, true),
            None => (file, false),
        }))
    }

    /// The folder to upload to for [`Choice::file`]'s answer.
    pub fn folder(self, into: &Option<(String, bool)>) -> String {
        into.iter().map(|(file, _)| file).find(|file| !list::is(file, self.ext)).cloned().unwrap_or_default()
    }

    /// `file` was made: it stays chosen.
    pub fn made(self, file: String) {
        self.typed.set(String::new());
        self.chosen.set(Some(file));
    }
}

/// Put `names` in the list `file` in the frame's `folder`, or take them out
/// of it. Deleted once empty. Returns what it then holds.
pub fn change(frame: Frame, folder: &str, file: &str, known: bool, names: &[String], add: bool) -> Result<Vec<String>, String> {
    let old = if known { http::list(frame.http(), file)? } else { Vec::new() };
    let all = list::changed(old, names, add);
    if all.is_empty() {
        Link::connect(frame.protocol())?.delete(&format!("{folder}/{file}"))?;
    } else {
        let reply = http::upload(frame.http(), "", file, list::text(&all).as_bytes(), |_| {})?;
        if !reply.ok() {
            return Err(reply.body);
        }
    }
    Ok(all)
}

/// After sending: put `names` in the chosen list (in a folder they are
/// already). What to add to the status.
pub fn put(c: Choice, frame: Frame, folder: &str, into: &Option<(String, bool)>, names: &[String]) -> String {
    match into {
        Some((file, _)) if !names.is_empty() && !list::is(file, c.ext) => format!(" In {file}."),
        Some((file, known)) if !names.is_empty() => match change(frame, folder, file, *known, names, true) {
            Ok(_) => format!(" In {}.", list::title(file)),
            Err(e) => format!(" Not put in {}: {e}", list::title(file)),
        },
        _ => String::new(),
    }
}

/// The lists to choose from, and a field for a new one.
#[component]
pub fn ChoiceRow(choice: Choice, none: &'static str, label: &'static str, example: &'static str) -> impl IntoView {
    let c = choice;
    let clear = move |_: &mut EventCx<'_, events::Click>| c.chosen.set(None);
    view! {
        if move || c.lists.with(|l| !l.is_empty()) {
            row(class = "actions") {
                if move || c.chosen.get().is_none() {
                    Button(size = ButtonSize::Sm, on:click = clear) {{none}}
                } else {
                    Button(variant = ButtonVariant::Outline, size = ButtonSize::Sm, on:click = clear) {{none}}
                }
                for file in move || c.lists.get(), key = |f: &String| f.clone() {
                    ChoiceChip(choice = c, file = file)
                }
            }
        }
        Input(value = c.typed, label = label, placeholder = example, class = "touch-input")
    }
}

// The view's `if` needs closures, even around a single call.
#[allow(clippy::redundant_closure)]
#[component]
fn ChoiceChip(choice: Choice, file: String) -> impl IntoView {
    let key = RwSignal::new_local(file);
    let on = move || choice.chosen.with(|c| key.with(|k| c.as_ref() == Some(k)));
    let pick = move |_: &mut EventCx<'_, events::Click>| choice.chosen.set(Some(key.get_untracked()));
    let label = move || key.with(|f| list::title(f).to_string());
    view! {
        if move || on() {
            Button(size = ButtonSize::Sm, on:click = pick) {{label}}
        } else {
            Button(variant = ButtonVariant::Outline, size = ButtonSize::Sm, on:click = pick) {{label}}
        }
    }
}
