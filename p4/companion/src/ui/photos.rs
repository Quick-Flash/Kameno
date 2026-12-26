/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Photos: the albums and everything on the frame. One opens to show it, put
//! it in albums (an `.album` file: a photo can be in many) or delete it;
//! several are selected for the same. Picked videos are converted and sent
//! at once. Picked photos are fitted first, each in a screen-shaped
//! (1024:600) window, upright, placed by [`photo::Crop::auto`]: drag to
//! move it, pinch to zoom, switch fill and whole, turn it. Send renders
//! each 1024x600 JPEG from the full photo and uploads it. The thumbnails
//! are the ones this phone kept when it sent them, or are made from the
//! frame's files.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use image::DynamicImage;
use zgui::prelude::*;
use zgui_ui::prelude::*;

use super::groups::{self, Groups, MemberChipsProps};
use super::home::{FrameViewProps, do_now};
use super::outbox::{self, OutboxProps};
use super::parts::*;
use super::platform::{self, Picked, PickedVideo};
use super::{State, icons, in_background};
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
    /// The frame's photos; `None` until listed.
    pub(super) on_frame: RwSignal<Option<Vec<FileInfo>>>,
    /// Changes when a frame photo's thumbnail arrives.
    thumbs: RwSignal<u64>,
    pub(super) albums: Groups,
    /// The album being looked through.
    album: RwSignal<Option<String>>,
    /// The album sent photos go in.
    into: RwSignal<Option<String>>,
    /// The photo opened.
    pub(super) open: RwSignal<Option<String>>,
    selecting: RwSignal<bool>,
    /// Frame photos selected.
    marked: RwSignal<Vec<String>>,
    /// The sheets: what to add, and which albums for those selected.
    pub(super) adding: RwSignal<bool, LocalStorage>,
    choosing: RwSignal<bool, LocalStorage>,
    search: RwSignal<Option<String>, LocalStorage>,
}

impl Photos {
    pub(super) fn new() -> Self {
        Photos {
            items: RwSignal::new(Vec::new()),
            selected: RwSignal::new(None),
            shown: RwSignal::new(None),
            crop: RwSignal::new(photo::Crop::default()),
            on_frame: RwSignal::new(None),
            thumbs: RwSignal::new(0),
            albums: Groups::new(FOLDER, list::ALBUM),
            album: RwSignal::new(None),
            into: RwSignal::new(None),
            open: RwSignal::new(None),
            selecting: RwSignal::new(false),
            marked: RwSignal::new(Vec::new()),
            adding: RwSignal::new_local(false),
            choosing: RwSignal::new_local(false),
            search: RwSignal::new_local(None),
        }
    }

    /// Forget the frame's listing (another frame was chosen).
    pub fn forget_frame(self) {
        FETCH.fetch_add(1, Ordering::Relaxed);
        self.on_frame.set(None);
        self.albums.all.set(Vec::new());
        self.album.set(None);
        self.into.set(None);
        self.open.set(None);
        self.stop_selecting();
    }

    fn stop_selecting(self) {
        self.selecting.set(false);
        self.marked.set(Vec::new());
    }

    /// Whether photos are being fitted.
    pub fn items_open(self) -> bool {
        self.items.with(|i| !i.is_empty())
    }

    /// Whether a page covers the tab's own.
    pub fn deep(self) -> bool {
        self.open.get().is_some() || self.selecting.get()
    }

    /// One page back, if there is one.
    pub fn back(self) -> bool {
        if self.items.with_untracked(|i| !i.is_empty()) {
            clear(self);
        } else if self.open.get_untracked().is_some() {
            self.open.set(None);
        } else if self.selecting.get_untracked() {
            self.stop_selecting();
        } else if self.album.get_untracked().is_some() {
            self.album.set(None);
        } else {
            return false;
        }
        true
    }
}

fn cache_file(name: &str) -> PathBuf {
    platform::cache_dir().join(name)
}

pub(super) fn is_video(name: &str) -> bool {
    FileKind::of(name) == Some(FileKind::Video)
}

/// Where the thumbnail of the frame's photo `name` is kept. The card's
/// names ignore case, and a listing may give them in capitals.
pub(super) fn frame_thumb(name: &str) -> PathBuf {
    cache_file(&format!("frame-thumbs/{}.png", name.to_lowercase().replace(['/', '\\'], "_")))
}

/// Add `files` to the strip, make their thumbnails, and open the first if
/// none is selected.
pub fn add(s: State, files: Vec<Picked>) {
    let p = s.photos;
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let new: Vec<Item> = files
        .into_iter()
        .map(|f| Item { id: NEXT.fetch_add(1, Ordering::Relaxed), picked: Arc::new(f), thumb: None, crop: None, error: None })
        .collect();
    let Some(first) = new.first().map(|i| i.id) else { return };
    let work: Vec<(u64, Arc<Picked>)> = new.iter().map(|i| (i.id, Arc::clone(&i.picked))).collect();
    if p.items.with_untracked(Vec::is_empty) {
        p.into.set(p.album.get_untracked());
    }
    p.items.update(|items| items.extend(new));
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

/// Send none of them.
fn clear(p: Photos) {
    for id in p.items.with_untracked(|items| items.iter().map(|i| i.id).collect::<Vec<_>>()) {
        p.selected.set(None);
        remove(p, id);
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
fn send_all(s: State, p: Photos, frame: Option<Frame>) {
    keep_edits(p);
    let items = p.items.get_untracked();
    if items.is_empty() {
        return;
    }
    let into = p.into.get_untracked().and_then(|file| p.albums.get(&file));
    let folder = p.albums.upload_folder(into.as_ref().map(|g| g.file.as_str()));
    let total = items.len();
    s.sending.set(true);
    s.progress.set(Some(0.0));
    let action = if frame.is_some() { "Sending" } else { "Saving" };
    s.status.set(format!("{action} 1 of {total}..."));
    p.items.update(|items| items.iter_mut().for_each(|i| i.error = None));
    let ui = ui();
    std::thread::spawn(move || {
        let mut names = Vec::new();
        for (n, item) in items.into_iter().enumerate() {
            let progress_ui = ui.clone();
            let result = send_one(frame, &folder, &item, move |part| {
                let done = (n as f64 + part) / total as f64;
                progress_ui.post(move || s.progress.set(Some(done)));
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
                    s.status.set(format!("{action} {} of {total}...", n + 2));
                }
            });
        }
        let put = frame.map(|f| groups::sent(f, FOLDER, list::ALBUM, into.as_ref(), &names)).unwrap_or_default();
        ui.post(move || {
            s.sending.set(false);
            s.progress.set(None);
            let Some(frame) = frame else {
                s.status.set(format!("Saved {} of {total} on this {}.", names.len(), platform::DEVICE));
                outbox::reload(s);
                return;
            };
            s.status.set(match (names.len(), total - names.len()) {
                (1, 0) => format!("Sent the photo.{put}"),
                (n, 0) => format!("Sent {n} photos.{put}"),
                (n, _) => format!("Sent {n} of {total}.{put} Tap a photo marked ! to see why it failed."),
            });
            refresh(s, frame);
        });
    });
}

/// Render, encode and upload one photo into `folder`; keep a thumbnail of what the frame
/// got. Returns its name there.
fn send_one(frame: Option<Frame>, folder: &str, item: &Item, progress: impl Fn(f64) + 'static) -> Result<String, String> {
    let picked = &item.picked;
    let full = match CURRENT.lock().ok().and_then(|c| c.as_ref().filter(|c| c.id == item.id).map(|c| Arc::clone(&c.full))) {
        Some(full) => full,
        None => Arc::new(photo::open(&picked.name, &picked.bytes)?),
    };
    let crop = item.crop.unwrap_or_else(|| photo::Crop::auto(full.width(), full.height()));
    let picture = photo::render(&full, &crop);
    let (send_name, jpeg) = photo::encode(&picked.name, &picture)?;
    let Some(frame) = frame else {
        let saved = crate::core::pending::save(&outbox::root(), &send_name, &jpeg, [])?;
        progress(1.0);
        return Ok(saved);
    };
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
    // Those of the album looked at.
    let into = p.album.get_untracked().and_then(|file| p.albums.get(&file));
    let folder = p.albums.upload_folder(into.as_ref().map(|g| g.file.as_str()));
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
                    s.progress.set(Some(0.0));
                    s.status.set(text);
                });
            };
            // In steps of a percent: thousands of redraws help nobody.
            let mut last = 0;
            let mut show = |part: f64| {
                let percent = (part * 100.0) as u32;
                if percent != last {
                    last = percent;
                    ui.post(move || s.progress.set(Some(part)));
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
        let put = groups::sent(frame, FOLDER, list::ALBUM, into.as_ref(), &names);
        ui.post(move || {
            s.sending.set(false);
            s.progress.set(None);
            s.status.set(match (names.len(), failures.is_empty()) {
                (1, true) => format!("Sent the video.{put}"),
                (n, true) => format!("Sent {n} videos.{put}"),
                (_, false) => format!("{}{put}", failures.join("\n")),
            });
            refresh(s, frame);
        });
    });
}

/// Bring up photo or video `name` on the frame.
fn show_on_frame(s: State, name: String) {
    let Some(frame) = s.frame.get_untracked() else { return };
    in_background(
        move || Link::connect(frame.protocol()).and_then(|mut link| link.start_game(&name)),
        move |result| {
            s.status.set(result.map_or_else(|e| e, |()| "It is on the frame.".into()));
            s.ask_now();
        },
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

/// List the frame's photos, videos and albums.
pub fn refresh(s: State, frame: Frame) {
    let p = s.photos;
    in_background(
        move || {
            let (files, folders) = Link::connect(frame.protocol())?.list_all(FOLDER)?;
            let albums = groups::load(frame, list::ALBUM, &files, folders);
            Ok((files, albums))
        },
        move |result: Result<_, String>| match result {
            Ok((files, albums)) => {
                let files: Vec<_> = files.into_iter().filter(|f| matches!(FileKind::of(&f.name), Some(FileKind::Photo | FileKind::Video))).collect();
                p.marked.update(|m| m.retain(|name| files.iter().any(|f| &f.name == name)));
                p.albums.set(albums);
                if p.album.get_untracked().is_some_and(|a| p.albums.get(&a).is_none()) {
                    p.album.set(None);
                }
                fetch_thumbs(p, frame, files.clone());
                p.on_frame.set(Some(files));
            }
            Err(e) => s.status.set(e),
        },
    );
}

/// Delete `names` from the frame and from its albums.
fn delete(s: State, names: Vec<String>) {
    let p = s.photos;
    let Some(frame) = s.frame.get_untracked() else { return };
    s.sending.set(true);
    s.status.set(format!("Deleting {}...", names.len()));
    let albums = p.albums.all.get_untracked();
    in_background(
        move || {
            let mut link = Link::connect(frame.protocol())?;
            let (gone, kept): (Vec<_>, Vec<_>) = names.into_iter().partition(|name| link.delete(&format!("{FOLDER}/{name}")).is_ok());
            for name in &gone {
                let _ = std::fs::remove_file(frame_thumb(name));
            }
            groups::forget(frame, FOLDER, list::ALBUM, &albums, &gone);
            Ok::<_, String>((gone.len(), kept.len()))
        },
        move |result| {
            s.sending.set(false);
            p.open.set(None);
            p.stop_selecting();
            refresh(s, frame);
            s.status.set(match result {
                Ok((n, 0)) => format!("Deleted {n}."),
                Ok((_, kept)) => format!("{kept} could not be deleted."),
                Err(e) => e,
            });
        },
    );
}

/// Ask, then delete `names`.
fn ask_delete(s: State, names: Vec<String>) {
    let title = match names.as_slice() {
        [] => return,
        [one] if is_video(one) => "Delete this video?".to_string(),
        [_] => "Delete this photo?".to_string(),
        many => format!("Delete {} of them?", many.len()),
    };
    let they = if names.len() == 1 { "It goes" } else { "They go" };
    let text = format!("{they} from the frame and every album. The originals on your {} stay.", platform::DEVICE);
    ask(s, title, text, move || delete(s, names.clone()));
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
        Tap(
            class = "thumb",
            label = item.picked.name.clone(),
            class:on = move || p.selected.get() == Some(id),
            on:click = move |_| if p.selected.get_untracked() != Some(id) { select(p, id) }
        ) {
            if move || has_thumb {
                image(class = "fill", src = thumb.clone())
            } else {
                text(class = "dim") {"..."}
            }
            if move || failed {
                text(class = "failed") {"!"}
            }
        }
    }
}

/// Before sending: each photo as the frame will show it, and the album.
#[component]
fn FitPage() -> impl IntoView {
    let s = State::current();
    let p = s.photos;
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
            Err(e) => s.status.set(e),
        });
    };
    let send = move |_: &mut EventCx<'_, events::Click>| {
        send_all(s, p, s.frame.get_untracked().filter(|_| s.online.get_untracked()));
    };
    let selected_error = move || {
        let id = p.selected.get()?;
        p.items.with(|items| items.iter().find(|i| i.id == id)?.error.clone())
    };
    let place = move || {
        let id = p.selected.get();
        p.items.with(|items| format!("{} of {}", items.iter().position(|i| Some(i.id) == id).map_or(1, |at| at + 1), items.len()))
    };
    let busy = Signal::derive_local(move || s.sending.get());
    let whole = Signal::derive_local(move || p.crop.get().fit);
    let albums = move || p.albums.all.with(|all| all.iter().map(|g| g.file.clone()).collect::<Vec<_>>());
    let new_album = move |_: &mut EventCx<'_, events::Click>| {
        name(s, "New album", "Summer at the lake", move |title| {
            if let Some(file) = p.albums.named(s, &title) {
                p.into.set(Some(file));
            }
        });
    };
    view! {
        column(class = "page over") {
            row(class = "top") {
                Round(icon = icons::X, label = "Do not send", disabled = busy, on:click = move |_| clear(p))
                text(class = "title grow") {"Fit to the frame"}
                text(class = "dim") {{place}}
            }
            column(class = "body") {
                CropView(photos = p)
                text(class = "hint") {{move || match (p.crop.get().fit, platform::CAMERA) {
                    (true, _) => "The whole photo, over a blurred copy of itself.",
                    (_, true) => "Drag and pinch. This is exactly what will show.",
                    _ => "Drag, and scroll to zoom. This is exactly what will show.",
                }}}
                if move || selected_error().is_some() {
                    text(class = "error") {{move || selected_error().unwrap_or_default()}}
                }
                row(class = "segments") {
                    Tap(class:on = move || !whole.get(), on:click = move |_| set_fit(false)) { text {"Fill the screen"} }
                    Tap(class:on = move || whole.get(), on:click = move |_| set_fit(true)) { text {"Whole photo"} }
                }
                row(class = "row") {
                    row(class = "strip grow") {
                        for item in move || p.items.get(), key = |i: &Item| (i.id, i.thumb.clone(), i.error.is_some()) {
                            StripItem(photos = p, item = item)
                        }
                        Tap(class = "thumb new", label = "Add more photos", on:click = move |_| pick_photos(s)) { Icon(d = icons::PLUS) }
                    }
                    Round(icon = icons::ROT, label = "Turn", on:click = turn)
                    Round(icon = icons::TRASH, label = "Leave this one out", disabled = busy, on:click = move |_| if let Some(id) = p.selected.get_untracked() { remove(p, id) })
                }
                if move || s.online.get() {
                    text(class = "h2") {"Album"}
                    row(class = "chips") {
                        Chip(name = "None", on = Signal::derive_local(move || p.into.get().is_none()), on:click = move |_| p.into.set(None))
                        for file in move || albums(), key = |f: &String| f.clone() {
                            IntoChip(photos = p, file = file)
                        }
                        Tap(class = "chip", on:click = new_album) { text {"+ New"} }
                    }
                }
                spacer()
            }
            column(class = "foot") {
                Tap(class = "main", disabled = busy, on:click = send) {
                    Icon(d = icons::UP)
                    text {{move || {
                        let n = p.items.with(Vec::len);
                        let action = if s.online.get() { "Send" } else { "Save for later" };
                        format!("{action} ({n})")
                    }}}
                }
            }
        }
    }
}

#[component]
fn IntoChip(photos: Photos, file: String) -> impl IntoView {
    let title = list::title(&file).to_string();
    let key = RwSignal::new_local(file);
    let on = Signal::derive_local(move || photos.into.with(|into| key.with(|k| into.as_ref() == Some(k))));
    view! { Chip(name = title, on = on, on:click = move |_| photos.into.set(Some(key.get_untracked()))) }
}

fn pick_photos(s: State) {
    let ui = ui();
    platform::pick("image/*", move |picked| ui.post(move || shared(s, picked)));
}

fn pick_videos(s: State) {
    let Some(frame) = s.frame.get_untracked() else {
        return s.status.set("Not connected to a frame yet.".into());
    };
    let ui = ui();
    let asked = platform::pick_videos(move |files| {
        ui.post(move || if !files.is_empty() { send_videos(s, s.photos, frame, files) });
    });
    if let Err(e) = asked {
        s.status.set(e);
    }
}

/// Picked here, or shared from another app.
pub fn shared(s: State, files: Result<Vec<Picked>, String>) {
    match files {
        Err(e) => s.status.set(e),
        Ok(files) => add(s, files),
    }
}

/// The picture this phone keeps of the frame's photo `name`, once it is there.
#[component]
pub fn Thumb(name: Signal<Option<String>, LocalStorage>) -> impl IntoView {
    let thumbs = State::current().photos.thumbs;
    let file = move || {
        thumbs.track();
        name.get().map(|n| frame_thumb(&n)).filter(|f| f.exists()).map(|f| f.to_string_lossy().into_owned())
    };
    view! {
        if move || file().is_some() {
            image(class = "fill", src = file)
        } else {
            box(class = "fill blank") { Icon(d = icons::PHOTO) }
        }
    }
}

/// A photo on the frame: tap to open it, or to select it.
#[component]
fn Cell(photos: Photos, name: String) -> impl IntoView {
    let p = photos;
    let video = is_video(&name);
    let key = RwSignal::new_local(name.clone());
    let marked = move || p.selecting.get() && p.marked.with(|m| key.with(|k| m.contains(k)));
    let tap = move |_: &mut EventCx<'_, events::Click>| {
        let name = key.get_untracked();
        if !p.selecting.get_untracked() {
            return p.open.set(Some(name));
        }
        p.marked.update(|m| match m.iter().position(|n| *n == name) {
            Some(at) => {
                m.remove(at);
            }
            None => m.push(name),
        });
    };
    view! {
        Tap(class = "cell", label = name, class:on = marked, on:click = tap) {
            Thumb(name = Signal::derive_local(move || Some(key.get())))
            if move || video {
                row(class = "length") { Icon(d = icons::PLAY, size = 14) text {"Video"} }
            }
            if move || marked() {
                box(class = "ring")
                box(class = "tick") { Icon(d = icons::CHECK, size = 16) }
            }
        }
    }
}

/// An album's cover, name and size.
#[component]
fn AlbumTile(photos: Photos, file: String) -> impl IntoView {
    let s = State::current();
    let p = photos;
    let title = list::title(&file).to_string();
    let key = RwSignal::new_local(file);
    let group = move || key.with(|file| p.albums.get(file));
    let cover = Signal::derive_local(move || group().and_then(|g| g.members.first().cloned()));
    let count = move || {
        let n = group().map_or(0, |g| g.members.len());
        let on = s.now.with(|now| now.as_ref().is_some_and(|now| now.game.is_empty() && key.with(|k| now.album.eq_ignore_ascii_case(k))));
        if on { format!("{n}, showing now") } else { n.to_string() }
    };
    view! {
        Tap(class = "album", on:click = move |_| p.album.set(Some(key.get_untracked()))) {
            box(class = "cover") { Thumb(name = cover) }
            text(class = "strong") {{title}}
            text(class = "dim") {{count}}
        }
    }
}

/// One photo, as large as the screen lets it.
#[component]
fn OpenPage() -> impl IntoView {
    let s = State::current();
    let p = s.photos;
    let name = Signal::derive_local(move || p.open.get());
    let names = Signal::derive_local(move || p.open.get().into_iter().collect::<Vec<_>>());
    let title = move || if name.get().is_some_and(|n| is_video(&n)) { "Video" } else { "Photo" };
    view! {
        column(class = "page over") {
            row(class = "top") {
                Round(icon = icons::BACK, label = "Back", on:click = move |_| p.open.set(None))
                text(class = "title") {{title}}
            }
            column(class = "body") {
                FrameView(name = name, large = true)
                text(class = "hint") {{move || name.get().map(|n| super::library::title(&n)).unwrap_or_default()}}
                text(class = "h2") {"In these albums"}
                MemberChips(groups = p.albums, names = names, new = "New album", example = "Summer at the lake")
            }
            row(class = "actions") {
                Tap(on:click = move |_| if let Some(n) = name.get_untracked() { show_on_frame(s, n) }) { Icon(d = icons::PHOTO) text {"Show now"} }
                Tap(class = "danger", on:click = move |_| ask_delete(s, names.get_untracked())) { Icon(d = icons::TRASH) text {"Delete"} }
            }
        }
    }
}

#[component]
pub fn PhotosPage() -> impl IntoView {
    let s = State::current();
    let p = s.photos;
    let shown_photos = move || {
        let album = p.album.get().and_then(|file| p.albums.get(&file));
        let mut all = p.on_frame.get().unwrap_or_default();
        all.retain(|f| album.as_ref().is_none_or(|a| a.has(&f.name)) && found(p.search, &f.name));
        all
    };
    let albums = move || p.albums.all.with(|all| all.iter().map(|g| g.file.clone()).collect::<Vec<_>>());
    let album_title = move || p.album.get().map(|f| list::title(&f).to_string()).unwrap_or_default();
    let marked = Signal::derive_local(move || p.marked.get());
    let busy = Signal::derive_local(move || s.sending.get());
    let new_album = move |_: &mut EventCx<'_, events::Click>| {
        name(s, "New album", "Summer at the lake", move |title| p.album.set(p.albums.named(s, &title)));
    };
    let all = move |_: &mut EventCx<'_, events::Click>| p.marked.set(shown_photos().into_iter().map(|f| f.name).collect());
    let is_list = move || p.album.get().is_some_and(|a| p.albums.is_list(&a));
    let delete_album = move |_: &mut EventCx<'_, events::Click>| {
        let Some(file) = p.album.get_untracked() else { return };
        ask(s, format!("Delete the album {}?", list::title(&file)), "Only the album goes. Its photos stay on the frame.", move || {
            p.albums.delete(s, file.clone());
            p.album.set(None);
        });
    };
    let show_album = move |_: &mut EventCx<'_, events::Click>| if let Some(file) = p.album.get_untracked() { do_now(s, format!("album {file}")) };
    let start_select = move |_: &mut EventCx<'_, events::Click>| p.selecting.set(true);
    view! {
        column(class = "page") {
            if move || p.selecting.get() {
                row(class = "top") {
                    Round(icon = icons::X, label = "Stop selecting", on:click = move |_| p.stop_selecting())
                    text(class = "title grow") {{move || format!("{} selected", p.marked.with(Vec::len))}}
                    Tap(class = "plain", on:click = all) { text {"All"} }
                }
            } else {
                if move || p.album.get().is_some() {
                    row(class = "top") {
                        Round(icon = icons::BACK, label = "Back", on:click = move |_| p.album.set(None))
                        text(class = "title grow") {{album_title}}
                        Tap(class = "plain", on:click = start_select) { text {"Select"} }
                        if move || is_list() {
                            Round(icon = icons::TRASH, label = "Delete this album", disabled = busy, on:click = delete_album)
                        }
                    }
                } else {
                    row(class = "top") {
                        text(class = "title grow") {"Photos"}
                        if move || s.frame.get().is_some() {
                            Tap(class = "plain", on:click = start_select) { text {"Select"} }
                            Round(icon = icons::SEARCH, label = "Search", on:click = move |_| p.search.set(Some(String::new())))
                        }
                    }
                }
            }
            column(class = "body") {
                if move || p.album.get().is_none() && !p.selecting.get() {
                    Outbox(kind = FileKind::Photo)
                }
                if move || p.search.get().is_some() {
                    SearchField(search = p.search)
                }
                if move || s.frame.get().is_none() {
                    NoFrame(text = "Connect to your frame to see its photos and videos.")
                } else {
                    if move || p.album.get().is_none() && !p.selecting.get() && p.search.get().is_none() {
                        row(class = "albums") {
                            for file in move || albums(), key = |f: &String| f.clone() {
                                AlbumTile(photos = p, file = file)
                            }
                            Tap(class = "album", on:click = new_album) {
                                box(class = "cover new") { Icon(d = icons::PLUS, size = 30) }
                                text(class = "strong") {"New album"}
                            }
                        }
                        row(class = "row") {
                            text(class = "h2 grow") {"Everything"}
                            text(class = "dim") {{move || p.on_frame.with(|f| f.as_ref().map(|f| format!("{} on the frame", f.len())).unwrap_or_default())}}
                        }
                    }
                    if move || p.album.get().is_some() && !p.selecting.get() && s.now.with(Option::is_some) {
                        Tap(class = "main", on:click = show_album) { Icon(d = icons::PLAY) text {"Show it on the frame"} }
                    }
                    if move || p.on_frame.with(Option::is_some) && shown_photos().is_empty() {
                        text(class = "hint") {{move || if p.album.get().is_some() { "Nothing in it yet. Add some, or open a photo to put it in." } else { "Nothing here yet." }}}
                    }
                    column(class = "grid") {
                        for file in move || shown_photos(), key = |f: &FileInfo| f.name.clone() {
                            Cell(photos = p, name = file.name)
                        }
                    }
                    box(class = "gap")
                }
            }
            if move || p.selecting.get() {
                row(class = "actions") {
                    Tap(disabled = Signal::derive_local(move || marked.with(Vec::len) != 1), on:click = move |_| if let Some(n) = marked.with_untracked(|m| m.first().cloned()) { show_on_frame(s, n) }) { Icon(d = icons::PHOTO) text {"Show now"} }
                    Tap(disabled = Signal::derive_local(move || marked.with(Vec::is_empty)), on:click = move |_| p.choosing.set(true)) { Icon(d = icons::ALBUM) text {"Add to album"} }
                    Tap(class = "danger", disabled = Signal::derive_local(move || busy.get() || marked.with(Vec::is_empty)), on:click = move |_| ask_delete(s, marked.get_untracked())) { Icon(d = icons::TRASH) text {"Delete"} }
                }
            } else {
                Tap(class = "add", disabled = busy, on:click = move |_| {
                    if s.online.get_untracked() { p.adding.set(true) } else { pick_photos(s) }
                }) { Icon(d = icons::PLUS) text {"Add"} }
            }
            if move || p.open.get().is_some() {
                OpenPage()
            }
            Sheet(open = p.choosing) {
                SheetContent(side = SheetSide::Bottom, dismiss_control = false, class = "sheet") {
                    row(class = "row") {
                        SheetTitle {{move || format!("{} selected", marked.with(Vec::len))}}
                        spacer()
                        Round(icon = icons::X, label = "Close", on:click = move |_| p.choosing.set(false))
                    }
                    text(class = "hint left") {"Tap an album to put them in it or take them out. A photo can be in several."}
                    MemberChips(groups = p.albums, names = marked, new = "New album", example = "Summer at the lake")
                    Tap(class = "main", on:click = move |_| { p.choosing.set(false); p.stop_selecting() }) { text {"Done"} }
                }
            }
        }
    }
}

/// What to add: opened from here and from Home.
#[component]
pub fn AddSheet() -> impl IntoView {
    let s = State::current();
    let p = s.photos;
    view! {
        Sheet(open = p.adding) {
            SheetContent(side = SheetSide::Bottom, dismiss_control = false, class = "sheet") {
                row(class = "row") {
                    SheetTitle {"Send to the frame"}
                    spacer()
                    Round(icon = icons::X, label = "Close", on:click = move |_| p.adding.set(false))
                }
                OptionRow(icon = icons::PHOTO, colour = "blue", title = "Photos", text = "You choose what shows of each", on:click = move |_| { p.adding.set(false); pick_photos(s) })
                OptionRow(icon = icons::PLAY, colour = "red", title = "Videos", text = "Converted first, which takes about as long as watching them", on:click = move |_| { p.adding.set(false); pick_videos(s) })
            }
        }
    }
}

/// The photos being fitted, over whatever tab is open.
#[component]
pub fn Fitting() -> impl IntoView {
    let p = State::current().photos;
    view! {
        if move || p.items.with(|i| !i.is_empty()) {
            FitPage()
        }
    }
}
