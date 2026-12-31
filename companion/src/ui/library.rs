/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Games and Music: what the frame has, sorted into groups or playlists
//! (`groups`), played there, sent and deleted.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use zgui::prelude::*;
use zgui_ui::prelude::*;

use super::groups::{self, Groups, MemberChipsProps};
use super::home::{PlayerProps, do_now};
use super::parts::*;
use super::platform;
use super::{State, icons, in_background};
use crate::core::link::{FileInfo, Link};
use crate::core::{FileKind, Frame, http, list, rom};

/// What a library holds, and its words.
pub struct Spec {
    /// The frame's folder.
    folder: &'static str,
    kind: FileKind,
    /// For the file picker.
    mime: &'static str,
    /// The group files' extension.
    ext: &'static str,
    /// The largest file the frame takes, MB.
    limit: fn(&str) -> usize,
    wrong_kind: &'static str,
    heading: &'static str,
    one: &'static str,
    many: &'static str,
    /// "group", "groups".
    group: &'static str,
    groups: &'static str,
    new: &'static str,
    example: &'static str,
    empty: &'static str,
}

pub const GAMES: Spec = Spec {
    folder: "ROMS",
    kind: FileKind::Rom,
    mime: "*/*",
    ext: list::GROUP,
    limit: rom::limit,
    wrong_kind: "choose a ROM, PS1 CHD, PICO-8 cart or ZIP of games",
    heading: "Games",
    one: "game",
    many: "games",
    group: "group",
    groups: "Groups",
    new: "New group",
    example: "Co-op, Mario, racing",
    empty: "No games yet. Add Game Boy, NES, GBA and SNES ROMs or PICO-8 carts, individually or in ZIP files.",
};

pub const MUSIC: Spec = Spec {
    folder: "MUSIC",
    kind: FileKind::Music,
    mime: "audio/mpeg",
    ext: list::PLAYLIST,
    limit: |_| 64,
    wrong_kind: "not an MP3",
    heading: "Music",
    one: "song",
    many: "songs",
    group: "playlist",
    groups: "Playlists",
    new: "New playlist",
    example: "Sunday morning",
    empty: "No music yet. Add MP3s: they play while photos or menus show.",
};

#[derive(Clone, Copy)]
pub struct Library {
    spec: &'static Spec,
    /// Files on the frame; `None` until listed.
    files: RwSignal<Option<Vec<FileInfo>>>,
    groups: Groups,
    /// The group being looked through, and the others its games must be in.
    open: RwSignal<Option<String>>,
    also: RwSignal<Vec<String>>,
    /// The console chosen (empty: all).
    system: RwSignal<&'static str>,
    selecting: RwSignal<bool>,
    marked: RwSignal<Vec<String>>,
    /// The sheet for those marked.
    sheet: RwSignal<bool, LocalStorage>,
    search: RwSignal<Option<String>, LocalStorage>,
    /// Changes when a cart's picture arrives.
    covers: RwSignal<u64>,
}

impl Library {
    fn systems(&self) -> Vec<&'static str> {
        let mut all: Vec<&'static str> = self.files.get().unwrap_or_default().iter().map(|f| console(&f.name)).collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    // Only groups that leave something to show.
    fn others(&self) -> Vec<String> {
        let (open, also, shown) = (self.open.get(), self.also.get(), self.shown());
        self.groups.all.with(|all| {
            let fits = all.iter().filter(|g| Some(&g.file) != open.as_ref() && (also.contains(&g.file) || shown.iter().any(|f| g.has(&f.name))));
            fits.map(|g| g.file.clone()).collect::<Vec<_>>()
        })
    }

    pub(super) fn new(spec: &'static Spec) -> Self {
        Library {
            spec,
            files: RwSignal::new(None),
            groups: Groups::new(spec.folder, spec.ext),
            open: RwSignal::new(None),
            also: RwSignal::new(Vec::new()),
            system: RwSignal::new(""),
            selecting: RwSignal::new(false),
            marked: RwSignal::new(Vec::new()),
            sheet: RwSignal::new_local(false),
            search: RwSignal::new_local(None),
            covers: RwSignal::new(0),
        }
    }

    pub fn forget_frame(self) {
        self.files.set(None);
        self.groups.all.set(Vec::new());
        self.leave();
        self.stop_selecting();
    }

    fn games(self) -> bool {
        self.spec.kind == FileKind::Rom
    }

    fn leave(self) {
        self.open.set(None);
        self.also.set(Vec::new());
    }

    fn stop_selecting(self) {
        self.sheet.set(false);
        self.selecting.set(false);
        self.marked.set(Vec::new());
    }

    pub fn deep(self) -> bool {
        self.selecting.get()
    }

    /// One page back, if there is one.
    pub fn back(self) -> bool {
        if self.selecting.get_untracked() {
            self.stop_selecting();
        } else if self.open.get_untracked().is_some() {
            self.leave();
        } else {
            return false;
        }
        true
    }

    /// What is on the page: in the open group, of the console, searched for.
    fn shown(self) -> Vec<FileInfo> {
        let mut all = self.files.get().unwrap_or_default();
        let (open, also, system) = (self.open.get(), self.also.get(), self.system.get());
        self.groups.all.with(|groups| {
            let within: Vec<_> = groups.iter().filter(|g| Some(&g.file) == open.as_ref() || also.contains(&g.file)).collect();
            all.retain(|f| within.iter().all(|g| g.has(&f.name)) && (open.is_some() || system.is_empty() || console(&f.name) == system) && found(self.search, &title(&f.name)));
        });
        all
    }

    fn count(self, n: usize) -> String {
        format!("{n} {}", if n == 1 { self.spec.one } else { self.spec.many })
    }
}

fn extension(name: &str) -> String {
    name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default()
}

/// The console a ROM is for.
fn console(name: &str) -> &'static str {
    match extension(name).as_str() {
        "gb" | "gbc" => "Game Boy",
        "cue" => "PS1",
        "gba" => "GBA",
        "nes" => "NES",
        "sfc" | "smc" => "SNES",
        "p8" | "png" => "PICO-8",
        _ => "",
    }
}

fn is_cart(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".p8.png")
}

fn size_text(bytes: u32) -> String {
    match bytes {
        b if b >= 1024 * 1024 => format!("{:.1} MB", f64::from(b) / (1024.0 * 1024.0)),
        b => format!("{} KB", b.div_ceil(1024)),
    }
}

/// The name to show: no folder or extension, and the underscores the frame
/// put in place of characters FAT does not take read as spaces.
pub fn title(name: &str) -> String {
    let name = name.rsplit_once('/').map_or(name, |(_, file)| file);
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    // A cart's name ends in .p8.png.
    let stem = if is_cart(name) { stem.rsplit_once('.').map_or(stem, |(stem, _)| stem) } else { stem };
    stem.replace('_', " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A song file's title, and who made it ("Artist - Title").
pub fn song(name: &str) -> (String, String) {
    let whole = title(name);
    match whole.split_once(" - ") {
        Some((artist, song)) if !artist.is_empty() && !song.is_empty() => (song.into(), artist.into()),
        _ => (whole, String::new()),
    }
}

fn check(spec: &Spec, name: &str, bytes: &[u8]) -> Result<(), String> {
    if FileKind::of(name) != Some(spec.kind) {
        return Err(spec.wrong_kind.into());
    }
    let limit = (spec.limit)(name);
    if bytes.len() > limit * 1024 * 1024 {
        return Err(format!("larger than the {limit} MB the frame takes"));
    }
    Ok(())
}

/// List the frame's files and groups.
pub fn refresh(s: State, m: Library, frame: Frame) {
    let spec = m.spec;
    in_background(
        move || {
            let (files, folders) = Link::connect(frame.protocol())?.list_all(spec.folder)?;
            // The frame plays ROMs from the folder itself only.
            let folders = if spec.kind == FileKind::Rom { Vec::new() } else { folders };
            let groups = groups::load(frame, spec.ext, &files, folders);
            Ok((files, groups))
        },
        move |result: Result<(Vec<FileInfo>, _), String>| match result {
            Ok((mut files, groups)) => {
                files.retain(|f| FileKind::of(&f.name) == Some(spec.kind) && (spec.kind != FileKind::Rom || !f.name.contains('/')));
                files.sort_by_key(|f| title(&f.name).to_lowercase());
                m.groups.set(groups);
                if m.open.get_untracked().is_some_and(|g| m.groups.get(&g).is_none()) {
                    m.leave();
                }
                fetch_covers(m, frame, files.iter().filter(|f| is_cart(&f.name)).map(|f| f.name.clone()).collect());
                m.files.set(Some(files));
            }
            Err(e) => s.status.set(e),
        },
    );
}

/// Where the picture of cart `name` is kept.
fn cover_file(name: &str) -> PathBuf {
    platform::cache_dir().join(format!("carts/{}.png", name.to_lowercase()))
}

/// Keep the label of a cart: a 160x205 picture, the label inside its frame.
fn keep_cover(name: &str, png: &[u8]) -> Result<(), String> {
    let cart = image::load_from_memory(png).map_err(|e| e.to_string())?;
    if (cart.width(), cart.height()) != (160, 205) {
        return Err("not a cart".into());
    }
    let to = cover_file(name);
    if let Some(dir) = to.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    // Larger, so its pixels stay square on any screen.
    cart.crop_imm(16, 24, 128, 128).resize_exact(512, 512, image::imageops::FilterType::Nearest).save(to).map_err(|e| e.to_string())
}

/// Bumped to stop the fetcher.
static FETCH: AtomicU64 = AtomicU64::new(0);

fn fetch_covers(m: Library, frame: Frame, names: Vec<String>) {
    if !m.games() {
        return;
    }
    let run = FETCH.fetch_add(1, Ordering::Relaxed) + 1;
    let ui = ui();
    std::thread::spawn(move || {
        for name in names.iter().filter(|n| !cover_file(n).exists()) {
            if FETCH.load(Ordering::Relaxed) != run {
                return;
            }
            if http::cart(frame.http(), name).and_then(|png| keep_cover(name, &png)).is_ok() {
                ui.post(move || m.covers.update(|n| *n += 1));
            }
        }
    });
}

fn send(s: State, m: Library, frame: Frame, files: Vec<(String, std::fs::File)>) {
    let spec = m.spec;
    let into = m.open.get_untracked().and_then(|g| m.groups.get(&g));
    let folder = m.groups.upload_folder(into.as_ref().map(|g| g.file.as_str()));
    let total = files.len();
    s.sending.set(true);
    s.progress.set(Some(0.0));
    let ui = ui();
    std::thread::spawn(move || {
        let mut failures = Vec::new();
        let mut names = Vec::new();
        for (n, (name, mut file)) in files.into_iter().enumerate() {
            let progress = |size: f64, index: usize, count: usize| {
                let progress_ui = ui.clone();
                let mut last = 0;
                move |done: usize| {
                    let item = (index as f64 + done as f64 / size) / count as f64;
                    let part = (n as f64 + item) / total as f64;
                    let percent = (part * 100.0) as u32;
                    if percent != last {
                        last = percent;
                        progress_ui.post(move || s.progress.set(Some(part)));
                    }
                }
            };
            let result = (|| {
                if spec.kind == FileKind::Rom && extension(&name) == "chd" {
                    let label = name.clone();
                    ui.post(move || s.status.set(format!("Sending {label}...")));
                    let game = rom::disc(file, &name)?;
                    let reply = http::upload_disc(frame.http(), &game.image, game.disc, game.size, progress(game.size as f64, 0, 1))?;
                    if !reply.ok() {
                        return Err(reply.body);
                    }
                    let reply = http::upload(frame.http(), "", &game.cue, game.sheet.as_bytes(), |_| {})?;
                    if !reply.ok() {
                        return Err(reply.body);
                    }
                    names.push(game.cue);
                    return Ok(());
                }
                let mut send_one = |name: &str, bytes: &[u8], index: usize, count: usize| {
                    check(spec, name, bytes)?;
                    let title = title(name);
                    ui.post(move || s.status.set(format!("Sending {title}...")));
                    let reply = http::upload(frame.http(), &folder, name, bytes, progress(bytes.len().max(1) as f64, index, count))?;
                    if !reply.ok() {
                        return Err(reply.body);
                    }
                    if is_cart(name) {
                        let _ = keep_cover(name, bytes);
                    }
                    names.push(name.to_owned());
                    Ok(())
                };
                let mut bytes = Vec::new();
                std::io::Read::read_to_end(&mut file, &mut bytes).map_err(|e| e.to_string())?;
                if spec.kind == FileKind::Rom && rom::is_zip(&name) {
                    rom::unpack(&bytes, send_one)
                } else if extension(&name) == "cue" {
                    Err("Choose the PS1 CHD file".into())
                } else {
                    send_one(&name, &bytes, 0, 1)
                }
            })();
            if let Err(e) = result {
                failures.push(format!("{name}: {e}"));
            }
        }
        let put = groups::sent(frame, spec.folder, spec.ext, into.as_ref(), &names);
        ui.post(move || {
            s.sending.set(false);
            s.progress.set(None);
            s.status.set(match (names.len(), failures.is_empty()) {
                (n, true) => format!("Sent {}.{put}", m.count(n)),
                (_, false) => format!("{}{put}", failures.join("\n")),
            });
            refresh(s, m, frame);
        });
    });
}

/// Pick files and send them, into the open group.
pub fn choose_files(s: State, m: Library) {
    let Some(frame) = s.frame.get_untracked() else {
        return s.status.set("Not connected to a frame yet.".into());
    };
    let ui = ui();
    platform::pick_files(m.spec.mime, move |picked| {
        ui.post(move || match picked {
            Err(e) => s.status.set(e),
            Ok(files) if files.is_empty() => {}
            Ok(files) => send(s, m, frame, files),
        });
    });
}

/// Play `name` on the frame.
fn play(s: State, m: Library, name: String) {
    if !m.games() {
        return do_now(s, format!("song {name}"));
    }
    let Some(frame) = s.frame.get_untracked() else { return };
    s.status.set(format!("Starting {}...", title(&name)));
    in_background(
        {
            let name = name.clone();
            move || Link::connect(frame.protocol()).and_then(|mut link| link.start_game(&name))
        },
        move |result| {
            s.status.set(match result {
                Ok(()) => format!("{} is on the frame.", title(&name)),
                Err(e) => format!("{}: {e}", title(&name)),
            });
            s.ask_now();
        },
    );
}

/// Ask, then delete `names` from the frame and its groups.
fn ask_delete(s: State, m: Library, names: Vec<String>) {
    let spec = m.spec;
    let what = match names.as_slice() {
        [] => return,
        [one] => if m.games() { title(one) } else { song(one).0 },
        many => m.count(many.len()),
    };
    let they = if names.len() == 1 { "It goes" } else { "They go" };
    ask(s, format!("Delete {what}?"), format!("{they} from the frame and from every {}.", spec.group), move || {
        let Some(frame) = s.frame.get_untracked() else { return };
        let (names, groups) = (names.clone(), m.groups.all.get_untracked());
        m.stop_selecting();
        s.sending.set(true);
        s.status.set("Deleting...".into());
        in_background(
            move || {
                let mut link = Link::connect(frame.protocol())?;
                let (gone, kept): (Vec<_>, Vec<_>) = names.into_iter().partition(|name| link.delete(&format!("{}/{name}", spec.folder)).is_ok());
                groups::forget(frame, spec.folder, spec.ext, &groups, &gone);
                Ok::<_, String>((gone.len(), kept.len()))
            },
            move |result| {
                s.sending.set(false);
                refresh(s, m, frame);
                s.status.set(match result {
                    Ok((n, 0)) => format!("Deleted {}.", m.count(n)),
                    Ok((_, kept)) => format!("{kept} could not be deleted."),
                    Err(e) => e,
                });
            },
        );
    });
}

/// A game's picture: a cart's label, or its first letter.
#[component]
pub fn Cover(name: Signal<String, LocalStorage>) -> impl IntoView {
    let covers = State::current().games.covers;
    let file = move || {
        covers.track();
        Some(cover_file(&name.get())).filter(|f| f.exists()).map(|f| f.to_string_lossy().into_owned())
    };
    let letter = move || title(&name.get()).chars().find(|c| c.is_alphanumeric()).unwrap_or('?').to_uppercase().to_string();
    // The same game keeps its colour.
    let tone = move || name.with(|n| n.bytes().fold(0usize, |a, b| a * 31 % 9973 + usize::from(b)) % 5);
    view! {
        if move || file().is_some() {
            image(class = "fill", src = file)
        } else {
            box(class = "letter", class:t0 = move || tone() == 0, class:t1 = move || tone() == 1, class:t2 = move || tone() == 2, class:t3 = move || tone() == 3, class:t4 = move || tone() == 4) {
                text {{letter}}
            }
        }
    }
}

/// A group: four of its covers, its name and size.
#[component]
fn GroupTile(m: Library, file: String) -> impl IntoView {
    let title = list::title(&file).to_string();
    let key = RwSignal::new_local(file);
    let members = move || key.with(|file| m.groups.get(file)).map(|g| g.members).unwrap_or_default();
    let games = m.games();
    view! {
        Tap(class = "folder", on:click = move |_| { m.system.set(""); m.open.set(Some(key.get_untracked())) }) {
            if move || games {
                column(class = "mosaic") {
                    for name in move || members().into_iter().take(4).collect::<Vec<_>>(), key = |n: &String| n.clone() {
                        box(class = "piece") { Cover(name = Signal::stored_local(name)) }
                    }
                }
            } else {
                box(class = "art wide") { Icon(d = icons::MUSIC, size = 34) }
            }
            text(class = "strong") {{title}}
            text(class = "dim") {{move || m.count(members().len())}}
        }
    }
}

/// A game or a song: a tap plays it, or selects it; the dots open its sheet.
#[component]
fn ItemTile(m: Library, file: FileInfo) -> impl IntoView {
    let s = State::current();
    let games = m.games();
    let (name, sub) = if games { (title(&file.name), console(&file.name).to_string()) } else { song(&file.name) };
    let sub = if sub.is_empty() { size_text(file.size) } else { sub };
    let label = name.clone();
    let key = RwSignal::new_local(file.name);
    let words = RwSignal::new_local((name.clone(), sub, format!("More for {name}")));
    let (name, sub) = (move || words.get().0, move || words.get().1);
    let marked = Signal::derive_local(move || m.selecting.get() && m.marked.with(|all| key.with(|k| all.contains(k))));
    let now = move || s.now.with(|now| now.as_ref().is_some_and(|now| key.with(|k| k.eq_ignore_ascii_case(if games { &now.game } else { &now.song }))));
    let tap = move |_: &mut EventCx<'_, events::Click>| {
        let name = key.get_untracked();
        if m.selecting.get_untracked() {
            m.marked.update(|all| match all.iter().position(|n| *n == name) {
                Some(at) => {
                    all.remove(at);
                }
                None => all.push(name),
            });
        } else if games || s.now.with_untracked(Option::is_some) {
            play(s, m, name);
        } else {
            m.marked.set(vec![name]);
            m.sheet.set(true);
        }
    };
    let more = move |_: &mut EventCx<'_, events::Click>| {
        m.marked.set(vec![key.get_untracked()]);
        m.sheet.set(true);
    };
    view! {
        if move || games {
            column(class = "game", class:on = now) {
                Tap(class = "hit", label = label.clone(), class:on = move || marked.get(), on:click = tap) {
                    Cover(name = Signal::derive_local(move || key.get()))
                    if move || marked.get() {
                        box(class = "tick") { Icon(d = icons::CHECK, size = 16) }
                    }
                    if move || !m.selecting.get() {
                        box(class = "playbadge") { Icon(d = icons::PLAY, size = 22) }
                    }
                }
                row(class = "row") {
                    column(class = "grow") {
                        text(class = "strong") {{name}}
                        text(class = "dim") {{sub}}
                    }
                    Tap(class = "dots", label = words.get_untracked().2, on:click = more) { Icon(d = icons::DOTS, size = 22) }
                }
            }
        } else {
            row(class = "item", class:on = now) {
                if move || marked.get() {
                    box(class = "check") { Icon(d = icons::CHECK, size = 16) }
                }
                Tap(class = "words", on:click = tap) {
                    text(class = "strong") {{name}}
                    text(class = "dim") {{sub}}
                }
                Tap(class = "dots", label = words.get_untracked().2, on:click = more) { Icon(d = icons::DOTS, size = 22) }
            }
        }
    }
}

#[component]
fn AlsoChip(m: Library, file: String) -> impl IntoView {
    let title = list::title(&file).to_string();
    let key = RwSignal::new_local(file);
    let on = Signal::derive_local(move || m.also.with(|a| key.with(|k| a.contains(k))));
    let flip = move |_: &mut EventCx<'_, events::Click>| {
        let file = key.get_untracked();
        m.also.update(|a| match a.iter().position(|f| *f == file) {
            Some(at) => {
                a.remove(at);
            }
            None => a.push(file),
        });
    };
    view! { Chip(name = title, on = on, on:click = flip) }
}

/// The game that runs, and a button to stop it.
#[component]
pub fn GameCard() -> impl IntoView {
    let s = State::current();
    let game = Signal::derive_local(move || s.now.with(|now| now.as_ref().map(|now| now.game.clone()).unwrap_or_default()));
    view! {
        if move || !game.with(String::is_empty) {
            row(class = "card player") {
                box(class = "coverart") { Cover(name = game) }
                column(class = "grow") {
                    text(class = "live") {"Playing on the frame"}
                    text(class = "strong") {{move || title(&game.get())}}
                }
                Tap(class = "quiet", on:click = move |_| do_now(s, "stop".into())) { text {"Stop"} }
            }
        }
    }
}

#[component]
pub fn LibraryPage(m: Library) -> impl IntoView {
    let s = State::current();
    let spec = m.spec;
    let games = m.games();
    let busy = Signal::derive_local(move || s.sending.get());
    let new = Signal::derive_local(move || s.now.with(Option::is_some));
    let marked = Signal::derive_local(move || m.marked.get());
    let group_title = move || m.open.get().map(|f| list::title(&f).to_string()).unwrap_or_default();
    let new_group = move |_: &mut EventCx<'_, events::Click>| {
        name(s, spec.new, spec.example, move |title| {
            if let Some(file) = m.groups.named(s, &title) {
                m.open.set(Some(file));
            }
        });
    };
    let delete_group = move |_: &mut EventCx<'_, events::Click>| {
        let Some(file) = m.open.get_untracked() else { return };
        ask(s, format!("Delete the {} {}?", spec.group, list::title(&file)), format!("Only the {} goes. Its {} stay on the frame.", spec.group, spec.many), move || {
            m.groups.delete(s, file.clone());
            m.leave();
        });
    };
    let play_all = move |_: &mut EventCx<'_, events::Click>| if let Some(file) = m.open.get_untracked() { do_now(s, format!("playlist {file}")) };
    let start_select = move |_: &mut EventCx<'_, events::Click>| m.selecting.set(true);
    let empty = move || match (m.files.with(|f| f.as_ref().map(Vec::len)), m.open.get()) {
        (None, _) => None,
        (Some(0), _) => Some(spec.empty.to_string()),
        (_, Some(_)) if m.shown().is_empty() => Some(format!("Nothing here yet. Open a {}'s menu to put it in this {}.", spec.one, spec.group)),
        _ => None,
    };
    let sheet_title = move || match marked.get().as_slice() {
        [one] => if games { title(one) } else { song(one).0 },
        many => m.count(many.len()),
    };
    let sheet_sub = move || match marked.get().as_slice() {
        [one] => if games { console(one).to_string() } else { song(one).1 },
        _ => String::new(),
    };
    view! {
        column(class = "page") {
            if move || m.selecting.get() {
                row(class = "top") {
                    Round(icon = icons::X, label = "Stop selecting", on:click = move |_| m.stop_selecting())
                    text(class = "title grow") {{move || format!("{} selected", marked.with(Vec::len))}}
                    Tap(class = "plain", on:click = move |_| m.marked.set(m.shown().into_iter().map(|f| f.name).collect())) { text {"All"} }
                }
            } else {
                if move || m.open.get().is_some() {
                    row(class = "top") {
                        Round(icon = icons::BACK, label = "Back", on:click = move |_| m.leave())
                        column(class = "grow") {
                            text(class = "title") {{group_title}}
                            text(class = "dim") {{move || m.count(m.shown().len())}}
                        }
                        Tap(class = "plain", on:click = start_select) { text {"Select"} }
                        if move || m.open.get().is_some_and(|g| m.groups.is_list(&g)) {
                            Round(icon = icons::TRASH, label = "Delete this one", disabled = busy, on:click = delete_group)
                        }
                    }
                } else {
                    row(class = "top") {
                        text(class = "title grow") {{spec.heading}}
                        if move || s.frame.get().is_some() {
                            Tap(class = "plain", on:click = start_select) { text {"Select"} }
                            Round(icon = icons::SEARCH, label = "Search", on:click = move |_| m.search.set(Some(String::new())))
                        }
                    }
                }
            }
            column(class = "body") {
                if move || m.search.get().is_some() {
                    SearchField(search = m.search)
                }
                if move || s.frame.get().is_none() {
                    NoFrame(text = "Connect to your frame to see what is on it.")
                } else {
                    if move || m.open.get().is_none() && !m.selecting.get() && m.search.get().is_none() {
                        if move || games { GameCard() } else { Player() }
                        if move || !games || new.get() {
                            text(class = "h2") {{spec.groups}}
                            row(class = "albums") {
                                for file in move || m.groups.all.with(|all| all.iter().map(|g| g.file.clone()).collect::<Vec<_>>()), key = |f: &String| f.clone() {
                                    GroupTile(m = m, file = file)
                                }
                                Tap(class = "folder", on:click = new_group) {
                                    box(class = "mosaic new") { Icon(d = icons::PLUS, size = 30) }
                                    text(class = "strong") {{spec.new}}
                                }
                            }
                        }
                        text(class = "h2") {{format!("All {}", spec.many)}}
                        if move || games && m.systems().len() > 1 {
                            row(class = "chips") {
                                Chip(name = "All", on = Signal::derive_local(move || m.system.get().is_empty()), on:click = move |_| m.system.set(""))
                                for name in move || m.systems(), key = |n: &&'static str| *n {
                                    Chip(name = name, on = Signal::derive_local(move || m.system.get() == name), on:click = move |_| m.system.set(name))
                                }
                            }
                        }
                    }
                    if move || m.open.get().is_some() && !m.selecting.get() {
                        if move || !games && new.get() && !m.shown().is_empty() {
                            Tap(class = "main", on:click = play_all) { Icon(d = icons::PLAY) text {"Play all"} }
                        }
                        if move || games && !m.others().is_empty() {
                            text(class = "dim") {"Narrow it down"}
                            row(class = "chips") {
                                for file in move || m.others(), key = |f: &String| f.clone() {
                                    AlsoChip(m = m, file = file)
                                }
                            }
                        }
                    }
                    if move || empty().is_some() {
                        text(class = "hint") {{move || empty().unwrap_or_default()}}
                    }
                    column(class:cards = move || games, class:list = move || !games, class:card = move || !games && !m.shown().is_empty()) {
                        for file in move || m.shown(), key = |f: &FileInfo| (f.name.clone(), f.size) {
                            ItemTile(m = m, file = file)
                        }
                    }
                    box(class = "gap")
                }
            }
            if move || m.selecting.get() {
                row(class = "actions") {
                    if move || !games || new.get() {
                        Tap(disabled = Signal::derive_local(move || marked.with(Vec::is_empty)), on:click = move |_| m.sheet.set(true)) { Icon(d = icons::ALBUM) text {{format!("Add to {}", spec.group)}} }
                    }
                    Tap(class = "danger", disabled = Signal::derive_local(move || busy.get() || marked.with(Vec::is_empty)), on:click = move |_| ask_delete(s, m, marked.get_untracked())) { Icon(d = icons::TRASH) text {"Delete"} }
                }
            } else {
                if move || s.frame.get().is_some() {
                    Tap(class = "add", disabled = busy, on:click = move |_| choose_files(s, m)) { Icon(d = icons::PLUS) text {"Add"} }
                }
            }
            Sheet(open = m.sheet) {
                SheetContent(side = SheetSide::Bottom, dismiss_control = false, class = "sheet") {
                    row(class = "row") {
                        column(class = "grow") {
                            SheetTitle {{sheet_title}}
                            text(class = "dim") {{sheet_sub}}
                        }
                        Round(icon = icons::X, label = "Close", on:click = move |_| m.sheet.set(false))
                    }
                    if move || !games || new.get() {
                        text(class = "h2") {{spec.groups}}
                        text(class = "hint left") {"Tap to put it in or take it out. It can be in several."}
                        MemberChips(groups = m.groups, names = marked, new_label = spec.new, example = spec.example)
                    }
                    if move || marked.with(|all| all.len() == 1) {
                        row(class = "row two") {
                            if move || games || new.get() {
                                Tap(class = "main", on:click = move |_| if let Some(n) = marked.with_untracked(|all| all.first().cloned()) { m.sheet.set(false); play(s, m, n) }) { Icon(d = icons::PLAY, size = 22) text {"Play"} }
                            }
                            Tap(class = "delete soft", disabled = busy, on:click = move |_| { m.sheet.set(false); ask_delete(s, m, marked.get_untracked()) }) { Icon(d = icons::TRASH, size = 22) text {"Delete"} }
                        }
                    } else {
                        Tap(class = "main", on:click = move |_| m.stop_selecting()) { text {"Done"} }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(title("Christmas/Silent_Night.mp3"), "Silent Night");
        assert_eq!(title("slime_soccer.p8.png"), "slime soccer");
        assert_eq!(song("Erik Satie - Gymnopedie No. 1.mp3"), ("Gymnopedie No. 1".into(), "Erik Satie".into()));
        assert_eq!(song("Jingle.mp3"), ("Jingle".into(), String::new()));
        assert_eq!((console("a.gbc"), console("b.P8.PNG")), ("Game Boy", "PICO-8"));
    }
}
