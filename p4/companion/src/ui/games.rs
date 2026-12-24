/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Games tab: send ROMs to the frame, start or delete the ones it has.

use zgui::prelude::*;
use zgui_ui::prelude::*;

use super::platform::{self, Picked};
use super::{State, in_background};
use crate::core::link::{FileInfo, Link};
use crate::core::{FileKind, Frame, http};

/// The frame's ROM folder.
const FOLDER: &str = "ROMS";

#[derive(Clone, Copy)]
pub struct Games {
    /// ROMs on the frame; `None` until listed.
    roms: RwSignal<Option<Vec<FileInfo>>>,
    status: RwSignal<String>,
    /// 0..=1 while sending.
    progress: RwSignal<Option<f64>>,
}

impl Games {
    pub(super) fn new() -> Self {
        Games { roms: RwSignal::new(None), status: RwSignal::new(String::new()), progress: RwSignal::new(None) }
    }

    pub fn forget_frame(self) {
        self.roms.set(None);
        self.status.set(String::new());
    }
}

fn extension(name: &str) -> String {
    name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default()
}

/// The console a ROM is for.
fn system(name: &str) -> &'static str {
    match extension(name).as_str() {
        "gb" => "Game Boy",
        "gbc" => "Game Boy Color",
        "gba" => "Game Boy Advance",
        "nes" => "NES",
        _ => "ROM",
    }
}

pub fn size_text(bytes: u32) -> String {
    match bytes {
        b if b >= 1024 * 1024 => format!("{:.1} MB", f64::from(b) / (1024.0 * 1024.0)),
        b => format!("{} KB", b.div_ceil(1024)),
    }
}

/// The frame takes GBA ROMs up to 32 MiB and the others up to 8 MiB.
fn check(name: &str, bytes: &[u8]) -> Result<(), String> {
    if FileKind::of(name) != Some(FileKind::Rom) {
        return Err("not a Game Boy, NES or GBA ROM".into());
    }
    let limit = if extension(name) == "gba" { 32 } else { 8 };
    if bytes.len() > limit * 1024 * 1024 {
        return Err(format!("larger than the {limit} MB the frame takes"));
    }
    Ok(())
}

/// List the frame's ROMs.
pub fn refresh(g: Games, frame: Frame) {
    in_background(
        move || Link::connect(frame.protocol()).and_then(|mut link| link.list(FOLDER)),
        move |result| match result {
            Ok(files) => g.roms.set(Some(files.into_iter().filter(|f| FileKind::of(&f.name) == Some(FileKind::Rom)).collect())),
            Err(e) => g.status.set(e),
        },
    );
}

fn send(s: State, g: Games, frame: Frame, files: Vec<Picked>) {
    let total = files.len();
    s.sending.set(true);
    g.progress.set(Some(0.0));
    let ui = ui();
    std::thread::spawn(move || {
        let mut failures = Vec::new();
        for (n, file) in files.into_iter().enumerate() {
            let name = file.name.clone();
            ui.post({
                let name = name.clone();
                move || g.status.set(format!("Sending {name}..."))
            });
            let progress_ui = ui.clone();
            let size = file.bytes.len().max(1) as f64;
            let result = check(&name, &file.bytes).and_then(|()| {
                let reply = http::upload(frame.http(), "", &name, &file.bytes, move |done| {
                    let part = (n as f64 + done as f64 / size) / total as f64;
                    progress_ui.post(move || g.progress.set(Some(part)));
                })?;
                if reply.ok() { Ok(()) } else { Err(reply.body) }
            });
            if let Err(e) = result {
                failures.push(format!("{name}: {e}"));
            }
        }
        ui.post(move || {
            s.sending.set(false);
            g.progress.set(None);
            g.status.set(match (total - failures.len(), failures.is_empty()) {
                (1, true) => "Sent the game.".into(),
                (n, true) => format!("Sent {n} games."),
                (_, false) => failures.join("\n"),
            });
            refresh(g, frame);
        });
    });
}

fn play(g: Games, frame: Frame, name: String) {
    g.status.set(format!("Starting {}...", title(&name)));
    in_background(
        {
            let name = name.clone();
            move || Link::connect(frame.protocol()).and_then(|mut link| link.start_game(&name))
        },
        move |result| match result {
            Ok(()) => g.status.set(format!("{} is running on the frame.", title(&name))),
            Err(e) => g.status.set(format!("{}: {e}", title(&name))),
        },
    );
}

fn delete(s: State, g: Games, frame: Frame, name: String) {
    s.sending.set(true);
    in_background(
        {
            let name = name.clone();
            move || Link::connect(frame.protocol()).and_then(|mut link| link.delete(&format!("{FOLDER}/{name}")))
        },
        move |result| {
            s.sending.set(false);
            match result {
                Ok(()) => g.status.set(format!("Deleted {}.", title(&name))),
                Err(e) => g.status.set(format!("{}: {e}", title(&name))),
            }
            refresh(g, frame);
        },
    );
}

fn stem(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |(s, _)| s)
}

/// The name to show: no extension, and the underscores the frame put in
/// place of characters FAT does not take read as spaces.
pub(super) fn title(name: &str) -> String {
    stem(name).replace('_', " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

#[component]
fn RomRow(rom: FileInfo) -> impl IntoView {
    let s = State::current();
    let g = s.games;
    let name = rom.name.clone();
    let on_play = {
        let name = name.clone();
        move |_: &mut EventCx<'_, events::Click>| {
            if let Some(frame) = s.frame.get_untracked() {
                play(g, frame, name.clone());
            }
        }
    };
    // Copy handles: the dialog's parts are built in nested closures.
    let rom_name = RwSignal::new_local(name.clone());
    let on_delete = move |_: &mut EventCx<'_, events::Click>| {
        if let Some(frame) = s.frame.get_untracked() {
            delete(s, g, frame, rom_name.get_untracked());
        }
    };
    let busy = Signal::derive_local(move || s.sending.get());
    view! {
        row(class = "rom-row") {
            column(class = "rom-text") {
                text(class = "rom-name") {{title(&name)}}
                text(class = "muted") {{format!("{}  ·  {}", system(&name), size_text(rom.size))}}
            }
            AlertDialog {
                AlertDialogTrigger(variant = ButtonVariant::Ghost, size = ButtonSize::Sm) {"Delete"}
                AlertDialogContent {
                    AlertDialogHeader {
                        AlertDialogTitle {{move || format!("Delete {}?", title(&rom_name.get()))}}
                        AlertDialogDescription {"The ROM is removed from the frame's SD card."}
                    }
                    AlertDialogFooter {
                        AlertDialogCancel {"Keep"}
                        AlertDialogAction(variant = ButtonVariant::Destructive, disabled = busy, on:click = on_delete) {"Delete"}
                    }
                }
            }
            Button(variant = ButtonVariant::Outline, size = ButtonSize::Sm, on:click = on_play) {"Play"}
        }
    }
}

#[component]
pub fn GamesTab() -> impl IntoView {
    let s = State::current();
    let g = s.games;
    let choose = move |_: &mut EventCx<'_, events::Click>| {
        let Some(frame) = s.frame.get_untracked() else { return };
        let ui = ui();
        platform::pick("*/*", move |picked| {
            ui.post(move || match picked {
                Err(e) => g.status.set(e),
                Ok(files) if files.is_empty() => {}
                Ok(files) => send(s, g, frame, files),
            });
        });
    };
    view! {
        column(class = "stack") {
            if move || s.frame.get().is_none() {
                column(class = "card") {
                    text(class = "section-title") {"Games"}
                    text(class = "muted") {"Connect to a frame to send games and start them."}
                    Button(class = "wide", on:click = move |_| s.tab.set("frame".into())) {"Find a frame"}
                }
            } else {
                column(class = "card") {
                    text(class = "section-title") {"Add games"}
                    text(class = "muted") {"Game Boy, Game Boy Color, NES and GBA ROMs. They play in the frame's emulator."}
                    if move || g.progress.get().is_some() {
                        Progress(value = Signal::derive_local(move || g.progress.get().map(|v| v * 100.0)), max = 100.0, label = "Sending games")
                    }
                    if move || !g.status.get().is_empty() {
                        text(class = "muted") {{move || g.status.get()}}
                    }
                    Button(class = "wide", disabled = Signal::derive_local(move || s.sending.get()), on:click = choose) {"Choose ROMs"}
                }
                column(class = "card") {
                    row(class = "card-head") {
                        text(class = "section-title") {"On the frame"}
                        spacer()
                        Button(variant = ButtonVariant::Ghost, size = ButtonSize::Sm, on:click = move |_| {
                            if let Some(frame) = s.frame.get_untracked() { refresh(g, frame) }
                        }) {"Refresh"}
                    }
                    if move || g.roms.with(|r| r.as_ref().is_some_and(Vec::is_empty)) {
                        text(class = "muted") {"No games yet."}
                    }
                    column(class = "list") {
                        for rom in move || g.roms.get().unwrap_or_default(), key = |r: &FileInfo| (r.name.clone(), r.size) {
                            RomRow(rom = rom)
                        }
                    }
                }
            }
        }
    }
}
