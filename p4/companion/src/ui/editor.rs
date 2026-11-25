/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Photo editor: each picked photo is shown in a screen-shaped (1024:600)
//! window, upright, placed by [`photo::Crop::auto`]. Drag to move it, pinch
//! to zoom (fill), switch fill/fit, turn it; Send renders the 1024x600 JPEG
//! from the full photo and uploads it. A smaller copy is shown while editing.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use image::DynamicImage;
use zgui::prelude::*;
use zgui_ui::prelude::*;

use super::platform::{self, Picked};
use super::{State, in_background};
use crate::core::{Frame, http, photo};

/// The editing window on the phone, CSS px (1024:600).
const VIEW_W: f32 = 340.0;
const VIEW_H: f32 = VIEW_W * photo::SCREEN_H as f32 / photo::SCREEN_W as f32;
/// Longest side of the preview image.
const PREVIEW: u32 = 1200;

/// The photo being edited: full image (for sending) and its preview file.
struct Current {
    name: String,
    full: Arc<DynamicImage>,
}

static CURRENT: Mutex<Option<Current>> = Mutex::new(None);

/// What the editor shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub preview: String,
    /// The blurred surround of fit, screen-shaped.
    pub surround: String,
    /// Preview size, after the crop's quarter turns.
    pub w: f32,
    pub h: f32,
}

/// Photos waiting for the editor.
#[derive(Clone, Copy)]
pub struct Queue {
    pub pending: RwSignal<Vec<Arc<Picked>>>,
    pub shown: RwSignal<Option<Shown>>,
    pub crop: RwSignal<photo::Crop>,
    pub status: RwSignal<String>,
}

impl Queue {
    pub fn new() -> Self {
        Queue {
            pending: RwSignal::new(Vec::new()),
            shown: RwSignal::new(None),
            crop: RwSignal::new(photo::Crop::default()),
            status: RwSignal::new(String::new()),
        }
    }
}

/// Start editing `photos`.
pub fn begin(q: Queue, photos: Vec<Picked>) {
    q.pending.set(photos.into_iter().map(Arc::new).collect());
    open_next(q);
}

/// Decode the next photo and show it.
fn open_next(q: Queue) {
    let Some(next) = q.pending.with_untracked(|p| p.first().cloned()) else {
        q.shown.set(None);
        return;
    };
    q.status.set(format!("Opening {}...", next.name));
    in_background(
        move || {
            let full = photo::open(&next.name, &next.bytes)?;
            let crop = photo::Crop::auto(full.width(), full.height());
            *CURRENT.lock().map_err(|e| e.to_string())? = Some(Current { name: next.name.clone(), full: Arc::new(full) });
            Ok::<_, String>((preview(0)?, crop))
        },
        move |result| match result {
            Ok((shown, crop)) => {
                q.crop.set(crop);
                q.shown.set(Some(shown));
                q.status.set(String::new());
            }
            Err(e) => {
                q.status.set(e);
                q.pending.update(|p| {
                    p.remove(0);
                });
                open_next(q);
            }
        },
    );
}

/// Write the current photo, turned `turns` quarter turns, as a small PNG.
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
    static SERIAL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    // A new name each time, so the image element reloads it.
    let dir = platform::cache_dir();
    let path = dir.join(format!("supren-preview-{n}.png"));
    small.save(&path).map_err(|e| e.to_string())?;
    // The same surround the frame gets (photo::render), at preview size.
    let surround_path = dir.join(format!("supren-surround-{n}.png"));
    let fit = photo::Crop { fit: true, ..photo::Crop::default() };
    let mut surround = photo::render(&small, &fit);
    let (sw, sh) = (surround.width(), surround.height());
    let fitted = small.resize(sw, sh, image::imageops::FilterType::Triangle);
    let (x, y) = ((sw - fitted.width()) / 2, (sh - fitted.height()) / 2);
    // Cut the photo out again: the editor draws it on top, where it moves.
    for (px, py, p) in surround.enumerate_pixels_mut() {
        if px >= x && px < x + fitted.width() && py >= y && py < y + fitted.height() {
            *p = image::Rgb([0, 0, 0]);
        }
    }
    image::DynamicImage::ImageRgb8(image::imageops::resize(&surround, sw / 2, sh / 2, image::imageops::FilterType::Triangle))
        .save(&surround_path)
        .map_err(|e| e.to_string())?;
    if let Some(old) = n.checked_sub(1) {
        let _ = std::fs::remove_file(dir.join(format!("supren-preview-{old}.png")));
        let _ = std::fs::remove_file(dir.join(format!("supren-surround-{old}.png")));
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

/// Render the current photo as placed and send it; then the next.
fn send_current(s: State, q: Queue, frame: Frame) {
    let crop = q.crop.get_untracked();
    q.status.set("Sending...".into());
    in_background(
        move || {
            let (name, full) = {
                let guard = CURRENT.lock().map_err(|e| e.to_string())?;
                let c = guard.as_ref().ok_or("no photo")?;
                (c.name.clone(), Arc::clone(&c.full))
            };
            let (send_name, jpeg) = photo::encode(&name, &photo::render(&full, &crop))?;
            let reply = http::upload(frame.http(), &send_name, &jpeg, |_| {})?;
            Ok::<_, String>(if reply.ok() { format!("{name}: sent") } else { format!("{name}: {}", reply.body) })
        },
        move |result| {
            s.log(result.unwrap_or_else(|e| e));
            skip(q);
        },
    );
}

fn skip(q: Queue) {
    q.pending.update(|p| {
        if !p.is_empty() {
            p.remove(0);
        }
    });
    open_next(q);
}

/// Send the current and all remaining photos as placed automatically.
fn send_rest(s: State, q: Queue, frame: Frame) {
    let mut rest = q.pending.get_untracked();
    if rest.is_empty() {
        return;
    }
    // The current one keeps its edits.
    let first_crop = q.crop.get_untracked();
    let _ = rest.remove(0);
    let current = CURRENT.lock().ok().and_then(|g| g.as_ref().map(|c| (c.name.clone(), Arc::clone(&c.full))));
    q.pending.set(Vec::new());
    q.shown.set(None);
    s.sending.set(true);
    let ui = ui();
    std::thread::spawn(move || {
        let mut lines = Vec::new();
        if let Some((name, full)) = current {
            lines.push(upload(frame, &name, photo::encode(&name, &photo::render(&full, &first_crop))));
        }
        for p in rest {
            lines.push(upload(frame, &p.name, photo::prepare(&p.name, &p.bytes)));
        }
        ui.post(move || {
            for line in lines {
                s.log(line);
            }
            s.sending.set(false);
        });
    });
}

fn upload(frame: Frame, name: &str, prepared: Result<(String, Vec<u8>), String>) -> String {
    match prepared.and_then(|(n, data)| http::upload(frame.http(), &n, &data, |_| {})) {
        Ok(reply) if reply.ok() => format!("{name}: sent"),
        Ok(reply) => format!("{name}: {}", reply.body),
        Err(e) => format!("{name}: {e}"),
    }
}

/// Two-finger geometry, for pinch zoom.
fn spread(points: &HashMap<u64, (f32, f32)>) -> Option<f32> {
    let mut it = points.values();
    let (a, b) = (it.next()?, it.next()?);
    Some(((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt())
}

#[component]
pub fn Editor(queue: Queue) -> impl IntoView {
    let s = State::current();
    let q = queue;
    // Touches, and the crop and positions when the gesture (re)started.
    let touches: Rc<RefCell<(HashMap<u64, (f32, f32)>, Option<(photo::Crop, (f32, f32), Option<f32>)>)>> =
        Rc::new(RefCell::new((HashMap::new(), None)));
    let centroid = |points: &HashMap<u64, (f32, f32)>| {
        let n = points.len().max(1) as f32;
        let (x, y) = points.values().fold((0.0, 0.0), |a, p| (a.0 + p.0, a.1 + p.1));
        (x / n, y / n)
    };
    let rebase = move |t: &mut (HashMap<u64, (f32, f32)>, Option<(photo::Crop, (f32, f32), Option<f32>)>)| {
        t.1 = (!t.0.is_empty()).then(|| (q.crop.get_untracked(), centroid(&t.0), spread(&t.0)));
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
            let Some(p) = t.0.get_mut(&ev.id.raw()) else { return };
            *p = (ev.position.x.0, ev.position.y.0);
            let (Some((base, from, from_spread)), Some(shown)) = (t.1, q.shown.get_untracked()) else { return };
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
            q.crop.set(photo::Crop { zoom, center, ..base });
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
    let turn = move |_: &mut EventCx<'_, events::Click>| {
        let turns = (q.crop.get_untracked().turns + 1) % 4;
        in_background(move || preview(turns), move |result| match result {
            Ok(shown) => {
                q.crop.update(|c| *c = photo::Crop { turns, center: (0.5, 0.5), zoom: 1.0, ..*c });
                q.shown.set(Some(shown));
            }
            Err(e) => q.status.set(e),
        });
    };
    let place = move || q.shown.get().map(|shown| placement(&shown, &q.crop.get()));
    let px = |v: f32| Some(format!("{v}px"));
    view! {
        column(class = "card") {
            row(class = "actions") {
                text(class = "section-title") {"Place photo"}
                spacer()
                text(class = "muted") {{move || format!("{} left", q.pending.with(Vec::len))}}
            }
            text(class = "muted") {{move || if q.crop.get().fit {
                "The whole photo, over a blurred copy of itself.".to_string()
            } else {
                "Drag to choose what shows; pinch to zoom.".to_string()
            }}}
            column(
                class = "crop-view",
                style:width = move || px(VIEW_W),
                style:height = move || px(VIEW_H),
                on:pointer_down = down,
                on:pointer_move = moved,
                on:pointer_up = move |ev| { ev.release_pointer(); up(ev.id.raw()) },
                on:pointer_cancel = move |ev| { ev.release_pointer(); up_cancel(ev.id.raw()) }
            ) {
                if move || q.crop.get().fit && q.shown.with(Option::is_some) {
                    image(
                        class = "crop-photo",
                        src = move || q.shown.get().map(|s| s.surround),
                        style:left = move || px(0.0),
                        style:top = move || px(0.0),
                        style:width = move || px(VIEW_W),
                        style:height = move || px(VIEW_H)
                    )
                }
                if move || q.shown.with(Option::is_some) {
                    image(
                        class = "crop-photo",
                        src = move || q.shown.get().map(|s| s.preview),
                        style:left = move || place().and_then(|p| px(p.0)),
                        style:top = move || place().and_then(|p| px(p.1)),
                        style:width = move || place().and_then(|p| px(p.2)),
                        style:height = move || place().and_then(|p| px(p.3))
                    )
                }
            }
            row(class = "actions") {
                Button(variant = ButtonVariant::Outline, on:click = move |_| q.crop.update(|c| { c.fit = !c.fit; c.zoom = 1.0; c.center = (0.5, 0.5); })) {
                    {move || if q.crop.get().fit { "Fill screen" } else { "Show whole" }}
                }
                Button(variant = ButtonVariant::Outline, on:click = turn) {"Turn"}
                Button(variant = ButtonVariant::Outline, on:click = move |_| skip(q)) {"Skip"}
            }
            row(class = "actions") {
                Button(on:click = move |_| match s.frame.get_untracked() {
                    Some(frame) => send_current(s, q, frame),
                    None => q.status.set("Connect to a frame first (Frame tab); your photos wait here.".into()),
                }) {"Send"}
                Button(variant = ButtonVariant::Outline, on:click = move |_| match s.frame.get_untracked() {
                    Some(frame) => send_rest(s, q, frame),
                    None => q.status.set("Connect to a frame first (Frame tab); your photos wait here.".into()),
                }) {
                    {move || format!("Send all {}", q.pending.with(Vec::len))}
                }
            }
            if move || !q.status.get().is_empty() {
                text(class = "muted") {{move || q.status.get()}}
            }
        }
    }
}
