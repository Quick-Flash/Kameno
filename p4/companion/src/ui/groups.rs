/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Albums, playlists and game groups: folders on the frame, and list files
//! (`core::list`), which name files that can be in many of them.

use zgui::prelude::*;

use super::parts::*;
use super::{State, in_background};
use crate::core::link::{FileInfo, Link};
use crate::core::{Frame, http, list};

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    /// A folder's name, or a list file's.
    pub file: String,
    pub members: Vec<String>,
    /// The frame has it. A new one is written once something is in it.
    pub saved: bool,
}

impl Group {
    pub fn title(&self) -> &str {
        list::title(&self.file)
    }

    pub fn has(&self, name: &str) -> bool {
        self.members.iter().any(|m| m.eq_ignore_ascii_case(name))
    }
}

/// One folder's groups.
#[derive(Clone, Copy)]
pub struct Groups {
    /// `PHOTOS`, `MUSIC` or `ROMS`.
    pub folder: &'static str,
    /// The list files' extension.
    pub ext: &'static str,
    pub all: RwSignal<Vec<Group>>,
}

/// Every group's members, by their list files. Call on a worker thread.
pub fn load(frame: Frame, ext: &str, files: &[FileInfo], folders: Vec<String>) -> Vec<Group> {
    let inside = |folder: &str| {
        let start = format!("{folder}/");
        files.iter().filter(|f| f.name.starts_with(&start) && !list::is(&f.name, ext)).map(|f| f.name.clone()).collect()
    };
    let mut all: Vec<Group> = folders.into_iter().map(|file| Group { members: inside(&file), file, saved: true }).collect();
    for f in files.iter().filter(|f| list::is(&f.name, ext) && !f.name.contains('/')) {
        // Without its members it would be written back without them.
        if let Ok(mut members) = http::list(frame.http(), &f.name) {
            members.retain(|m| files.iter().any(|f| f.name.eq_ignore_ascii_case(m)));
            all.push(Group { file: f.name.clone(), members, saved: true });
        }
    }
    all
}

/// Put `names` in list `file` or take them out: read, changed, written
/// back, and deleted once empty. Call on a worker thread.
fn change(frame: Frame, folder: &str, file: &str, saved: bool, names: &[String], add: bool) -> Result<Vec<String>, String> {
    let old = if saved { http::list(frame.http(), file)? } else { Vec::new() };
    let all = list::changed(old, names, add);
    if all.is_empty() {
        if saved {
            Link::connect(frame.protocol())?.delete(&format!("{folder}/{file}"))?;
        }
    } else {
        let reply = http::upload(frame.http(), "", file, list::text(&all).as_bytes(), |_| {})?;
        if !reply.ok() {
            return Err(reply.body);
        }
    }
    Ok(all)
}

/// Take `names`, which are deleted, out of every list. Call on a worker
/// thread.
pub fn forget(frame: Frame, folder: &str, ext: &str, groups: &[Group], names: &[String]) {
    for g in groups.iter().filter(|g| g.saved && list::is(&g.file, ext) && names.iter().any(|n| g.has(n))) {
        let _ = change(frame, folder, &g.file, true, names, false);
    }
}

impl Groups {
    pub fn new(folder: &'static str, ext: &'static str) -> Self {
        Groups { folder, ext, all: RwSignal::new(Vec::new()) }
    }

    /// The groups as just loaded; those not written yet stay.
    pub fn set(self, loaded: Vec<Group>) {
        self.all.update(|all| {
            all.retain(|g| !g.saved && !loaded.iter().any(|l| l.file.eq_ignore_ascii_case(&g.file)));
            all.splice(0..0, loaded);
        });
    }

    pub fn get(self, file: &str) -> Option<Group> {
        self.all.with(|all| all.iter().find(|g| g.file == file).cloned())
    }

    pub fn is_list(self, file: &str) -> bool {
        list::is(file, self.ext)
    }

    /// The group called `title`, made when there is none.
    pub fn named(self, s: State, title: &str) -> Option<String> {
        let Some(file) = list::file_name(title, self.ext) else {
            s.status.set("Use letters or numbers in the name.".into());
            return None;
        };
        let known = self.all.with_untracked(|all| all.iter().find(|g| g.title().eq_ignore_ascii_case(list::title(&file))).map(|g| g.file.clone()));
        Some(known.unwrap_or_else(|| {
            self.all.update(|all| all.push(Group { file: file.clone(), members: Vec::new(), saved: false }));
            file
        }))
    }

    /// The folder to upload to for `into`, a group: a list's files go in
    /// the main folder.
    pub fn upload_folder(self, into: Option<&str>) -> String {
        into.filter(|file| !self.is_list(file)).unwrap_or_default().to_string()
    }

    /// Put `names` in `file` or take them out: shown at once, then written.
    pub fn put(self, s: State, file: &str, names: Vec<String>, add: bool) {
        let (Some(frame), Some(group)) = (s.frame.get_untracked(), self.all.with_untracked(|all| all.iter().find(|g| g.file == file).cloned())) else { return };
        if names.is_empty() || !self.is_list(file) {
            return;
        }
        let file = file.to_string();
        let show = move |file: &str, members: Vec<String>, saved: bool| {
            self.all.update(|all| {
                if let Some(g) = all.iter_mut().find(|g| g.file == file) {
                    (g.members, g.saved) = (members, saved);
                }
            });
        };
        show(&file, list::changed(group.members.clone(), &names, add), group.saved);
        s.sending.set(true);
        in_background(
            {
                let file = file.clone();
                move || change(frame, self.folder, &file, group.saved, &names, add)
            },
            move |result| {
                s.sending.set(false);
                match result {
                    Ok(members) => {
                        let saved = !members.is_empty();
                        show(&file, members, saved);
                    }
                    Err(e) => {
                        show(&file, group.members, group.saved);
                        s.status.set(format!("{}: {e}", list::title(&file)));
                    }
                }
            },
        );
    }

    /// Delete list `file`; what is in it stays on the frame.
    pub fn delete(self, s: State, file: String) {
        let saved = self.all.with_untracked(|all| all.iter().any(|g| g.file == file && g.saved));
        let gone = move |file: &str| self.all.update(|all| all.retain(|g| g.file != file));
        let Some(frame) = s.frame.get_untracked() else { return };
        if !saved {
            return gone(&file);
        }
        s.sending.set(true);
        let path = format!("{}/{file}", self.folder);
        in_background(
            move || Link::connect(frame.protocol()).and_then(|mut link| link.delete(&path)),
            move |result| {
                s.sending.set(false);
                match result {
                    Ok(()) => gone(&file),
                    Err(e) => s.status.set(format!("{}: {e}", list::title(&file))),
                }
            },
        );
    }
}

/// After sending `names`: put them in the group `into` (a folder's are in
/// it already). Call on a worker thread; what to add to the status.
pub fn sent(frame: Frame, folder: &str, ext: &str, into: Option<&Group>, names: &[String]) -> String {
    match into {
        Some(g) if !names.is_empty() && !list::is(&g.file, ext) => format!(" In {}.", g.title()),
        Some(g) if !names.is_empty() => match change(frame, folder, &g.file, g.saved, names, true) {
            Ok(_) => format!(" In {}.", g.title()),
            Err(e) => format!(" Not put in {}: {e}", g.title()),
        },
        _ => String::new(),
    }
}

/// The lists as switches for `names`, and one to make a new one.
#[component]
pub fn MemberChips(groups: Groups, names: Signal<Vec<String>, LocalStorage>, new: &'static str, example: &'static str) -> impl IntoView {
    let s = State::current();
    let lists = move || groups.all.with(|all| all.iter().map(|g| g.file.clone()).filter(|f| groups.is_list(f)).collect::<Vec<_>>());
    let add = move |_: &mut EventCx<'_, events::Click>| {
        name(s, new, example, move |title| {
            if let Some(file) = groups.named(s, &title) {
                groups.put(s, &file, names.get_untracked(), true);
            }
        });
    };
    view! {
        row(class = "chips wrap") {
            for file in move || lists(), key = |f: &String| f.clone() {
                MemberChip(groups = groups, names = names, file = file)
            }
            Tap(class = "chip", on:click = add) { text {{format!("+ {new}")}} }
        }
    }
}

#[component]
fn MemberChip(groups: Groups, names: Signal<Vec<String>, LocalStorage>, file: String) -> impl IntoView {
    let s = State::current();
    let title = list::title(&file).to_string();
    let key = RwSignal::new_local(file);
    let on = Signal::derive_local(move || {
        let group = key.with(|file| groups.get(file));
        names.with(|names| !names.is_empty() && group.is_some_and(|g| names.iter().all(|n| g.has(n))))
    });
    let flip = move |_: &mut EventCx<'_, events::Click>| groups.put(s, &key.get_untracked(), names.get_untracked(), !on.get_untracked());
    view! { Chip(name = title, on = on, on:click = flip) }
}
