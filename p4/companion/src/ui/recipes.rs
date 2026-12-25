/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Recipes: what the frame has, with their pictures and tags; one opens to
//! read it and add photos of the meal. New ones come from a link, pasted
//! text or photos of a card or a page (checked line by line first), or are
//! typed.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use zgui::prelude::*;
use zgui::reactive::RenderEffect;
use zgui::vocab::{Key, NamedKey};
use zgui_ui::prelude::*;

use super::library::title;
use super::parts::*;
use super::platform::{self, Picked};
use super::{State, icons, in_background};
use crate::core::draft::{self, Draft};
use crate::core::link::Link;
use crate::core::recipe::{self, Recipe};
use crate::core::{FileKind, Frame, http, photo, scan, sort, web};

const FOLDER: &str = "RECIPES";
/// Longest side of a scan's preview, px: enough to read it by.
const SCAN_SIDE: u32 = 1400;

/// A picture not sent yet, made for the frame's screen.
#[derive(Clone)]
pub struct Waiting {
    file: String,
    jpeg: Arc<Vec<u8>>,
}

/// A photo a recipe was read from: a file, and its width over its height.
#[derive(Clone, PartialEq)]
struct Scan {
    file: String,
    ratio: f32,
}

/// A line read off a photo, to be checked.
#[derive(Clone, PartialEq)]
struct Line {
    /// Which photo.
    scan: usize,
    row: scan::Row,
    checked: bool,
}

#[derive(Clone, Copy)]
pub struct Recipes {
    /// The recipe files; `None` until listed.
    files: RwSignal<Option<Vec<String>>>,
    /// What they say, once read.
    read: RwSignal<HashMap<String, Recipe>>,
    /// The pictures in the folder (`<recipe>.jpg`, `<recipe>_2.jpg`).
    pictures: RwSignal<Vec<String>>,
    /// Changes when a picture arrives here.
    kept: RwSignal<u64>,
    tag: RwSignal<String>,
    search: RwSignal<Option<String>, LocalStorage>,
    /// The one opened.
    open: RwSignal<Option<String>>,
    /// The sheets: ways to add one, and to take a photo of the meal.
    pub(super) adding: RwSignal<bool, LocalStorage>,
    pasting: RwSignal<bool, LocalStorage>,
    pasted: RwSignal<String, LocalStorage>,
    picturing: RwSignal<bool, LocalStorage>,
    /// The recipe being written: its file on the frame ("" for a new one).
    editing: RwSignal<Option<String>>,
    /// Changes when the editor is to show another recipe.
    fields: RwSignal<Recipe>,
    /// Pictures to send once the recipe is saved.
    waiting: RwSignal<Vec<Waiting>>,
    /// The photos it is read from, and their lines while they are checked.
    scans: RwSignal<Vec<Scan>>,
    lines: RwSignal<Vec<Line>>,
}

impl Recipes {
    pub(super) fn new() -> Self {
        Recipes {
            files: RwSignal::new(None),
            read: RwSignal::new(HashMap::new()),
            pictures: RwSignal::new(Vec::new()),
            kept: RwSignal::new(0),
            tag: RwSignal::new(String::new()),
            search: RwSignal::new_local(None),
            open: RwSignal::new(None),
            adding: RwSignal::new_local(false),
            pasting: RwSignal::new_local(false),
            pasted: RwSignal::new_local(String::new()),
            picturing: RwSignal::new_local(false),
            editing: RwSignal::new(None),
            fields: RwSignal::new(Recipe::default()),
            waiting: RwSignal::new(Vec::new()),
            scans: RwSignal::new(Vec::new()),
            lines: RwSignal::new(Vec::new()),
        }
    }

    pub fn forget_frame(self) {
        FETCH.fetch_add(1, Ordering::Relaxed);
        self.files.set(None);
        self.read.set(HashMap::new());
        self.pictures.set(Vec::new());
        self.open.set(None);
        // One not saved yet belongs to no frame.
        if self.editing.get_untracked().is_some_and(|file| !file.is_empty()) {
            self.editing.set(None);
        }
    }

    pub fn deep(self) -> bool {
        self.open.get().is_some() || self.editing.get().is_some() || self.lines.with(|l| !l.is_empty())
    }

    /// One page back, if there is one.
    pub fn back(self) -> bool {
        if self.lines.with_untracked(|l| !l.is_empty()) {
            self.drop_scans();
        } else if self.editing.get_untracked().is_some() {
            self.editing.set(None);
        } else if self.open.get_untracked().is_some() {
            self.open.set(None);
        } else {
            return false;
        }
        true
    }

    /// Open the editor on `r`, the frame's file `name` ("" for a new one).
    fn edit(self, name: String, r: Recipe, waiting: Vec<Waiting>) {
        self.waiting.set(waiting);
        self.fields.set(r);
        self.editing.set(Some(name));
    }

    fn drop_scans(self) {
        self.lines.set(Vec::new());
        for scan in self.scans.get_untracked() {
            let _ = std::fs::remove_file(scan.file);
        }
        self.scans.set(Vec::new());
    }

    /// The pictures of `file`, in order.
    fn pictures_of(self, file: &str) -> Vec<String> {
        self.pictures.with(|all| all.iter().filter(|p| recipe::picture_of(file, p)).cloned().collect())
    }
}

/// Where the frame's picture `name` is kept here.
fn kept_file(name: &str) -> PathBuf {
    platform::cache_dir().join(format!("recipe-pictures/{}", name.to_lowercase()))
}

fn keep(name: &str, jpeg: &[u8]) {
    let to = kept_file(name);
    if let Some(dir) = to.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(to, jpeg);
}

/// Bumped to stop reading (a new listing or another frame).
static FETCH: AtomicU64 = AtomicU64::new(0);

/// List the frame's recipes, then read them and their pictures.
pub fn refresh(s: State, frame: Frame) {
    let m = s.recipes;
    let run = FETCH.fetch_add(1, Ordering::Relaxed) + 1;
    let ui = ui();
    in_background(
        move || {
            let all: Vec<String> = Link::connect(frame.protocol())?.list(FOLDER)?.into_iter().map(|f| f.name).collect();
            let of = |kind| all.iter().filter(|n| FileKind::of(n) == Some(kind)).cloned().collect::<Vec<_>>();
            let (files, pictures) = (of(FileKind::Recipe), of(FileKind::Photo));
            let (names, wanted) = (files.clone(), pictures.clone());
            ui.post(move || {
                m.files.set(Some(files));
                m.pictures.set(pictures);
            });
            for name in names {
                if FETCH.load(Ordering::Relaxed) != run {
                    return Ok(());
                }
                if let Ok(text) = http::recipe(frame.http(), &name) {
                    ui.post(move || m.read.update(|read| { read.insert(name, Recipe::parse(&text)); }));
                }
            }
            for name in wanted.iter().filter(|n| !kept_file(n).exists()) {
                if FETCH.load(Ordering::Relaxed) != run {
                    return Ok(());
                }
                if let Ok(jpeg) = http::recipe_picture(frame.http(), name) {
                    keep(name, &jpeg);
                    ui.post(move || m.kept.update(|n| *n += 1));
                }
            }
            Ok(())
        },
        move |result: Result<(), String>| if let Err(e) = result { s.status.set(e) },
    );
}

/// `picked` as a picture for the frame's screen.
fn made(picked: &Picked) -> Result<Waiting, String> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let (_, jpeg) = photo::prepare(&picked.name, &picked.bytes)?;
    let file = platform::cache_dir().join(format!("meal-{}-{}.jpg", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&file, &jpeg).map_err(|e| e.to_string())?;
    Ok(Waiting { file: file.to_string_lossy().into_owned(), jpeg: Arc::new(jpeg) })
}

/// Open the editor on what `text` holds: a link's recipe, or itself.
pub fn import(s: State, text: String) {
    let m = s.recipes;
    let Some(link) = web::link(&text).map(String::from) else {
        return m.edit(String::new(), sort::sort(&text, false), Vec::new());
    };
    s.sending.set(true);
    s.status.set("Reading the page...".into());
    in_background(
        move || {
            let (recipe, picture) = web::recipe(&link)?;
            Ok((recipe, picture.and_then(|bytes| made(&Picked { name: "Picture from the page.jpg".into(), bytes }).ok())))
        },
        move |result: Result<_, String>| {
            s.sending.set(false);
            match result {
                Ok((recipe, picture)) => {
                    s.status.set(String::new());
                    m.edit(String::new(), recipe, picture.into_iter().collect());
                }
                Err(e) => s.status.set(e),
            }
        },
    );
}

/// Read `photos` of a card or a page on this device, for checking.
fn read_photos(s: State, photos: Vec<Picked>) {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let m = s.recipes;
    s.sending.set(true);
    s.status.set("Reading the photo...".into());
    let progress = ui();
    in_background(
        move || {
            let dir = platform::data_dir();
            if !scan::ready(&dir) {
                progress.post(move || s.status.set("Downloading the reader, this once...".into()));
                let shown = std::cell::Cell::new(0);
                scan::download(&dir, |part| {
                    let percent = (part * 100.0) as u32;
                    if shown.replace(percent) != percent {
                        progress.post(move || s.progress.set(Some(part)));
                    }
                })?;
                progress.post(move || {
                    s.progress.set(None);
                    s.status.set("Reading the photo...".into());
                });
            }
            let (mut lines, mut scans) = (Vec::new(), Vec::new());
            for (n, picked) in photos.iter().enumerate() {
                let (rows, upright) = scan::read(&dir, &photo::open(&picked.name, &picked.bytes)?)?;
                let rows = rows.into_iter().filter(|r| !r.text.trim().is_empty());
                lines.extend(rows.map(|row| Line { scan: n, checked: row.unsure.is_empty(), row }));
                let small = upright.thumbnail(SCAN_SIDE, SCAN_SIDE).to_rgb8();
                let file = platform::cache_dir().join(format!("kameno-scan-{}-{}.png", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
                small.save(&file).map_err(|e| e.to_string())?;
                scans.push(Scan { file: file.to_string_lossy().into_owned(), ratio: small.width() as f32 / small.height() as f32 });
            }
            if lines.is_empty() {
                return Err("No text found on the photo. Take it closer, in good light.".into());
            }
            Ok((lines, scans))
        },
        move |result: Result<_, String>| {
            s.sending.set(false);
            s.progress.set(None);
            match result {
                Ok((lines, scans)) => {
                    s.status.set(String::new());
                    m.drop_scans();
                    m.scans.set(scans);
                    m.lines.set(lines);
                }
                Err(e) => s.status.set(e),
            }
        },
    );
}

/// What to do with photos from the camera or the gallery.
type Then = fn(State, Vec<Picked>);

fn photos(s: State, camera: bool, then: Then) {
    let ui = ui();
    let done = move |picked: Result<Vec<Picked>, String>| {
        ui.post(move || match picked {
            Err(e) => s.status.set(e),
            Ok(files) if files.is_empty() => {}
            Ok(files) => then(s, files),
        });
    };
    if camera { platform::take_photo(done) } else { platform::pick("image/*", done) }
}

/// `picked` are photos of the meal: sent with the recipe being written, or
/// at once for the one opened.
fn add_pictures(s: State, picked: Vec<Picked>) {
    let m = s.recipes;
    let writing = m.editing.get_untracked().is_some();
    let (Some(frame), Some(file)) = (s.frame.get_untracked(), m.open.get_untracked().or(writing.then(String::new))) else { return };
    let mut taken = m.pictures.get_untracked();
    s.sending.set(true);
    s.status.set(if writing { "Opening the photo..." } else { "Sending the photo..." }.into());
    in_background(
        move || {
            let made = picked.iter().map(made).collect::<Result<Vec<_>, _>>()?;
            if !writing {
                for picture in &made {
                    taken.push(send_picture(frame, &file, &taken, picture)?);
                }
            }
            Ok(made)
        },
        move |result: Result<Vec<Waiting>, String>| {
            s.sending.set(false);
            match result {
                Ok(made) => {
                    s.status.set(String::new());
                    if writing {
                        m.waiting.update(|w| w.extend(made));
                    }
                }
                Err(e) => s.status.set(e),
            }
            if !writing {
                refresh(s, frame);
            }
        },
    );
}

/// Send `picture` as another one of recipe `file`; its name there.
fn send_picture(frame: Frame, file: &str, taken: &[String], picture: &Waiting) -> Result<String, String> {
    let to = recipe::picture_name(file, taken);
    let reply = http::upload_recipe_picture(frame.http(), &to, &picture.jpeg)?;
    if !reply.ok() {
        return Err(reply.body);
    }
    keep(&to, &picture.jpeg);
    let _ = std::fs::remove_file(&picture.file);
    Ok(to)
}

/// Send the recipe in the editor; a renamed one replaces its old file.
fn save_recipe(s: State, r: Recipe) {
    let m = s.recipes;
    let Some(old) = m.editing.get_untracked() else { return };
    let Some(frame) = s.frame.get_untracked() else {
        return s.status.set("Not connected to a frame yet. Your recipe waits here.".into());
    };
    if r.title.is_empty() {
        return s.status.set("Give it a title first.".into());
    }
    // Not over another recipe.
    let taken: Vec<String> = m.files.get_untracked().unwrap_or_default().into_iter().map(|t| t.to_ascii_lowercase()).collect();
    let base = r.file_name();
    let stem = base.trim_end_matches(".txt").to_string();
    let name = (1..100)
        .map(|k| if k == 1 { base.clone() } else { format!("{stem}_{k}.txt") })
        .find(|n| n.eq_ignore_ascii_case(&old) || !taken.contains(&n.to_ascii_lowercase()))
        .unwrap_or(base);
    let pictures = m.pictures.get_untracked();
    let waiting = m.waiting.get_untracked();
    s.sending.set(true);
    s.status.set("Saving...".into());
    in_background(
        {
            let name = name.clone();
            move || {
                let reply = http::upload(frame.http(), "", &name, r.text().as_bytes(), |_| {})?;
                if !reply.ok() {
                    return Err(reply.body);
                }
                let mut taken = pictures.clone();
                if !old.is_empty() && !old.eq_ignore_ascii_case(&name) {
                    let mut link = Link::connect(frame.protocol())?;
                    link.delete(&format!("{FOLDER}/{old}"))?;
                    // Its pictures follow it.
                    for p in pictures.iter().filter(|p| recipe::picture_of(&old, p)) {
                        let new = recipe::renamed_picture(&old, &name, p);
                        link.rename(&format!("{FOLDER}/{p}"), &format!("{FOLDER}/{new}"))?;
                        let _ = std::fs::rename(kept_file(p), kept_file(&new));
                        taken.push(new);
                    }
                }
                let mut missed = 0;
                for picture in &waiting {
                    match send_picture(frame, &name, &taken, picture) {
                        Ok(sent) => taken.push(sent),
                        Err(_) => missed += 1,
                    }
                }
                Ok(missed)
            }
        },
        move |result: Result<usize, String>| {
            s.sending.set(false);
            match result {
                Ok(missed) => {
                    m.editing.set(None);
                    m.waiting.set(Vec::new());
                    m.open.set(Some(name.clone()));
                    s.status.set(match missed {
                        0 => format!("Saved {}.", title(&name)),
                        n => format!("Saved {}, but {n} of its photos did not arrive. Add them again.", title(&name)),
                    });
                }
                Err(e) => s.status.set(e),
            }
            refresh(s, frame);
        },
    );
}

/// Delete `files` in the recipes folder; `whole`: a recipe, so its page
/// closes.
fn delete(s: State, files: Vec<String>, whole: bool) {
    let m = s.recipes;
    let Some(frame) = s.frame.get_untracked() else { return };
    s.sending.set(true);
    in_background(
        move || {
            let mut link = Link::connect(frame.protocol())?;
            for file in &files {
                link.delete(&format!("{FOLDER}/{file}"))?;
                let _ = std::fs::remove_file(kept_file(file));
            }
            Ok(())
        },
        move |result: Result<(), String>| {
            s.sending.set(false);
            match result {
                Ok(()) if whole => {
                    m.open.set(None);
                    s.status.set("Deleted the recipe.".into());
                }
                Ok(()) => {}
                Err(e) => s.status.set(e),
            }
            refresh(s, frame);
        },
    );
}

/// The picture kept of `name`, if it is here.
#[component]
fn Picture(name: Signal<Option<String>, LocalStorage>) -> impl IntoView {
    let kept = State::current().recipes.kept;
    let file = move || {
        kept.track();
        name.get().map(|n| kept_file(&n)).filter(|f| f.exists()).map(|f| f.to_string_lossy().into_owned())
    };
    view! {
        if move || file().is_some() {
            image(class = "fill", src = file)
        } else {
            box(class = "fill blank") { Icon(d = icons::RECIPE) }
        }
    }
}

/// A recipe's card: its picture, or a place for one.
#[component]
fn RecipeCard(file: String) -> impl IntoView {
    let m = State::current().recipes;
    let key = RwSignal::new_local(file);
    let first = Signal::derive_local(move || key.with(|file| m.pictures_of(file)).into_iter().next());
    let read = move || m.read.with(|read| key.with(|file| read.get(file).cloned()));
    let name = move || read().map_or_else(|| key.with(|file| title(file)), |r| r.title);
    let tags = move || read().map(|r| r.tags.join(", ")).unwrap_or_default();
    let add = move |ev: &mut EventCx<'_, events::Click>| {
        ev.stop_propagation();
        m.open.set(Some(key.get_untracked()));
        m.picturing.set(true);
    };
    view! {
        Tap(class = "recipe", on:click = move |_| m.open.set(Some(key.get_untracked()))) {
            if move || first.get().is_some() {
                box(class = "cover wide") { Picture(name = first) }
            } else {
                Tap(class = "nopic", on:click = add) { Icon(d = icons::CAM, size = 26) text {"Add a photo"} }
            }
            text(class = "strong") {{name}}
            if move || !tags().is_empty() { text(class = "dim") {{tags}} }
        }
    }
}

/// The photos of the meal: a strip to add to and take from.
#[component]
fn Meals(file: Signal<String, LocalStorage>) -> impl IntoView {
    let s = State::current();
    let m = s.recipes;
    let sent = move || {
        let file = file.get();
        if file.is_empty() { Vec::new() } else { m.pictures_of(&file) }
    };
    let waiting = move || m.waiting.get().into_iter().map(|w| w.file).collect::<Vec<_>>();
    view! {
        row(class = "strip") {
            for name in move || sent(), key = |n: &String| n.clone() {
                Meal(name = name)
            }
            for path in move || waiting(), key = |f: &String| f.clone() {
                box(class = "meal") {
                    image(class = "fill", src = path.clone())
                    Tap(class = "unpin", label = "Leave this photo out", on:click = move |_| m.waiting.update(|w| w.retain(|w| w.file != path))) { Icon(d = icons::X, size = 16) }
                }
            }
            Tap(class = "meal new", on:click = move |_| m.picturing.set(true)) { Icon(d = icons::CAM, size = 26) text {"Add"} }
        }
    }
}

#[component]
fn Meal(name: String) -> impl IntoView {
    let s = State::current();
    let key = RwSignal::new_local(name.clone());
    let remove = move |_: &mut EventCx<'_, events::Click>| {
        let name = key.get_untracked();
        ask(s, "Delete this photo?".into(), "It goes from the frame. The recipe stays.", move || delete(s, vec![name.clone()], false));
    };
    view! {
        box(class = "meal") {
            Picture(name = Signal::derive_local(move || Some(key.get())))
            Tap(class = "unpin", label = "Delete this photo", on:click = remove) { Icon(d = icons::X, size = 16) }
        }
    }
}

/// Where a photo of the meal comes from. Without a camera, straight to the
/// pictures.
#[component]
pub fn PictureSheet() -> impl IntoView {
    let s = State::current();
    let m = s.recipes;
    let take = move |camera: bool| {
        m.picturing.set(false);
        photos(s, camera, add_pictures);
    };
    view! {
        Sheet(open = m.picturing) {
            SheetContent(side = SheetSide::Bottom, dismiss_control = false, class = "sheet") {
                row(class = "row") {
                    SheetTitle {"Photo of the meal"}
                    spacer()
                    Round(icon = icons::X, label = "Close", on:click = move |_| m.picturing.set(false))
                }
                if move || platform::CAMERA {
                    OptionRow(icon = icons::CAM, colour = "green", title = "Take a photo", text = "Of the finished dish", on:click = move |_| take(true))
                }
                OptionRow(icon = icons::PHOTO, colour = "blue", title = "Choose photos", text = format!("From this {}, one or more", platform::DEVICE), on:click = move |_| take(false))
            }
        }
    }
}

/// The ways to begin a recipe: opened from here and from Home.
#[component]
pub fn AddRecipeSheet() -> impl IntoView {
    let s = State::current();
    let m = s.recipes;
    // A link just copied is offered by itself.
    let copied = RwSignal::new_local(None::<String>);
    let clipboard = try_use_clipboard();
    let looking = RenderEffect::new(move |_| {
        if let (true, Some(clipboard)) = (m.adding.get(), clipboard.as_ref()) {
            clipboard.read_text(ClipboardKind::Standard, move |text| {
                let _ = copied.try_set(text.and_then(|t| web::link(&t).map(String::from)));
            });
        }
    });
    on_cleanup_local(move || drop(looking));
    let site = move || copied.get().and_then(|l| l.split('/').nth(2).map(|h| h.trim_start_matches("www.").to_string())).unwrap_or_default();
    let read_it = RwSignal::new_local(if scan::ready(&platform::data_dir()) {
        format!("Read on this {}, then you check it", platform::DEVICE)
    } else {
        format!("Read on this {}, then you check it. Downloads the reader once ({} MB)", platform::DEVICE, scan::DOWNLOAD_MB)
    });
    let paste = move |_: &mut EventCx<'_, events::Click>| {
        let given = m.pasted.get_untracked();
        if !given.trim().is_empty() {
            m.pasting.set(false);
            import(s, given);
        }
    };
    let get_it = move |_: &mut EventCx<'_, events::Click>| if let Some(link) = copied.get_untracked() {
        m.adding.set(false);
        import(s, link);
    };
    view! {
        Sheet(open = m.adding) {
            SheetContent(side = SheetSide::Bottom, dismiss_control = false, class = "sheet") {
                row(class = "row") {
                    SheetTitle {"Add a recipe"}
                    spacer()
                    Round(icon = icons::X, label = "Close", on:click = move |_| m.adding.set(false))
                }
                if move || copied.get().is_some() {
                    row(class = "card copied") {
                        Icon(d = icons::LINK, size = 22)
                        column(class = "grow") {
                            text(class = "dim") {"Link you copied"}
                            text(class = "strong") {{site}}
                        }
                        Tap(class = "main short", on:click = get_it) { text {"Get it"} }
                    }
                }
                if move || platform::CAMERA {
                    OptionRow(icon = icons::CAM, colour = "green", title = "Photograph a card or book", text = read_it.get_untracked(), on:click = move |_| { m.adding.set(false); photos(s, true, read_photos) })
                    OptionRow(icon = icons::PHOTO, colour = "mint", title = "Use photos of a card", text = "That you took before", on:click = move |_| { m.adding.set(false); photos(s, false, read_photos) })
                } else {
                    OptionRow(icon = icons::PHOTO, colour = "green", title = "Photos of a card or book", text = read_it.get_untracked(), on:click = move |_| { m.adding.set(false); photos(s, false, read_photos) })
                }
                OptionRow(icon = icons::LINK, colour = "blue", title = "Paste a link or a recipe", text = "From almost any recipe site", on:click = move |_| { m.adding.set(false); m.pasted.set(String::new()); m.pasting.set(true) })
                OptionRow(icon = icons::PEN, colour = "amber", title = "Write it yourself", text = "Title, photos, ingredients, steps", on:click = move |_| { m.adding.set(false); m.edit(String::new(), Recipe::default(), Vec::new()) })
            }
        }
        Dialog(open = m.pasting) {
            DialogContent(class = "dialog", dismiss_control = false) {
                DialogTitle {"Paste a link or a recipe"}
                Textarea(value = m.pasted, label = "Link or recipe", placeholder = "https://...", class = "input tall")
                Tap(class = "main", on:click = paste) { text {"Get the recipe"} }
                Tap(class = "quiet", on:click = move |_| m.pasting.set(false)) { text {"Cancel"} }
            }
        }
    }
}

/// One recipe to read, with its photos.
#[component]
fn RecipePage() -> impl IntoView {
    let s = State::current();
    let m = s.recipes;
    let file = Signal::derive_local(move || m.open.get().unwrap_or_default());
    let hero = Signal::derive_local(move || m.pictures_of(&file.get()).into_iter().next());
    let read = move || m.read.with(|read| read.get(&file.get()).cloned()).unwrap_or_default();
    let name = move || Some(read().title).filter(|t| !t.is_empty()).unwrap_or_else(|| title(&file.get()));
    let about = move || {
        let r = read();
        r.notes.into_iter().chain((!r.tags.is_empty()).then(|| r.tags.join(", "))).collect::<Vec<_>>().join("\n")
    };
    let busy = Signal::derive_local(move || s.sending.get());
    let remove = move |_: &mut EventCx<'_, events::Click>| {
        let mut files = vec![file.get_untracked()];
        files.extend(m.pictures_of(&files[0]));
        ask(s, format!("Delete {}?", name()), "The recipe and its photos go from the frame. This cannot be undone.", move || delete(s, files.clone(), true));
    };
    let edit = move |_: &mut EventCx<'_, events::Click>| {
        let file = file.get_untracked();
        match m.read.with_untracked(|read| read.get(&file).cloned()) {
            Some(r) => m.edit(file, r, Vec::new()),
            None => s.status.set("Still reading it from the frame...".into()),
        }
    };
    view! {
        column(class = "page over") {
            column(class = "body flush") {
                box(class = "hero") {
                    if move || hero.get().is_some() {
                        Picture(name = hero)
                    } else {
                        Tap(class = "bare", on:click = move |_| m.picturing.set(true)) { Icon(d = icons::CAM, size = 34) text(class = "strong") {"Add a photo of the meal"} }
                    }
                    Round(icon = icons::BACK, class = "shade", label = "Back", on:click = move |_| m.open.set(None))
                }
                column(class = "inside") {
                    column {
                        text(class = "title") {{name}}
                        text(class = "dim about-meal") {{about}}
                    }
                    text(class = "h2") {"Photos of the meal"}
                    Meals(file = file)
                    if move || !read().ingredients.is_empty() {
                        text(class = "h2") {"Ingredients"}
                        Listed(lines = Signal::derive_local(move || read().ingredients), numbers = false)
                    }
                    if move || !read().steps.is_empty() {
                        text(class = "h2") {"Steps"}
                        Listed(lines = Signal::derive_local(move || read().steps), numbers = true)
                    }
                    box(class = "gap low")
                }
            }
            row(class = "actions") {
                Tap(disabled = busy, on:click = move |_| m.picturing.set(true)) { Icon(d = icons::CAM) text {"Add photo"} }
                Tap(disabled = busy, on:click = edit) { Icon(d = icons::PEN) text {"Edit"} }
                Tap(class = "danger", disabled = busy, on:click = remove) { Icon(d = icons::TRASH) text {"Delete"} }
            }
        }
    }
}

/// The ingredients or the steps, under the names of the dish's parts.
#[component]
fn Listed(lines: Signal<Vec<String>, LocalStorage>, numbers: bool) -> impl IntoView {
    // Where it is, whether it is a name, and what it says.
    let shown = move || {
        let lines = lines.get();
        let line = |(i, (n, l)): (usize, (Option<usize>, &String))| match n {
            None => (i, true, l.trim_end_matches(':').to_string()),
            Some(n) if numbers => (i, false, format!("{n}. {l}")),
            Some(_) => (i, false, l.clone()),
        };
        recipe::numbered(&lines).enumerate().map(line).collect::<Vec<_>>()
    };
    view! {
        column(class = "card plainlist") {
            for line in move || shown(), key = |l: &(usize, bool, String)| l.clone() { text(class = if line.1 { "partname" } else { "" }) {{line.2.clone()}} }
        }
    }
}

/// A tag of the recipe being written, on or off.
#[component]
fn TagChip(tag: String, tags: RwSignal<Vec<String>, LocalStorage>) -> impl IntoView {
    let key = RwSignal::new_local(tag.clone());
    let at = move || tags.with(|all| key.with(|k| all.iter().position(|t| t.eq_ignore_ascii_case(k))));
    let flip = move |_: &mut EventCx<'_, events::Click>| match at() {
        Some(n) => tags.update(|all| { all.remove(n); }),
        None => tags.update(|all| all.push(key.get_untracked())),
    };
    view! { Chip(name = tag, on = Signal::derive_local(move || at().is_some()), on:click = flip) }
}

/// The editor's three pages.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Dish,
    Ingredients,
    Steps,
}

/// The ingredients and the steps being written, and the sheet over them.
#[derive(Clone, Copy)]
struct Editor {
    ingredients: RwSignal<Draft, LocalStorage>,
    steps: RwSignal<Draft, LocalStorage>,
    /// A row just made, to type in at once.
    fresh: RwSignal<Option<(bool, u32)>, LocalStorage>,
    /// The ingredient whose amount is chosen.
    measuring: RwSignal<Option<u32>, LocalStorage>,
    measure_open: RwSignal<bool, LocalStorage>,
}

/// The colours that tell the dish's parts apart.
const COLOURS: [&str; 5] = ["var(--blue)", "var(--amber)", "var(--green)", "var(--red)", "var(--mint)"];

impl Editor {
    fn new() -> Self {
        Editor {
            ingredients: RwSignal::new_local(Draft::new(&[], true)),
            steps: RwSignal::new_local(Draft::new(&[], false)),
            fresh: RwSignal::new_local(None),
            measuring: RwSignal::new_local(None),
            measure_open: RwSignal::new_local(false),
        }
    }

    fn list(self, steps: bool) -> RwSignal<Draft, LocalStorage> {
        if steps { self.steps } else { self.ingredients }
    }

    /// Change a list; the row that `change` returns is typed in next.
    fn add(self, steps: bool, change: impl FnOnce(&mut Draft) -> u32) {
        let mut row = 0;
        self.list(steps).update(|d| row = change(d));
        self.fresh.set(Some((steps, row)));
    }

    /// `text` was typed in row `id`. A new line is a new row: a phone's
    /// keyboard sends no key for it.
    fn typed(self, steps: bool, id: u32, text: &str) {
        let (first, more) = text.split_once('\n').map_or((text, None), |(first, more)| (first, Some(more)));
        self.list(steps).update(|d| if let Some(r) = d.get_mut(id) { r.text = first.into() });
        if let Some(more) = more {
            self.add(steps, |d| more.split('\n').fold(id, |after, line| d.add_after(after, line.trim(), !steps)));
        }
    }

    fn enter(self, steps: bool, id: u32, ev: &mut EventCx<'_, events::KeyDown>) {
        if matches!(ev.key, Key::Named(NamedKey::Enter)) {
            ev.prevent_default();
            self.add(steps, |d| d.add_after(id, "", !steps));
        }
    }

    /// A part's colour, the same among the ingredients and the steps.
    fn colour(self, name: &str) -> &'static str {
        let mut names = self.ingredients.with(Draft::names);
        for name in self.steps.with(Draft::names) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        COLOURS[names.iter().position(|n| n == name.trim()).unwrap_or(0) % COLOURS.len()]
    }

    /// The parts that only the other list has.
    fn missing(self, steps: bool) -> Vec<String> {
        let here = self.list(steps).with(Draft::names);
        self.list(!steps).with(Draft::names).into_iter().filter(|n| !here.contains(n)).collect()
    }
}

/// Put the cursor in `field` when row `id` was just made.
fn type_here(e: Editor, steps: bool, id: u32, field: NodeRef) {
    let typing = RenderEffect::new(move |_| {
        if field.get().is_some() && e.fresh.get() == Some((steps, id)) {
            e.fresh.set(None);
            field.focus();
        }
    });
    on_cleanup_local(move || drop(typing));
}

/// An ingredient: its amount to tap, and its name.
#[component]
fn IngredientRow(e: Editor, id: u32) -> impl IntoView {
    let list = e.ingredients;
    let field = NodeRef::new();
    type_here(e, false, id, field);
    let amount = move || list.with(|d| d.get(id).map(|r| r.amount.clone())).unwrap_or_default();
    let text = Signal::derive_local(move || list.with(|d| d.get(id).map(|r| r.text.clone())).unwrap_or_default());
    let measure = move |_: &mut EventCx<'_, events::Click>| {
        list.update(|d| d.part_amount(id));
        e.measuring.set(Some(id));
        e.measure_open.set(true);
    };
    view! {
        row(class = "ingredient") {
            Tap(class = "amount", class:none = move || amount().is_empty(), label = "How much", on:click = measure) {
                text {{move || Some(amount()).filter(|a| !a.is_empty()).unwrap_or_else(|| "How much?".into())}}
            }
            Textarea(value = Binding::controlled(text, move |t: String| e.typed(false, id, &t)), label = "Ingredient", placeholder = "flour", node_ref = field, class = "input grow", on:key_down = move |ev| e.enter(false, id, ev))
            Round(icon = icons::X, size = 18, class = "bare-round", label = "Remove this ingredient", on:click = move |_| list.update(|d| d.remove(id)))
        }
    }
}

/// A step: its number, its words, and the timer the frame will offer.
#[component]
fn StepCard(e: Editor, id: u32) -> impl IntoView {
    let list = e.steps;
    let field = NodeRef::new();
    type_here(e, true, id, field);
    let text = Signal::derive_local(move || list.with(|d| d.get(id).map(|r| r.text.clone())).unwrap_or_default());
    let timer = move || draft::timer(&text.get());
    let stuck = move |up| Signal::derive_local(move || !list.with(|d| d.can_move(id, up)));
    view! {
        column(class = "card stepcard") {
            row(class = "row") {
                box(class = "badge") { text {{move || list.with(|d| d.number(id)).to_string()}} }
                if move || timer().is_some() {
                    row(class = "timer") { Icon(d = icons::TIMER, size = 18) text {{move || timer().unwrap_or_default()}} }
                }
                spacer()
                Round(icon = icons::UP, size = 20, class = "bare-round", label = "Move this step up", disabled = stuck(true), on:click = move |_| list.update(|d| d.shift(id, true)))
                Round(icon = icons::DOWN, size = 20, class = "bare-round", label = "Move this step down", disabled = stuck(false), on:click = move |_| list.update(|d| d.shift(id, false)))
                Round(icon = icons::TRASH, size = 20, class = "bare-round", label = "Remove this step", on:click = move |_| list.update(|d| d.remove(id)))
            }
            Textarea(value = Binding::controlled(text, move |t: String| e.typed(true, id, &t)), label = "What to do", placeholder = "Whisk the flour and eggs", node_ref = field, class = "input", on:key_down = move |ev| e.enter(true, id, ev))
        }
    }
}

/// The ingredients or steps of one part of the dish, under its name.
#[component]
fn PartRows(e: Editor, steps: bool, part: Option<u32>) -> impl IntoView {
    let list = e.list(steps);
    let name = Signal::derive_local(move || list.with(|d| part.and_then(|id| d.get(id)).map(|r| r.text.clone())).unwrap_or_default());
    // The other list's part of that name is the same one.
    let typed = move |text: String| {
        let old = name.get_untracked();
        e.list(!steps).update(|d| d.rename(&old, &text));
        list.update(|d| if let Some(r) = part.and_then(|id| d.get_mut(id)) { r.text = text });
    };
    let colour = move || part.map(|_| e.colour(&name.get()).to_string());
    view! {
        column(class = "part", class:named = part.is_some(), style:border-color = colour) {
            if move || part.is_some() {
                row(class = "row") {
                    box(class = "partdot", style:background = colour) { Icon(d = icons::RECIPE, size = 20) }
                    Input(value = Binding::controlled(name, typed), label = "Name of this part", placeholder = "Dough", class = "input grow strong")
                    Round(icon = icons::TRASH, size = 20, class = "bare-round", label = "Remove this name, keep what is under it", on:click = move |_| if let Some(id) = part { list.update(|d| d.remove(id)) })
                }
            }
            for id in move || list.with(|d| d.items(part)), key = |id: &u32| *id {
                if move || steps { StepCard(e = e, id = id) } else { IngredientRow(e = e, id = id) }
            }
            Tap(class = "addrow", on:click = move |_| e.add(steps, |d| d.add(part))) {
                Icon(d = icons::PLUS, size = 20)
                text {{if steps { "Add a step" } else { "Add an ingredient" }}}
            }
        }
    }
}

/// All ingredients or all steps, and more parts.
#[component]
fn Rows(e: Editor, steps: bool) -> impl IntoView {
    let list = e.list(steps);
    let another = move |_: &mut EventCx<'_, events::Click>| name(State::current(), "What part is it?", "Dough", move |n| e.add(steps, |d| d.add_part(&n)));
    view! {
        column(class = "rows") {
            for part in move || list.with(Draft::parts), key = |p: &Option<u32>| *p { PartRows(e = e, steps = steps, part = part) }
            row(class = "chips wrap") {
                for n in move || e.missing(steps), key = |n: &String| n.clone() { MissingPart(e = e, steps = steps, part = n) }
                Tap(class = "chip", on:click = another) { text {"+ Another part"} }
            }
            text(class = "dim") {"For a dish made in parts, like a dough and its frosting. The frame shows a tab for each."}
        }
    }
}

#[component]
fn MissingPart(e: Editor, steps: bool, part: String) -> impl IntoView {
    let key = RwSignal::new_local(part.clone());
    view! {
        Tap(class = "chip", on:click = move |_| e.add(steps, |d| d.add_part(&key.get_untracked()))) { text {{format!("+ {part}")}} }
    }
}

/// How much of an ingredient: a number, a fraction and a unit to tap.
#[component]
fn MeasureSheet(e: Editor) -> impl IntoView {
    let row = move || e.measuring.get().and_then(|id| e.ingredients.with(|d| d.get(id).cloned()));
    let amount = move || row().map(|r| r.amount).unwrap_or_default();
    let number = Signal::derive_local(move || draft::split_unit(&amount()).0.to_string());
    let unit = move || draft::split_unit(&amount()).1.to_string();
    let set = move |number: &str, unit: &str| {
        let new = draft::amount(number, unit);
        e.ingredients.update(|d| if let Some(r) = e.measuring.get_untracked().and_then(|id| d.get_mut(id)) { r.amount = new });
    };
    let title = move || row().map(|r| r.text).filter(|t| !t.trim().is_empty()).unwrap_or_else(|| "this ingredient".into());
    let fraction = move |f: &'static str| Signal::derive_local(move || number.with(|n| draft::whole(n).is_some_and(|(_, has)| has == f)));
    let is = move |one: &'static str, more: &'static str| Signal::derive_local(move || { let u = unit(); u == one || u == more });
    view! {
        Sheet(open = e.measure_open) {
            SheetContent(side = SheetSide::Bottom, dismiss_control = false, class = "sheet") {
                SheetTitle {{move || format!("How much {}?", title())}}
                text(class = "measured") {{move || Some(amount()).filter(|a| !a.is_empty()).unwrap_or_else(|| "No amount yet".into())}}
                row(class = "row counter") {
                    Tap(class = "round go", label = "Less", on:click = move |_| set(&draft::step(&number.get_untracked(), false), &unit())) { text(class = "sign") {"-"} }
                    Input(value = Binding::controlled(number, move |n: String| set(&n, &unit())), label = "Number", placeholder = "0", class = "input grow number-input")
                    Tap(class = "round go", label = "More", on:click = move |_| set(&draft::step(&number.get_untracked(), true), &unit())) { text(class = "sign") {"+"} }
                }
                row(class = "chips wrap") {
                    for f in move || ["1/4", "1/3", "1/2", "2/3", "3/4"], key = |f: &&'static str| *f {
                        Chip(name = f, on = fraction(f), on:click = move |_| set(&draft::with_fraction(&number.get_untracked(), f), &unit()))
                    }
                }
                text(class = "field") {"Of what"}
                row(class = "chips wrap") {
                    Chip(name = "Just the number", on = is("", ""), on:click = move |_| set(&number.get_untracked(), ""))
                    for u in move || draft::UNITS, key = |u: &(&'static str, &'static str)| u.0 {
                        Chip(name = u.0, on = is(u.0, u.1), on:click = move |_| set(&number.get_untracked(), u.0))
                    }
                }
                row(class = "row two") {
                    Tap(class = "quiet", on:click = move |_| { set("", ""); e.measure_open.set(false) }) { text {"No amount"} }
                    Tap(class = "main", on:click = move |_| e.measure_open.set(false)) { text {"Done"} }
                }
            }
        }
    }
}

/// Writing or changing a recipe: the dish, its ingredients, its steps.
#[component]
fn EditPage() -> impl IntoView {
    let s = State::current();
    let m = s.recipes;
    let busy = Signal::derive_local(move || s.sending.get());
    let file = Signal::derive_local(move || m.editing.get().unwrap_or_default());
    let text = || RwSignal::new_local(String::new());
    let (title, notes) = (text(), text());
    let e = Editor::new();
    let page = RwSignal::new_local(Page::Dish);
    let tags = RwSignal::new_local(Vec::<String>::new());
    // Also when another comes while this is open (shared from the browser).
    let filled = RenderEffect::new(move |_| {
        let r = m.fields.get();
        title.set(r.title);
        notes.set(r.notes.join("\n"));
        e.ingredients.set(Draft::new(&r.ingredients, true));
        e.steps.set(Draft::new(&r.steps, false));
        tags.set(r.tags);
        page.set(Page::Dish);
    });
    on_cleanup_local(move || drop(filled));
    // The tags in use, and this one's own.
    let known = move || {
        let mut all = all_tags(m);
        for tag in tags.get() {
            if !all.iter().any(|t| t.eq_ignore_ascii_case(&tag)) {
                all.push(tag);
            }
        }
        all
    };
    let new_tag = move |_: &mut EventCx<'_, events::Click>| name(s, "New tag", "breakfast", move |t| tags.update(|all| all.push(t.replace(',', " "))));
    let save = move || {
        if title.with_untracked(|t| t.trim().is_empty()) {
            page.set(Page::Dish);
        }
        for (list, at) in [(e.ingredients, Page::Ingredients), (e.steps, Page::Steps)] {
            if let Some(name) = list.with_untracked(Draft::bad_name) {
                page.set(at);
                return s.status.set(format!("A part cannot be called \"{name}\". Give it a short name, like Dough."));
            }
        }
        let lines = |list: RwSignal<Draft, LocalStorage>| list.with_untracked(Draft::lines).join("\n");
        save_recipe(s, Recipe::from_fields(&title.get_untracked(), &tags.get_untracked().join(","), &notes.get_untracked(), &lines(e.ingredients), &lines(e.steps)));
    };
    let next = move |_: &mut EventCx<'_, events::Click>| match page.get_untracked() {
        Page::Dish => page.set(Page::Ingredients),
        Page::Ingredients => page.set(Page::Steps),
        Page::Steps => save(),
    };
    let bare = move || m.waiting.with(Vec::is_empty) && (file.get().is_empty() || m.pictures_of(&file.get()).is_empty());
    let counted = move |name: &str, list: RwSignal<Draft, LocalStorage>| match list.with(Draft::count) {
        0 => name.to_string(),
        n => format!("{name} {n}"),
    };
    view! {
        column(class = "page over") {
            row(class = "top") {
                Round(icon = icons::X, label = "Do not save", on:click = move |_| m.editing.set(None))
                text(class = "title grow") {{move || if file.get().is_empty() { "New recipe" } else { "Edit recipe" }}}
                Tap(class = "main short", disabled = busy, on:click = move |_| save()) { text {"Save"} }
            }
            box(class = "pages-of") {
                row(class = "segments") {
                    Tap(class:on = move || page.get() == Page::Dish, on:click = move |_| page.set(Page::Dish)) { text {"Dish"} }
                    Tap(class:on = move || page.get() == Page::Ingredients, on:click = move |_| page.set(Page::Ingredients)) { text {{move || counted("Ingredients", e.ingredients)}} }
                    Tap(class:on = move || page.get() == Page::Steps, on:click = move |_| page.set(Page::Steps)) { text {{move || counted("Steps", e.steps)}} }
                }
            }
            if move || page.get() == Page::Dish {
                column(class = "body") {
                    if move || bare() {
                        Tap(class = "drop", on:click = move |_| m.picturing.set(true)) {
                            Icon(d = icons::CAM, size = 34)
                            text(class = "strong") {"Add a photo of the meal"}
                            text(class = "dim") {"It shows on the frame's recipe tile"}
                        }
                    } else {
                        text(class = "h2") {"Photos of the meal"}
                        Meals(file = file)
                    }
                    text(class = "field") {"What is it called?"}
                    Input(value = title, label = "Title", placeholder = "Fluffy pancakes", class = "input")
                    text(class = "field") {"Tags"}
                    row(class = "chips wrap") {
                        for tag in move || known(), key = |t: &String| t.clone() { TagChip(tag = tag, tags = tags) }
                        Tap(class = "chip", on:click = new_tag) { text {"+ New"} }
                    }
                    text(class = "field") {"Notes"}
                    Textarea(value = notes, label = "Notes", placeholder = "Serves 4. From Grandma's card.", class = "input")
                    box(class = "gap low")
                }
            }
            if move || page.get() == Page::Ingredients {
                column(class = "body") {
                    Rows(e = e, steps = false)
                    box(class = "gap low")
                }
            }
            if move || page.get() == Page::Steps {
                column(class = "body") {
                    Rows(e = e, steps = true)
                    row(class = "row dim") {
                        Icon(d = icons::TIMER, size = 20)
                        text(class = "grow") {"Say how long (\"bake 25 minutes\") and the frame offers a timer."}
                    }
                    box(class = "gap low")
                }
            }
            box(class = "foot") {
                Tap(class = "main", disabled = busy, on:click = next) {
                    text {{move || match page.get() { Page::Dish => "Next: ingredients", Page::Ingredients => "Next: steps", Page::Steps => "Save recipe" }}}
                }
            }
            MeasureSheet(e = e)
        }
    }
}

/// A line of the card, in words: those that may be misread are marked.
#[component]
fn CheckLine(at: usize, chosen: RwSignal<usize, LocalStorage>) -> impl IntoView {
    let m = State::current().recipes;
    let line = move || m.lines.with(|all| all.get(at).cloned());
    let words = move || {
        line().map(|l| {
            l.row.text.split_whitespace().map(|w| (w.to_string(), !l.checked && l.row.unsure.iter().any(|u| u.trim_matches(|c: char| !c.is_alphanumeric()) == w.trim_matches(|c: char| !c.is_alphanumeric())))).enumerate().collect::<Vec<_>>()
        }).unwrap_or_default()
    };
    view! {
        Tap(class = "line", class:on = move || chosen.get() == at, on:click = move |_| chosen.set(at)) {
            for word in move || words(), key = |w: &(usize, (String, bool))| w.clone() {
                text(class = "word", class:odd = word.1.1) {{word.1.0.clone()}}
            }
        }
    }
}

/// What was read off a photo, line by line next to it.
#[component]
fn CheckPage() -> impl IntoView {
    let s = State::current();
    let m = s.recipes;
    let count = move || m.lines.with(Vec::len);
    let chosen = RwSignal::new_local(m.lines.with_untracked(|all| all.iter().position(|l| !l.checked).unwrap_or(0)));
    let line = move || m.lines.with(|all| all.get(chosen.get()).cloned());
    let text = Signal::derive_local(move || line().map(|l| l.row.text).unwrap_or_default());
    let typed = move |text: String| m.lines.update(|all| if let Some(l) = all.get_mut(chosen.get_untracked()) {
        l.row.text = text;
        l.checked = true;
    });
    // Right as it is: on to the next one in doubt.
    let fine = move |_: &mut EventCx<'_, events::Click>| {
        m.lines.update(|all| if let Some(l) = all.get_mut(chosen.get_untracked()) { l.checked = true });
        let from = chosen.get_untracked();
        let next = m.lines.with_untracked(|all| (from + 1..all.len()).chain(0..from).find(|&i| !all[i].checked));
        chosen.set(next.unwrap_or((from + 1).min(count().saturating_sub(1))));
    };
    let remove = move |_: &mut EventCx<'_, events::Click>| {
        if count() < 2 { return }
        m.lines.update(|all| { all.remove(chosen.get_untracked()); });
        chosen.update(|c| *c = (*c).min(count() - 1));
    };
    let scan = move || line().and_then(|l| m.scans.with(|all| all.get(l.scan).cloned()));
    // The photo across the strip, moved so the line is in its middle. The
    // strip is 0.28 of its width high (style.css).
    let place = move || {
        let l = line()?;
        let middle = (l.row.top + l.row.bottom) / 2.0;
        Some(format!("{:.2}%", 50.0 - middle / scan()?.ratio / 0.28 * 100.0))
    };
    let mark = move |part: fn(&scan::Row) -> f32| line().map(|l| part(&l.row));
    let left = move || match m.lines.with(|all| all.iter().filter(|l| !l.checked).count()) {
        0 => "All checked".to_string(),
        n => format!("{n} to check"),
    };
    let next = move |_: &mut EventCx<'_, events::Click>| {
        let text = m.lines.with_untracked(|all| all.iter().map(|l| format!("{}\n", l.row.text)).collect::<String>());
        m.drop_scans();
        m.edit(String::new(), sort::sort(&text, true), Vec::new());
    };
    view! {
        column(class = "page over") {
            row(class = "top") {
                Round(icon = icons::BACK, label = "Do not use it", on:click = move |_| m.drop_scans())
                text(class = "title grow") {"Check it"}
                Tap(class = "main short", on:click = next) { text {"Next"} }
            }
            column(class = "looking") {
                box(class = "scan") {
                    box(class = "scanned", style:top = place, style:aspect-ratio = move || scan().map(|sc| sc.ratio.to_string())) {
                        image(class = "fill", src = move || scan().map(|sc| sc.file))
                        box(class = "mark", style:top = move || mark(|r| r.top).map(|v| format!("{:.2}%", v * 100.0)), style:height = move || mark(|r| r.bottom - r.top).map(|v| format!("{:.2}%", v * 100.0)))
                    }
                }
                Input(value = Binding::controlled(text, typed), label = "This line", class = "input")
                row(class = "row two") {
                    Tap(class = "quiet", on:click = remove) { text {"Leave it out"} }
                    Tap(class = "main", on:click = fine) { text {"It is right"} }
                }
            }
            column(class = "body") {
                row(class = "row") {
                    text(class = "h2 grow") {"What it says"}
                    text(class = "warn") {{left}}
                }
                column(class = "card list") {
                    for at in move || (0..count()).collect::<Vec<_>>(), key = |n: &usize| *n { CheckLine(at = at, chosen = chosen) }
                }
                box(class = "gap low")
            }
        }
    }
}

/// The tags in use, by name.
fn all_tags(m: Recipes) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    m.read.with(|read| {
        for tag in read.values().flat_map(|r| &r.tags) {
            if !tags.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
                tags.push(tag.clone());
            }
        }
    });
    tags.sort_by_key(|t| t.to_lowercase());
    tags
}

#[component]
pub fn RecipesPage() -> impl IntoView {
    let s = State::current();
    let m = s.recipes;
    let shown = move || {
        let tag = m.tag.get();
        let mut all = m.files.get().unwrap_or_default();
        m.read.with(|read| all.retain(|file| {
            let r = read.get(file);
            (tag.is_empty() || r.is_some_and(|r| r.tags.iter().any(|t| t.eq_ignore_ascii_case(&tag)))) && found(m.search, r.map_or(&title(file), |r| &r.title))
        }));
        all
    };
    let tags = move || all_tags(m);
    view! {
        column(class = "page") {
            row(class = "top") {
                text(class = "title grow") {"Recipes"}
                if move || s.frame.get().is_some() {
                    Round(icon = icons::SEARCH, label = "Search", on:click = move |_| m.search.set(Some(String::new())))
                }
            }
            column(class = "body") {
                if move || m.search.get().is_some() {
                    SearchField(search = m.search)
                }
                if move || s.frame.get().is_none() {
                    NoFrame(text = "Connect to your frame to see its recipes.")
                } else {
                    if move || !tags().is_empty() {
                        row(class = "chips") {
                            Chip(name = "All", on = Signal::derive_local(move || m.tag.with(String::is_empty)), on:click = move |_| m.tag.set(String::new()))
                            for tag in move || tags(), key = |t: &String| t.clone() { FilterChip(tag = tag) }
                        }
                    }
                    if move || m.files.with(|f| f.as_ref().is_some_and(Vec::is_empty)) {
                        text(class = "hint") {"No recipes yet. Add one from a link, a card, or write it."}
                    }
                    column(class = "cards") {
                        for file in move || shown(), key = |f: &String| f.clone() { RecipeCard(file = file) }
                    }
                    box(class = "gap")
                }
            }
            Tap(class = "add", on:click = move |_| m.adding.set(true)) { Icon(d = icons::PLUS) text {"Add"} }
        }
    }
}

#[component]
fn FilterChip(tag: String) -> impl IntoView {
    let m = State::current().recipes;
    let key = RwSignal::new_local(tag.clone());
    let on = Signal::derive_local(move || m.tag.with(|t| key.with(|k| t == k)));
    view! { Chip(name = tag, on = on, on:click = move |_| m.tag.set(key.get_untracked())) }
}

/// The pages of one recipe, over whatever tab is open: the one opened, the
/// editor, and the lines to check.
#[component]
pub fn RecipePages() -> impl IntoView {
    let m = State::current().recipes;
    view! {
        if move || m.open.get().is_some() { RecipePage() }
        if move || m.editing.get().is_some() { EditPage() }
        if move || m.lines.with(|l| !l.is_empty()) { CheckPage() }
    }
}
