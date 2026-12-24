/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Photos tab. Picked videos are converted and sent at once. Picked photos wait in a strip; the selected one is shown in
//! a screen-shaped (1024:600) window, upright, placed by
//! [`photo::Crop::auto`]: drag to move it, pinch to zoom, switch fill and
//! whole, turn it. Each photo keeps its own placement. Send renders each
//! 1024x600 JPEG from the full photo and uploads it. Below, what is on
//! the frame: select some to put them in an album (an `.album` file: a
//! photo can be in many), take them out, delete them, or show one; pick an
//! album to see only what is in it. Their thumbnails are the ones this
//! phone kept when it sent them, or are made from the frame's files.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use image::DynamicImage;
use zgui::prelude::*;
use zgui_ui::prelude::*;

use super::choice::{self, Choice, ChoiceRowProps};
use super::platform::{self, Picked, PickedVideo};
use super::{State, in_background};
use crate::core::link::{FileInfo, Link};
use crate::core::{FileKind, Frame, http, list, photo, video};

/// The editing window on the phone, CSS px (1024:600).
const VIEW_W: f32 = 340.0;
const VIEW_H: f32 = VIEW_W * photo::SCREEN_H as f32 / photo::SCREEN_W as f32;
/// Longest side of the editing preview.
const PREVIEW: u32 = 1200;
/// Side of a strip thumbnail, px.
const THUMB: u32 = 160;
/// The frame's photo folder. Those in folders there are `folder/photo.jpg`.
const FOLDER: &str = "PHOTOS";

/// One picked photo.
#[derive(Clone)]
pub struct Item {
    id: u64,
    picked: Arc<Picked>,
    /// Square thumbnail file, once made.
    thumb: Option<String>,
    /// Its placement; `None` until it was opened (then [`photo::Crop::auto`]).
    crop: Option<photo::Crop>,
    /// Why it could not be opened or sent.
    error: Option<String>,
}

/// The selected photo, decoded.
struct Current {
    id: u64,
    full: Arc<DynamicImage>,
}

static CURRENT: Mutex<Option<Current>> = Mutex::new(None);

/// What the editing window shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    preview: String,
    /// The blurred surround of "whole", screen-shaped.
    surround: String,
    /// Preview size, after the crop's quarter turns.
    w: f32,
    h: f32,
}

#[derive(Clone, Copy)]
pub struct Photos {
    items: RwSignal<Vec<Item>>,
    selected: RwSignal<Option<u64>>,
    shown: RwSignal<Option<Shown>>,
    /// Placement of the selected photo, as it is being edited.
    crop: RwSignal<photo::Crop>,
    status: RwSignal<String>,
    /// 0..=1 while sending.
    progress: RwSignal<Option<f64>>,
    /// The frame's photos; `None` until listed.
    on_frame: RwSignal<Option<Vec<FileInfo>>>,
    /// Frame photos chosen for deletion.
    marked: RwSignal<Vec<String>>,
    frame_status: RwSignal<String>,
    /// Changes when a frame photo's thumbnail arrives.
    thumbs: RwSignal<u64>,
    /// The albums (folders and album files), the one shown, and, for a
    /// file, its photos.
    albums: RwSignal<Vec<String>>,
    album: RwSignal<Option<String>>,
    members: RwSignal<Vec<String>>,
    /// The album sent photos go in.
    into: Choice,
}

impl Photos {
    pub(super) fn new() -> Self {
        let albums = RwSignal::new(Vec::new());
        Photos {
            items: RwSignal::new(Vec::new()),
            selected: RwSignal::new(None),
            shown: RwSignal::new(None),
            crop: RwSignal::new(photo::Crop::default()),
            status: RwSignal::new(String::new()),
            progress: RwSignal::new(None),
            on_frame: RwSignal::new(None),
            marked: RwSignal::new(Vec::new()),
            frame_status: RwSignal::new(String::new()),
            thumbs: RwSignal::new(0),
            albums,
            album: RwSignal::new(None),
            members: RwSignal::new(Vec::new()),
            into: Choice::new(albums, list::ALBUM),
        }
    }

    /// Forget the frame's listing (another frame was chosen).
    pub fn forget_frame(self) {
        FETCH.fetch_add(1, Ordering::Relaxed);
        self.on_frame.set(None);
        self.marked.set(Vec::new());
        self.frame_status.set(String::new());
        self.album.set(None);
        self.into.forget();
    }
}

fn cache_file(name: &str) -> PathBuf {
    platform::cache_dir().join(name)
}

fn is_video(name: &str) -> bool {
    FileKind::of(name) == Some(FileKind::Video)
}

/// Where the thumbnail of the frame's photo `name` is kept. The card's
/// names ignore case, and a listing may give them in capitals.
fn frame_thumb(name: &str) -> PathBuf {
    cache_file(&format!("frame-thumbs/{}.png", name.to_lowercase().replace(['/', '\\'], "_")))
}

/// Add `files` to the strip, make their thumbnails, and open the first if
/// none is selected.
pub fn add(p: Photos, files: Vec<Picked>) {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let new: Vec<Item> = files
        .into_iter()
        .map(|f| Item { id: NEXT.fetch_add(1, Ordering::Relaxed), picked: Arc::new(f), thumb: None, crop: None, error: None })
        .collect();
    let Some(first) = new.first().map(|i| i.id) else { return };
    let work: Vec<(u64, Arc<Picked>)> = new.iter().map(|i| (i.id, Arc::clone(&i.picked))).collect();
    p.items.update(|items| items.extend(new));
    p.status.set(String::new());
    if p.selected.get_untracked().is_none() {
        select(p, first);
    }
    let ui = ui();
    std::thread::spawn(move || {
        for (id, picked) in work {
            let made = thumbnail(id, &picked);
            ui.post(move || {
                p.items.update(|items| {
                    if let Some(item) = items.iter_mut().find(|i| i.id == id) {
                        match made {
                            Ok((thumb, crop)) => {
                                item.thumb = Some(thumb);
                                item.crop.get_or_insert(crop);
                            }
                            Err(e) => item.error = Some(e),
                        }
                    }
                })
            });
        }
    });
}

/// A square thumbnail file, and the automatic placement.
fn thumbnail(id: u64, picked: &Picked) -> Result<(String, photo::Crop), String> {
    let full = photo::open(&picked.name, &picked.bytes)?;
    let crop = photo::Crop::auto(full.width(), full.height());
    let path = cache_file(&format!("kameno-thumb-{id}.png"));
    full.resize_to_fill(THUMB, THUMB, image::imageops::FilterType::Triangle)
        .save(&path)
        .map_err(|e| e.to_string())?;
    Ok((path.to_string_lossy().into_owned(), crop))
}

/// Keep the edits of the selected photo in its item.
fn keep_edits(p: Photos) {
    let Some(id) = p.selected.get_untracked() else { return };
    if p.shown.with_untracked(Option::is_none) {
        return;
    }
    let crop = p.crop.get_untracked();
    p.items.update(|items| {
        if let Some(item) = items.iter_mut().find(|i| i.id == id) {
            item.crop = Some(crop);
        }
    });
}

/// Open photo `id` in the editing window.
fn select(p: Photos, id: u64) {
    keep_edits(p);
    let Some(item) = p.items.with_untracked(|items| items.iter().find(|i| i.id == id).cloned()) else { return };
    p.selected.set(Some(id));
    p.shown.set(None);
    in_background(
        move || {
            let full = photo::open(&item.picked.name, &item.picked.bytes)?;
            let crop = item.crop.unwrap_or_else(|| photo::Crop::auto(full.width(), full.height()));
            *CURRENT.lock().map_err(|e| e.to_string())? = Some(Current { id, full: Arc::new(full) });
            Ok::<_, String>((preview(crop.turns)?, crop))
        },
        move |result| {
            if p.selected.get_untracked() != Some(id) {
                return;
            }
            match result {
                Ok((shown, crop)) => {
                    p.crop.set(crop);
                    p.shown.set(Some(shown));
                }
                Err(e) => p.items.update(|items| {
                    if let Some(item) = items.iter_mut().find(|i| i.id == id) {
                        item.error = Some(e);
                    }
                }),
            }
        },
    );
}

/// Take photo `id` out of the strip.
fn remove(p: Photos, id: u64) {
    let mut next = None;
    p.items.update(|items| {
        if let Some(at) = items.iter().position(|i| i.id == id) {
            let gone = items.remove(at);
            if let Some(thumb) = gone.thumb {
                let _ = std::fs::remove_file(thumb);
            }
            next = items.get(at).or_else(|| items.last()).map(|i| i.id);
        }
    });
    if p.selected.get_untracked() == Some(id) {
        p.selected.set(None);
        p.shown.set(None);
        if let Some(next) = next {
            select(p, next);
        }
    }
}

/// Write the selected photo, turned `turns` quarter turns, as a small PNG,
/// with the blurred surround "whole" puts around it.
fn preview(turns: u8) -> Result<Shown, String> {
    let guard = CURRENT.lock().map_err(|e| e.to_string())?;
    let current = guard.as_ref().ok_or("no photo")?;
    let small = current.full.thumbnail(PREVIEW, PREVIEW);
    let small = match turns % 4 {
        1 => small.rotate90(),
        2 => small.rotate180(),
        3 => small.rotate270(),
        _ => small,
    };
    static SERIAL: AtomicU32 = AtomicU32::new(0);
    let n = SERIAL.fetch_add(1, Ordering::Relaxed);
    // A new name each time, so the image element reloads it.
    let path = cache_file(&format!("kameno-preview-{n}.png"));
    small.save(&path).map_err(|e| e.to_string())?;
    // The same surround the frame gets (photo::render), at preview size.
    let surround_path = cache_file(&format!("kameno-surround-{n}.png"));
    let fit = photo::Crop { fit: true, ..photo::Crop::default() };
    let mut surround = photo::render(&small, &fit);
    let (sw, sh) = (surround.width(), surround.height());
    let fitted = small.resize(sw, sh, image::imageops::FilterType::Triangle);
    let (x, y) = ((sw - fitted.width()) / 2, (sh - fitted.height()) / 2);
    // Cut the photo out again: the editor draws it on top, where it moves.
    for (px, py, pixel) in surround.enumerate_pixels_mut() {
        if px >= x && px < x + fitted.width() && py >= y && py < y + fitted.height() {
            *pixel = image::Rgb([0, 0, 0]);
        }
    }
    DynamicImage::ImageRgb8(image::imageops::resize(&surround, sw / 2, sh / 2, image::imageops::FilterType::Triangle))
        .save(&surround_path)
        .map_err(|e| e.to_string())?;
    if let Some(old) = n.checked_sub(1) {
        let _ = std::fs::remove_file(cache_file(&format!("kameno-preview-{old}.png")));
        let _ = std::fs::remove_file(cache_file(&format!("kameno-surround-{old}.png")));
    }
    Ok(Shown {
        preview: path.to_string_lossy().into_owned(),
        surround: surround_path.to_string_lossy().into_owned(),
        w: small.width() as f32,
        h: small.height() as f32,
    })
}

/// Where the preview sits in the window: (left, top, width, height) px.
fn placement(shown: &Shown, crop: &photo::Crop) -> (f32, f32, f32, f32) {
    let (w, h) = (shown.w, shown.h);
    let scale = if crop.fit {
        (VIEW_W / w).min(VIEW_H / h)
    } else {
        (VIEW_W / w).max(VIEW_H / h) * crop.zoom.max(1.0)
    };
    let (dw, dh) = (w * scale, h * scale);
    if crop.fit {
        return ((VIEW_W - dw) / 2.0, (VIEW_H - dh) / 2.0, dw, dh);
    }
    // The same clamping as the real crop: the window never leaves the photo.
    let (x, y, _, _) = crop.window(w as u32, h as u32);
    (-(x as f32) * scale, -(y as f32) * scale, dw, dh)
}

/// Render and send every photo in the strip as placed; the sent ones leave it.
fn send_all(s: State, p: Photos, frame: Frame) {
    keep_edits(p);
    let items = p.items.get_untracked();
    if items.is_empty() {
        return;
    }
    let into = match p.into.file() {
        Ok(into) => into,
        Err(e) => return p.status.set(e),
    };
    let folder = p.into.folder(&into);
    let total = items.len();
    s.sending.set(true);
    p.progress.set(Some(0.0));
    p.status.set(format!("Sending 1 of {total}..."));
    p.items.update(|items| items.iter_mut().for_each(|i| i.error = None));
    let ui = ui();
    std::thread::spawn(move || {
        let mut names = Vec::new();
        for (n, item) in items.into_iter().enumerate() {
            let progress_ui = ui.clone();
            let result = send_one(frame, &folder, &item, move |part| {
                let done = (n as f64 + part) / total as f64;
                progress_ui.post(move || p.progress.set(Some(done)));
            });
            let result = result.map(|name| names.push(name));
            let id = item.id;
            ui.post(move || {
                match result {
                    Ok(()) => remove(p, id),
                    Err(e) => p.items.update(|items| {
                        if let Some(item) = items.iter_mut().find(|i| i.id == id) {
                            item.error = Some(e);
                        }
                    }),
                }
                if n + 1 < total {
                    p.status.set(format!("Sending {} of {total}...", n + 2));
                }
            });
        }
        let put = choice::put(p.into, frame, FOLDER, &into, &names);
        ui.post(move || {
            s.sending.set(false);
            p.progress.set(None);
            p.status.set(match (names.len(), total - names.len()) {
                (1, 0) => format!("Sent the photo.{put}"),
                (n, 0) => format!("Sent {n} photos.{put}"),
                (n, _) => format!("Sent {n} of {total}.{put} Tap a photo marked ! to see why it failed."),
            });
            if let (Some((file, _)), false) = (into, names.is_empty()) {
                if p.album.get_untracked().as_ref() == Some(&file) {
                    show_album(s, p, frame, Some(file.clone()));
                }
                p.into.made(file);
            }
            refresh(p, frame);
        });
    });
}

/// Render, encode and upload one photo into `folder`; keep a thumbnail of what the frame
/// got. Returns its name there.
fn send_one(frame: Frame, folder: &str, item: &Item, progress: impl Fn(f64) + 'static) -> Result<String, String> {
    let picked = &item.picked;
    let full = match CURRENT.lock().ok().and_then(|c| c.as_ref().filter(|c| c.id == item.id).map(|c| Arc::clone(&c.full))) {
        Some(full) => full,
        None => Arc::new(photo::open(&picked.name, &picked.bytes)?),
    };
    let crop = item.crop.unwrap_or_else(|| photo::Crop::auto(full.width(), full.height()));
    let picture = photo::render(&full, &crop);
    let (send_name, jpeg) = photo::encode(&picked.name, &picture)?;
    let size = jpeg.len().max(1) as f64;
    let reply = http::upload(frame.http(), folder, &send_name, &jpeg, |done| progress(done as f64 / size))?;
    if !reply.ok() {
        return Err(reply.body);
    }
    let thumb = frame_thumb(&if folder.is_empty() { send_name.clone() } else { format!("{folder}/{send_name}") });
    if let Some(dir) = thumb.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = DynamicImage::ImageRgb8(picture).thumbnail(320, 320).save(thumb);
    Ok(send_name)
}

/// Convert `files` and send them, one after the other.
fn send_videos(s: State, p: Photos, frame: Frame, files: Vec<PickedVideo>) {
    let into = match p.into.file() {
        Ok(into) => into,
        Err(e) => return p.status.set(e),
    };
    let folder = p.into.folder(&into);
    s.sending.set(true);
    let ui = ui();
    std::thread::spawn(move || {
        let made = cache_file("video.avi");
        let mut failures = Vec::new();
        let mut names = Vec::new();
        for mut file in files {
            let name = video::name(&file.name);
            let say = |what: &str| {
                let text = format!("{what} {}...", file.name);
                ui.post(move || {
                    p.progress.set(Some(0.0));
                    p.status.set(text);
                });
            };
            // In steps of a percent: thousands of redraws help nobody.
            let mut last = 0;
            let mut show = |part: f64| {
                let percent = (part * 100.0) as u32;
                if percent != last {
                    last = percent;
                    ui.post(move || p.progress.set(Some(part)));
                }
            };
            say("Converting");
            let sent = video::convert(&mut file.source, &made, &mut show).and_then(|()| {
                say("Sending");
                let size = std::fs::metadata(&made).map_or(1, |m| m.len().max(1)) as f64;
                let reply = http::upload_file(frame.http(), &folder, &name, &made, |done| show(done as f64 / size))?;
                if reply.ok() { Ok(()) } else { Err(reply.body) }
            });
            let _ = std::fs::remove_file(&made);
            match sent {
                Ok(()) => {
                    // The thumbnail of an older one of that name.
                    let _ = std::fs::remove_file(frame_thumb(&if folder.is_empty() { name.clone() } else { format!("{folder}/{name}") }));
                    names.push(name);
                }
                Err(e) => failures.push(format!("{}: {e}", file.name)),
            }
        }
        let put = choice::put(p.into, frame, FOLDER, &into, &names);
        ui.post(move || {
            s.sending.set(false);
            p.progress.set(None);
            p.status.set(match (names.len(), failures.is_empty()) {
                (1, true) => format!("Sent the video.{put}"),
                (n, true) => format!("Sent {n} videos.{put}"),
                (_, false) => format!("{}{put}", failures.join("\n")),
            });
            if let (Some((file, _)), false) = (into, names.is_empty()) {
                if p.album.get_untracked().as_ref() == Some(&file) {
                    show_album(s, p, frame, Some(file.clone()));
                }
                p.into.made(file);
            }
            refresh(p, frame);
        });
    });
}

/// Bring up the marked photo or video on the frame.
fn show_marked(s: State, p: Photos) {
    let (Some(frame), Some(name)) = (s.frame.get_untracked(), p.marked.with_untracked(|m| m.first().cloned())) else { return };
    p.marked.set(Vec::new());
    in_background(
        move || Link::connect(frame.protocol()).and_then(|mut link| link.start_game(&name)),
        move |result| p.frame_status.set(result.map_or_else(|e| e, |()| "It is on the frame.".into())),
    );
}

/// Bumped to stop the thumbnail fetcher (a new listing or another frame).
static FETCH: AtomicU64 = AtomicU64::new(0);

/// Download the frame photos that have no thumbnail here yet, one at a time
/// (the frame serves one download at a time), and make their thumbnails.
fn fetch_thumbs(p: Photos, frame: Frame, files: Vec<FileInfo>) {
    let run = FETCH.fetch_add(1, Ordering::Relaxed) + 1;
    let ui = ui();
    std::thread::spawn(move || {
        for file in files {
            if FETCH.load(Ordering::Relaxed) != run {
                return;
            }
            let thumb = frame_thumb(&file.name);
            if thumb.exists() {
                continue;
            }
            let full = if is_video(&file.name) {
                http::video_picture(frame.http(), &file.name).and_then(|jpeg| photo::open(&file.name, &jpeg)).map(|turned| turned.rotate180())
            } else {
                http::photo(frame.http(), &file.name).and_then(|jpeg| photo::open(&file.name, &jpeg))
            };
            let made = full.and_then(|full| {
                if let Some(dir) = thumb.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                full.thumbnail(320, 320).save(&thumb).map_err(|e| e.to_string())
            });
            if made.is_ok() {
                ui.post(move || p.thumbs.update(|n| *n += 1));
            }
        }
    });
}

/// List the frame's photos and videos.
pub fn refresh(p: Photos, frame: Frame) {
    p.frame_status.set("Loading...".into());
    in_background(
        move || Link::connect(frame.protocol()).and_then(|mut link| link.list_all(FOLDER)),
        move |result| match result {
            Ok((files, folders)) => {
                p.frame_status.set(String::new());
                let (albums, files): (Vec<_>, Vec<_>) = files.into_iter().partition(|f| list::is(&f.name, list::ALBUM));
                let files: Vec<_> = files.into_iter().filter(|f| matches!(FileKind::of(&f.name), Some(FileKind::Photo | FileKind::Video))).collect();
                p.marked.update(|m| m.retain(|name| files.iter().any(|f| &f.name == name)));
                p.albums.set(folders.into_iter().chain(albums.into_iter().map(|f| f.name)).collect());
                if p.album.get_untracked().is_some_and(|a| !p.albums.with_untracked(|all| all.contains(&a))) {
                    p.album.set(None);
                }
                fetch_thumbs(p, frame, files.clone());
                p.on_frame.set(Some(files));
            }
            Err(e) => p.frame_status.set(e),
        },
    );
}

/// Delete the marked photos from the frame.
fn delete_marked(s: State, p: Photos, frame: Frame) {
    let names = p.marked.get_untracked();
    if names.is_empty() {
        return;
    }
    s.sending.set(true);
    p.frame_status.set(format!("Deleting {}...", names.len()));
    in_background(
        move || {
            let mut link = Link::connect(frame.protocol())?;
            let mut failed = 0;
            for name in &names {
                match link.delete(&format!("{FOLDER}/{name}")) {
                    Ok(()) => {
                        let _ = std::fs::remove_file(frame_thumb(name));
                    }
                    Err(_) => failed += 1,
                }
            }
            Ok::<_, String>(failed)
        },
        move |result| {
            s.sending.set(false);
            p.marked.set(Vec::new());
            refresh(p, frame);
            match result {
                Ok(0) => {}
                Ok(failed) => p.frame_status.set(format!("{failed} could not be deleted.")),
                Err(e) => p.frame_status.set(e),
            }
        },
    );
}

/// Show only album `file`'s photos (`None`: all of them).
fn show_album(s: State, p: Photos, frame: Frame, file: Option<String>) {
    let Some(file) = file else {
        p.album.set(None);
        return;
    };
    if !list::is(&file, list::ALBUM) {
        p.album.set(Some(file));
        return;
    }
    s.sending.set(true);
    in_background(
        {
            let file = file.clone();
            move || http::list(frame.http(), &file)
        },
        move |result| {
            s.sending.set(false);
            match result {
                Ok(photos) => {
                    p.members.set(photos);
                    p.album.set(Some(file));
                }
                Err(e) => p.frame_status.set(format!("{}: {e}", list::title(&file))),
            }
        },
    );
}

/// Put the marked photos in album `file` (made when new), or take them
/// out of it (deleted once empty).
fn change_album(s: State, p: Photos, frame: Frame, file: String, add: bool) {
    let marked = p.marked.get_untracked();
    let known = p.albums.with_untracked(|a| a.contains(&file));
    s.sending.set(true);
    in_background(
        {
            let file = file.clone();
            move || choice::change(frame, FOLDER, &file, known, &marked, add)
        },
        move |result: Result<Vec<String>, String>| {
            s.sending.set(false);
            match result {
                Ok(photos) => {
                    let n = p.marked.with_untracked(Vec::len);
                    let title = list::title(&file);
                    p.frame_status.set(if add { format!("Put {n} in {title}.") } else { format!("Took {n} out of {title}.") });
                    p.marked.set(Vec::new());
                    if p.album.get_untracked().as_ref() == Some(&file) {
                        p.members.set(photos);
                    }
                    refresh(p, frame);
                }
                Err(e) => p.frame_status.set(e),
            }
        },
    );
}

/// The albums: show one's photos, or all.
#[component]
fn AlbumChips(photos: Photos) -> impl IntoView {
    let p = photos;
    let all = move |_: &mut EventCx<'_, events::Click>| p.album.set(None);
    view! {
        if move || p.albums.with(|a| !a.is_empty()) {
            row(class = "actions") {
                if move || p.album.get().is_none() {
                    Button(size = ButtonSize::Sm, on:click = all) {"All"}
                } else {
                    Button(variant = ButtonVariant::Outline, size = ButtonSize::Sm, on:click = all) {"All"}
                }
                for file in move || p.albums.get(), key = |f: &String| f.clone() {
                    AlbumChip(photos = p, file = file)
                }
            }
        }
    }
}

// The view's `if` and `for` need closures, even around a single call.
#[allow(clippy::redundant_closure)]
#[component]
fn AlbumChip(photos: Photos, file: String) -> impl IntoView {
    let s = State::current();
    let p = photos;
    let key = RwSignal::new_local(file);
    let shown = move || p.album.with(|a| key.with(|k| a.as_ref() == Some(k)));
    let on_click = move |_: &mut EventCx<'_, events::Click>| {
        if let Some(frame) = s.frame.get_untracked() {
            show_album(s, p, frame, Some(key.get_untracked()));
        }
    };
    let label = move || key.with(|f| list::title(f).to_string());
    view! {
        if move || shown() {
            Button(size = ButtonSize::Sm, on:click = on_click) {{label}}
        } else {
            Button(variant = ButtonVariant::Outline, size = ButtonSize::Sm, on:click = on_click) {{label}}
        }
    }
}

/// With photos selected: put them in an album, or take them out of the one shown.
#[component]
fn AlbumActions(photos: Photos) -> impl IntoView {
    let s = State::current();
    let p = photos;
    let busy = Signal::derive_local(move || s.sending.get());
    // The album shown, or one typed.
    let name = RwSignal::new_local(String::new());
    // The album shown, if photos can be put in it: not a folder.
    let album_file = move || p.album.get().filter(|a| list::is(a, list::ALBUM));
    let put = move |_: &mut EventCx<'_, events::Click>| {
        let Some(frame) = s.frame.get_untracked() else { return };
        let typed = name.get_untracked();
        let file = match typed.trim() {
            "" => album_file(),
            typed => list::file_name(typed, list::ALBUM).map(|file| p.albums.with_untracked(|a| a.iter().find(|a| a.eq_ignore_ascii_case(&file)).cloned()).unwrap_or(file)),
        };
        match file {
            Some(file) => {
                name.set(String::new());
                change_album(s, p, frame, file, true);
            }
            None => p.frame_status.set("Name the album with letters or numbers.".into()),
        }
    };
    let take_out = move |_: &mut EventCx<'_, events::Click>| {
        if let (Some(frame), Some(file)) = (s.frame.get_untracked(), p.album.get_untracked()) {
            change_album(s, p, frame, file, false);
        }
    };
    view! {
        if move || album_file().is_some() {
            text(class = "muted") {{move || format!("Leave the name empty for {}.", album_file().map(|f| list::title(&f).to_string()).unwrap_or_default())}}
        }
        row(class = "actions") {
            Input(value = name, label = "Album", placeholder = "Family", class = "touch-input grow")
            Button(variant = ButtonVariant::Outline, disabled = busy, on:click = put) {"Put in album"}
            if move || album_file().is_some() {
                Button(variant = ButtonVariant::Ghost, disabled = busy, on:click = take_out) {"Take out"}
            }
        }
    }
}

/// Two-finger geometry, for pinch zoom.
fn spread(points: &HashMap<u64, (f32, f32)>) -> Option<f32> {
    let mut it = points.values();
    let (a, b) = (it.next()?, it.next()?);
    Some(((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt())
}

fn centroid(points: &HashMap<u64, (f32, f32)>) -> (f32, f32) {
    let n = points.len().max(1) as f32;
    let (x, y) = points.values().fold((0.0, 0.0), |a, p| (a.0 + p.0, a.1 + p.1));
    (x / n, y / n)
}

/// Touches, and the crop, centroid and spread when the gesture (re)started.
type Gesture = (HashMap<u64, (f32, f32)>, Option<(photo::Crop, (f32, f32), Option<f32>)>);

/// The screen-shaped window: drag and pinch move the selected photo.
#[component]
fn CropView(photos: Photos) -> impl IntoView {
    let p = photos;
    let touches: Rc<RefCell<Gesture>> = Rc::new(RefCell::new((HashMap::new(), None)));
    let rebase = move |t: &mut Gesture| {
        t.1 = (!t.0.is_empty()).then(|| (p.crop.get_untracked(), centroid(&t.0), spread(&t.0)));
    };
    let down = {
        let touches = Rc::clone(&touches);
        move |ev: &mut EventCx<'_, events::PointerDown>| {
            ev.capture_pointer();
            let mut t = touches.borrow_mut();
            t.0.insert(ev.id.raw(), (ev.position.x.0, ev.position.y.0));
            rebase(&mut t);
        }
    };
    let moved = {
        let touches = Rc::clone(&touches);
        move |ev: &mut EventCx<'_, events::PointerMove>| {
            let mut t = touches.borrow_mut();
            let Some(point) = t.0.get_mut(&ev.id.raw()) else { return };
            *point = (ev.position.x.0, ev.position.y.0);
            let (Some((base, from, from_spread)), Some(shown)) = (t.1, p.shown.get_untracked()) else { return };
            if base.fit {
                return;
            }
            let now = centroid(&t.0);
            let zoom = match (from_spread, spread(&t.0)) {
                (Some(a), Some(b)) if a > 0.0 => (base.zoom * b / a).clamp(1.0, 6.0),
                _ => base.zoom,
            };
            // Dragging moves the photo with the finger: its centre the other way.
            let (_, _, dw, dh) = placement(&shown, &photo::Crop { zoom, ..base });
            let center = (
                (base.center.0 - (now.0 - from.0) / dw).clamp(0.0, 1.0),
                (base.center.1 - (now.1 - from.1) / dh).clamp(0.0, 1.0),
            );
            p.crop.set(photo::Crop { zoom, center, ..base });
        }
    };
    let up = {
        let touches = Rc::clone(&touches);
        move |id: u64| {
            let mut t = touches.borrow_mut();
            t.0.remove(&id);
            rebase(&mut t);
        }
    };
    let up_cancel = up.clone();
    // A mouse cannot pinch.
    let wheel = move |ev: &mut EventCx<'_, events::Wheel>| {
        let mut crop = p.crop.get_untracked();
        if crop.fit {
            return;
        }
        ev.prevent_default();
        let down = ev.delta.to_pixels(zgui::geom::CssPx(40.0)).height.0;
        crop.zoom = (crop.zoom * (-down / 400.0).exp()).clamp(1.0, 6.0);
        p.crop.set(crop);
    };
    let place = move || p.shown.get().map(|shown| placement(&shown, &p.crop.get()));
    let px = |v: f32| Some(format!("{v}px"));
    view! {
        column(
            class = "crop-view",
            style:width = move || px(VIEW_W),
            style:height = move || px(VIEW_H),
            on:wheel = wheel,
            on:pointer_down = down,
            on:pointer_move = moved,
            on:pointer_up = move |ev| { ev.release_pointer(); up(ev.id.raw()) },
            on:pointer_cancel = move |ev| { ev.release_pointer(); up_cancel(ev.id.raw()) }
        ) {
            if move || p.crop.get().fit && p.shown.with(Option::is_some) {
                image(
                    class = "crop-photo",
                    src = move || p.shown.get().map(|s| s.surround),
                    style:left = move || px(0.0),
                    style:top = move || px(0.0),
                    style:width = move || px(VIEW_W),
                    style:height = move || px(VIEW_H)
                )
            }
            if move || p.shown.with(Option::is_some) {
                image(
                    class = "crop-photo",
                    src = move || p.shown.get().map(|s| s.preview),
                    style:left = move || place().and_then(|p| px(p.0)),
                    style:top = move || place().and_then(|p| px(p.1)),
                    style:width = move || place().and_then(|p| px(p.2)),
                    style:height = move || place().and_then(|p| px(p.3))
                )
            } else {
                text(class = "crop-wait") {"Opening..."}
            }
        }
    }
}

/// A photo in the strip: tap to edit it.
#[component]
fn StripItem(photos: Photos, item: Item) -> impl IntoView {
    let p = photos;
    let id = item.id;
    let thumb = item.thumb.clone();
    let (has_thumb, failed) = (thumb.is_some(), item.error.is_some());
    view! {
        column(
            class = "strip-item",
            class:strip-selected = move || p.selected.get() == Some(id),
            on:click = move |_| if p.selected.get_untracked() != Some(id) { select(p, id) }
        ) {
            if move || has_thumb {
                image(class = "strip-thumb", src = thumb.clone())
            } else {
                text(class = "strip-wait") {"..."}
            }
            if move || failed {
                text(class = "strip-error") {"!"}
            }
        }
    }
}

/// A photo on the frame: tap to select it.
// The view's `if` needs a closure, even around a single call.
#[allow(clippy::redundant_closure)]
#[component]
fn Tile(photos: Photos, name: String) -> impl IntoView {
    let p = photos;
    let video = is_video(&name);
    let thumb = frame_thumb(&name);
    let src = thumb.to_string_lossy().into_owned();
    let has_thumb = move || {
        p.thumbs.track();
        thumb.exists()
    };
    // Its place in the selection, from 1.
    // A Copy handle, for closures nested in the view.
    let key = RwSignal::new_local(name.clone());
    let order = move || p.marked.with(|m| key.with(|k| m.iter().position(|n| n == k)).map(|at| at + 1));
    let marked = move || order().is_some();
    let toggle = {
        let name = name.clone();
        move |_: &mut EventCx<'_, events::Click>| {
            p.marked.update(|m| match m.iter().position(|n| *n == name) {
                Some(at) => {
                    m.remove(at);
                }
                None => m.push(name.clone()),
            })
        }
    };
    view! {
        column(class = "tile", on:click = toggle) {
            if move || has_thumb() {
                image(class = "tile-photo", src = src.clone())
            } else {
                text(class = "tile-name") {{name.clone()}}
            }
            if move || video {
                text(class = "tile-video") {"Video"}
            }
            Show(when = marked) {
                column(class = "tile-ring") {}
                text(class = "tile-check") {{move || order().map(|n| n.to_string()).unwrap_or_default()}}
            }
        }
    }
}

/// The selected photo's placement, its controls, the strip, and Send.
#[component]
fn Editor(photos: Photos) -> impl IntoView {
    let s = State::current();
    let p = photos;
    let set_fit = move |fit: bool| {
        if p.crop.with_untracked(|c| c.fit) != fit {
            p.crop.update(|c| *c = photo::Crop { fit, zoom: 1.0, center: (0.5, 0.5), ..*c });
        }
    };
    let turn = move |_: &mut EventCx<'_, events::Click>| {
        let turns = (p.crop.get_untracked().turns + 1) % 4;
        in_background(move || preview(turns), move |result| match result {
            Ok(shown) => {
                p.crop.update(|c| *c = photo::Crop { turns, center: (0.5, 0.5), zoom: 1.0, ..*c });
                p.shown.set(Some(shown));
            }
            Err(e) => p.status.set(e),
        });
    };
    let add_more = move |_: &mut EventCx<'_, events::Click>| pick_photos(p);
    let send = move |_: &mut EventCx<'_, events::Click>| match s.frame.get_untracked() {
        Some(frame) => send_all(s, p, frame),
        None => p.status.set("Connect to a frame first (Frame tab). Your photos wait here.".into()),
    };
    let selected_error = move || {
        let id = p.selected.get()?;
        p.items.with(|items| items.iter().find(|i| i.id == id)?.error.clone())
    };
    let busy = Signal::derive_local(move || s.sending.get());
    view! {
        column(class = "card") {
            row(class = "card-head") {
                text(class = "section-title") {"Ready to send"}
                spacer()
                text(class = "muted") {{move || match p.items.with(Vec::len) {
                    1 => "1 photo".to_string(),
                    n => format!("{n} photos"),
                }}}
            }
            text(class = "muted") {{move || if p.crop.get().fit {
                "The whole photo, over a blurred copy of itself."
            } else {
                if cfg!(target_os = "android") { "Drag to choose what shows; pinch to zoom." } else { "Drag to choose what shows; scroll to zoom." }
            }}}
            CropView(photos = p)
            if move || selected_error().is_some() {
                text(class = "error") {{move || selected_error().unwrap_or_default()}}
            }
            row(class = "actions") {
                row(class = "segments") {
                    if move || p.crop.get().fit {
                        Button(variant = ButtonVariant::Outline, class = "segment", on:click = move |_| set_fit(false)) {"Fill"}
                        Button(class = "segment", on:click = move |_| set_fit(true)) {"Whole"}
                    } else {
                        Button(class = "segment", on:click = move |_| set_fit(false)) {"Fill"}
                        Button(variant = ButtonVariant::Outline, class = "segment", on:click = move |_| set_fit(true)) {"Whole"}
                    }
                }
                spacer()
                Button(variant = ButtonVariant::Outline, on:click = turn) {"Turn"}
                Button(
                    variant = ButtonVariant::Ghost,
                    disabled = busy,
                    on:click = move |_| if let Some(id) = p.selected.get_untracked() { remove(p, id) }
                ) {"Remove"}
            }
            row(class = "strip") {
                for item in move || p.items.get(), key = |i: &Item| (i.id, i.thumb.clone(), i.error.is_some()) {
                    StripItem(photos = p, item = item)
                }
                column(class = "strip-item strip-add", on:click = add_more) {
                    text(class = "strip-plus") {"+"}
                }
            }
            if move || p.on_frame.with(Option::is_some) {
                ChoiceRow(choice = p.into, none = "No album", label = "New album", example = "Or type a new album")
            }
            if move || p.progress.get().is_some() {
                Progress(value = Signal::derive_local(move || p.progress.get().map(|v| v * 100.0)), max = 100.0, label = "Sending photos")
            }
            if move || !p.status.get().is_empty() {
                text(class = "muted") {{move || p.status.get()}}
            }
            Button(class = "wide", disabled = busy, on:click = send) {
                {move || match p.items.with(Vec::len) {
                    1 => "Send 1 photo".to_string(),
                    n => format!("Send {n} photos"),
                }}
            }
        }
    }
}

fn pick_photos(p: Photos) {
    let ui = ui();
    platform::pick("image/*", move |picked| ui.post(move || shared(p, picked)));
}

fn pick_videos(s: State, p: Photos) {
    let Some(frame) = s.frame.get_untracked() else {
        return p.status.set("Connect to a frame first (Frame tab).".into());
    };
    let ui = ui();
    let asked = platform::pick_videos(move |files| {
        ui.post(move || if !files.is_empty() { send_videos(s, p, frame, files) });
    });
    if let Err(e) = asked {
        p.status.set(e);
    }
}

/// Picked here, or shared from another app.
pub fn shared(p: Photos, files: Result<Vec<Picked>, String>) {
    match files {
        Err(e) => p.status.set(e),
        Ok(files) => add(p, files),
    }
}

/// The photos and videos on the frame, to look through, show and delete.
// The view's `if` and `for` need closures, even around a single call.
#[allow(clippy::redundant_closure)]
#[component]
fn OnFrame(photos: Photos) -> impl IntoView {
    let s = State::current();
    let p = photos;
    // All, or the album's.
    let shown_photos = move || {
        let all = p.on_frame.get().unwrap_or_default();
        match p.album.get() {
            None => all,
            Some(folder) if !list::is(&folder, list::ALBUM) => {
                all.into_iter().filter(|f| f.name.strip_prefix(folder.as_str()).is_some_and(|rest| rest.starts_with('/'))).collect()
            }
            Some(_) => p.members.with(|m| all.into_iter().filter(|f| m.iter().any(|n| n.eq_ignore_ascii_case(&f.name))).collect()),
        }
    };
    let count = move || p.on_frame.with(Option::is_some).then(|| shown_photos().len());
    let delete = move |_: &mut EventCx<'_, events::Click>| {
        if let Some(frame) = s.frame.get_untracked() {
            delete_marked(s, p, frame);
        }
    };
    view! {
        column(class = "card") {
            row(class = "card-head") {
                text(class = "section-title") {"On the frame"}
                spacer()
                if move || s.frame.get().is_some() {
                    Button(variant = ButtonVariant::Ghost, size = ButtonSize::Sm, on:click = move |_| {
                        if let Some(frame) = s.frame.get_untracked() { refresh(p, frame) }
                    }) {"Refresh"}
                }
            }
            if move || s.frame.get().is_none() {
                text(class = "muted") {"Connect to a frame to see its photos and videos."}
                Button(variant = ButtonVariant::Outline, on:click = move |_| s.tab.set("frame".into())) {"Find a frame"}
            } else {
                if move || p.marked.with(|m| !m.is_empty()) {
                    row(class = "actions") {
                        text {{move || match p.marked.with(Vec::len) {
                            1 => "1 selected".to_string(),
                            n => format!("{n} selected"),
                        }}}
                        spacer()
                        if move || p.marked.with(Vec::len) == 1 {
                            Button(variant = ButtonVariant::Outline, on:click = move |_| show_marked(s, p)) {"Show"}
                        }
                        Button(variant = ButtonVariant::Ghost, on:click = move |_| p.marked.set(Vec::new())) {"Clear"}
                        AlertDialog {
                            AlertDialogTrigger(variant = ButtonVariant::Destructive) {"Delete"}
                            AlertDialogContent {
                                AlertDialogHeader {
                                    AlertDialogTitle {{move || match p.marked.with(Vec::len) {
                                        1 => "Delete it from the frame?".to_string(),
                                        n => format!("Delete these {n} from the frame?"),
                                    }}}
                                    AlertDialogDescription {{format!("They are removed from the frame's SD card. The copies on this {} stay.", platform::DEVICE)}}
                                }
                                AlertDialogFooter {
                                    AlertDialogCancel {"Keep"}
                                    AlertDialogAction(variant = ButtonVariant::Destructive, disabled = Signal::derive_local(move || s.sending.get()), on:click = delete) {"Delete"}
                                }
                            }
                        }
                    }
                    AlbumActions(photos = p)
                } else {
                    text(class = "muted") {{move || {
                        let status = p.frame_status.get();
                        match count() {
                            _ if !status.is_empty() => status,
                            None => String::new(),
                            Some(0) => "Nothing yet.".into(),
                            Some(1) => "1 photo or video. Tap it to show it, put it in an album, or delete it.".into(),
                            Some(n) => format!("{n} photos and videos. Tap some to put them in an album or delete them, or one to show it."),
                        }
                    }}}
                }
                AlbumChips(photos = p)
                column(class = "grid") {
                    for file in move || shown_photos(), key = |f: &FileInfo| f.name.clone() {
                        Tile(photos = p, name = file.name)
                    }
                }
            }
        }
    }
}

#[component]
pub fn PhotosTab() -> impl IntoView {
    let s = State::current();
    let p = s.photos;
    let busy = Signal::derive_local(move || s.sending.get());
    view! {
        column(class = "stack") {
            if move || p.items.with(|i| !i.is_empty()) {
                Editor(photos = p)
            } else {
                column(class = "card") {
                    text(class = "section-title") {"Add photos and videos"}
                    text(class = "muted") {"You choose what shows of each photo. A video is converted first, then sent: about 20 to 100 MB a minute, which takes about as long as watching it. It plays when its turn in the album comes."}
                    if move || p.on_frame.with(Option::is_some) {
                        ChoiceRow(choice = p.into, none = "No album", label = "New album", example = "Or type a new album")
                    }
                    if move || p.progress.get().is_some() {
                        Progress(value = Signal::derive_local(move || p.progress.get().map(|v| v * 100.0)), max = 100.0, label = "Sending")
                    }
                    if move || !p.status.get().is_empty() {
                        text(class = "muted") {{move || p.status.get()}}
                    }
                    Button(class = "wide", on:click = move |_| pick_photos(p)) {"Choose photos"}
                    Button(class = "wide", variant = ButtonVariant::Outline, disabled = busy, on:click = move |_| pick_videos(s, p)) {"Choose videos"}
                }
            }
            OnFrame(photos = p)
        }
    }
}
