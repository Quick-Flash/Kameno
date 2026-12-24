/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Recipes: from a link, pasted text or photos of a card or a page, or
//! typed; then checked, changed and saved to the frame with their tags and
//! pictures.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use zgui::prelude::*;
use zgui::reactive::RenderEffect;
use zgui_ui::prelude::*;

use super::games::title;
use super::platform::{self, Picked};
use super::shelf::{Scan, Shelf, Waiting, choose_files, delete, refresh};
use super::{State, in_background};
use crate::core::link::Link;
use crate::core::recipe::{self, Recipe};
use crate::core::{Frame, http, photo, scan, sort, web};

/// Longest side of a scan's preview, px: enough to read it by.
const SCAN_SIDE: u32 = 1400;

/// `picked` as a picture for the frame's screen.
fn made(picked: &Picked) -> Result<Waiting, String> {
    photo::prepare(&picked.name, &picked.bytes).map(|(name, jpeg)| Waiting { name, jpeg: Arc::new(jpeg) })
}

/// Open the editor on what `text` holds: a link's recipe, or itself.
pub fn import(s: State, m: Shelf, text: String) {
    let Some(link) = web::link(&text).map(String::from) else {
        m.status.set(String::new());
        return m.edit(String::new(), &sort::sort(&text, false));
    };
    s.sending.set(true);
    m.status.set("Reading the page...".into());
    in_background(
        move || {
            let (recipe, picture) = web::recipe(&link)?;
            Ok((recipe, picture.and_then(|bytes| made(&Picked { name: "Picture from the page.jpg".into(), bytes }).ok())))
        },
        move |result: Result<_, String>| {
            s.sending.set(false);
            match result {
                Ok((recipe, picture)) => {
                    m.status.set(String::new());
                    m.edit(String::new(), &recipe);
                    m.waiting.set(picture.into_iter().collect());
                }
                Err(e) => m.status.set(e),
            }
        },
    );
}

/// Open the editor on what `photos` of a card or a page say, read on this
/// device.
fn read_photos(s: State, m: Shelf, photos: Vec<Picked>) {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    s.sending.set(true);
    m.status.set("Reading the photo...".into());
    let progress = ui();
    in_background(
        move || {
            let dir = platform::data_dir();
            if !scan::ready(&dir) {
                progress.post(move || m.status.set("Downloading the reader, this once...".into()));
                let shown = std::cell::Cell::new(0);
                scan::download(&dir, |part| {
                    let percent = (part * 100.0) as u32;
                    if shown.replace(percent) != percent {
                        progress.post(move || m.progress.set(Some(part)));
                    }
                })?;
                progress.post(move || {
                    m.progress.set(None);
                    m.status.set("Reading the photo...".into());
                });
            }
            let (mut text, mut scans, mut pictures) = (String::new(), Vec::new(), Vec::new());
            for picked in &photos {
                let image = photo::open(&picked.name, &picked.bytes)?;
                text += &scan::read(&dir, &image)?;
                text.push('\n');
                let small = image.thumbnail(SCAN_SIDE, SCAN_SIDE).to_rgb8();
                let file = platform::cache_dir().join(format!("kameno-scan-{}-{}.png", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
                small.save(&file).map_err(|e| e.to_string())?;
                scans.push(Scan { file: file.to_string_lossy().into_owned(), ratio: small.width() as f32 / small.height() as f32 });
                pictures.push(made(picked)?);
            }
            if text.trim().is_empty() {
                return Err("No text found on the photo. Take it closer, in good light.".into());
            }
            Ok((sort::sort(&text, true), scans, pictures))
        },
        move |result: Result<_, String>| {
            s.sending.set(false);
            m.progress.set(None);
            match result {
                Ok((recipe, scans, pictures)) => {
                    m.status.set(String::new());
                    m.edit(String::new(), &recipe);
                    m.scans.set(scans);
                    m.waiting.set(pictures);
                }
                Err(e) => m.status.set(e),
            }
        },
    );
}

/// What to do with photos from the camera or the gallery.
type Then = fn(State, Shelf, Vec<Picked>);

fn photos(s: State, m: Shelf, camera: bool, then: Then) {
    let ui = ui();
    let done = move |picked: Result<Vec<Picked>, String>| {
        ui.post(move || match picked {
            Err(e) => m.status.set(e),
            Ok(files) if files.is_empty() => {}
            Ok(files) => then(s, m, files),
        });
    };
    if camera { platform::take_photo(done) } else { platform::pick("image/*", done) }
}

/// Keep `picked` as pictures to send with the recipe.
fn add_pictures(s: State, m: Shelf, picked: Vec<Picked>) {
    s.sending.set(true);
    in_background(
        move || picked.iter().map(made).collect::<Vec<_>>(),
        move |all| {
            s.sending.set(false);
            for picture in all {
                match picture {
                    Ok(picture) => m.waiting.update(|w| w.push(picture)),
                    Err(e) => m.status.set(e),
                }
            }
        },
    );
}

/// Read recipe `name` from the frame into the editor.
pub fn open_recipe(s: State, m: Shelf, frame: Frame, name: String) {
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
    let pictures = m.pictures.get_untracked();
    let waiting = m.waiting.get_untracked();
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
                let mut taken = pictures.clone();
                if !old.is_empty() && !old.eq_ignore_ascii_case(&name) {
                    let mut link = Link::connect(frame.protocol())?;
                    link.delete(&format!("{folder}/{old}"))?;
                    // Its pictures follow it.
                    for p in pictures.iter().filter(|p| recipe::picture_of(&old, p)) {
                        let new = recipe::renamed_picture(&old, &name, p);
                        link.rename(&format!("{folder}/{p}"), &format!("{folder}/{new}"))?;
                        taken.push(new);
                    }
                }
                let mut missed = 0;
                for picture in waiting {
                    let to = recipe::picture_name(&name, &taken);
                    if http::upload_recipe_picture(frame.http(), &to, &picture.jpeg).is_ok_and(|reply| reply.ok()) {
                        taken.push(to);
                    } else {
                        missed += 1;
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
                    m.status.set(match missed {
                        0 => format!("Saved {}.", title(&name)),
                        n => format!("Saved {}, but {n} of its pictures did not arrive. Add them again.", title(&name)),
                    });
                }
                Err(e) => m.status.set(e),
            }
            refresh(m, frame);
        },
    );
}

/// The ways to begin a recipe.
#[component]
pub fn RecipeStart(m: Shelf) -> impl IntoView {
    let s = State::current();
    let busy = Signal::derive_local(move || s.sending.get());
    let text = RwSignal::new_local(String::new());
    let go = move |_: &mut EventCx<'_, events::Click>| {
        let given = text.get_untracked();
        if given.trim().is_empty() {
            return m.status.set("Paste a link or a recipe first.".into());
        }
        import(s, m, given);
    };
    let photo_note = if scan::ready(&platform::data_dir()) {
        String::new()
    } else {
        format!(" The first time, it downloads the reader ({} MB).", scan::DOWNLOAD_MB)
    };
    view! {
        column(class = "card") {
            text(class = "section-title") {{m.spec.add}}
            if move || !m.status.get().is_empty() {
                text(class = "muted") {{move || m.status.get()}}
            }
            if move || m.progress.get().is_some() {
                Progress(value = Signal::derive_local(move || m.progress.get().map(|v| v * 100.0)), max = 100.0, label = "Progress")
            }
            text(class = "muted") {{m.spec.blurb}}
            Textarea(value = text, label = "Link or recipe", placeholder = "https://...", class = "touch-input")
            Button(class = "wide", disabled = busy, on:click = go) {"Get the recipe"}
        }
        column(class = "card") {
            text(class = "section-title") {"From a card or a book"}
            text(class = "muted") {{format!("Photograph it, handwritten or printed. It is read on this {}, and you correct it next to the photo.{photo_note}", platform::DEVICE)}}
            row(class = "actions") {
                if move || platform::CAMERA {
                    Button(disabled = busy, on:click = move |_| photos(s, m, true, read_photos)) {"Take a photo"}
                }
                Button(variant = ButtonVariant::Outline, disabled = busy, on:click = move |_| photos(s, m, false, read_photos)) {"Choose photos"}
            }
        }
        column(class = "card") {
            row(class = "actions") {
                Button(variant = ButtonVariant::Outline, disabled = busy, on:click = move |_| m.edit(String::new(), &Recipe::default())) {"Write it yourself"}
                Button(variant = ButtonVariant::Ghost, disabled = busy, on:click = move |_| choose_files(s, m)) {{m.spec.choose}}
            }
        }
    }
}

/// The pictures of the recipe being changed: add and delete them.
#[component]
fn RecipePictures(m: Shelf) -> impl IntoView {
    let s = State::current();
    let busy = Signal::derive_local(move || s.sending.get());
    let mine = move || {
        let file = m.editing.get().unwrap_or_default();
        m.pictures.get().into_iter().filter(|p| !file.is_empty() && recipe::picture_of(&file, p)).collect::<Vec<_>>()
    };
    let waiting = move || m.waiting.get().into_iter().enumerate().collect::<Vec<_>>();
    view! {
        column(class = "list") {
            text(class = "section-title") {"Pictures"}
            for picture in move || mine(), key = |p: &String| p.clone() {
                PictureRow(m = m, name = picture)
            }
            for picture in move || waiting(), key = |(n, p): &(usize, Waiting)| (*n, p.name.clone()) {
                row(class = "rom-row") {
                    text(class = "rom-name") {{picture.1.name.clone()}}
                    spacer()
                    Button(variant = ButtonVariant::Ghost, size = ButtonSize::Sm, on:click = {
                        let at = picture.0;
                        move |_| m.waiting.update(|w| { if at < w.len() { w.remove(at); } })
                    }) {"Remove"}
                }
            }
            row(class = "actions") {
                if move || platform::CAMERA {
                    Button(variant = ButtonVariant::Outline, disabled = busy, on:click = move |_| photos(s, m, true, add_pictures)) {"Take a picture"}
                }
                Button(variant = ButtonVariant::Outline, disabled = busy, on:click = move |_| photos(s, m, false, add_pictures)) {"Add pictures"}
            }
        }
    }
}

/// A picture on the frame.
#[component]
fn PictureRow(m: Shelf, name: String) -> impl IntoView {
    let s = State::current();
    let busy = Signal::derive_local(move || s.sending.get());
    let key = RwSignal::new_local(name.clone());
    let on_delete = move |_: &mut EventCx<'_, events::Click>| {
        if let Some(frame) = s.frame.get_untracked() {
            delete(s, m, frame, key.get_untracked());
        }
    };
    view! {
        row(class = "rom-row") {
            text(class = "rom-name") {{name}}
            spacer()
            Button(variant = ButtonVariant::Ghost, size = ButtonSize::Sm, disabled = busy, on:click = on_delete) {"Delete"}
        }
    }
}

/// Writing or changing a recipe.
#[component]
pub fn RecipeEditor(m: Shelf) -> impl IntoView {
    let s = State::current();
    let busy = Signal::derive_local(move || s.sending.get());
    let heading = move || {
        if m.scans.with(|scans| !scans.is_empty()) {
            "Check it against the photo"
        } else if m.editing.get().is_some_and(|n| n.is_empty()) {
            "New recipe"
        } else {
            "Change recipe"
        }
    };
    // The fields edit local copies (the text boxes need local signals).
    let field = |from: RwSignal<String>| RwSignal::new_local(from.get_untracked());
    let (title, tags, notes, ingredients, steps) = (field(m.title), field(m.tags), field(m.notes), field(m.ingredients), field(m.steps));
    // Another recipe came while this was open (shared from the browser).
    let replaced = RenderEffect::new(move |before: Option<()>| {
        let all = [(m.title, title), (m.tags, tags), (m.notes, notes), (m.ingredients, ingredients), (m.steps, steps)].map(|(from, to)| (from.get(), to));
        if before.is_some() {
            all.into_iter().for_each(|(text, to)| to.set(text));
        }
    });
    on_cleanup_local(move || drop(replaced));
    let save = move |_: &mut EventCx<'_, events::Click>| {
        let Some(frame) = s.frame.get_untracked() else { return };
        let r = Recipe::from_fields(&title.get_untracked(), &tags.get_untracked(), &notes.get_untracked(), &ingredients.get_untracked(), &steps.get_untracked());
        save_recipe(s, m, frame, r);
    };
    view! {
        column(class = "card") {
            text(class = "section-title") {{heading}}
            for scan in move || m.scans.get(), key = |scan: &Scan| scan.file.clone() {
                image(class = "scan", src = scan.file.clone(), style:aspect-ratio = scan.ratio.to_string())
            }
            text(class = "field") {"Title"}
            Input(value = title, label = "Title", placeholder = "Fluffy pancakes", class = "touch-input")
            text(class = "field") {"Ingredients, one per line"}
            Textarea(value = ingredients, label = "Ingredients, one per line", placeholder = "2 cups flour\n2 eggs", class = "touch-input recipe-text")
            text(class = "field") {"Steps, one per line"}
            Textarea(value = steps, label = "Steps, one per line", placeholder = "Whisk the flour and eggs.\nBake 25 minutes.", class = "touch-input recipe-text")
            text(class = "muted") {"A step that names a time (\"bake 25 minutes\") gets a timer on the frame."}
            text(class = "field") {"Notes"}
            Textarea(value = notes, label = "Notes", placeholder = "Serves 4. From Grandma's card.", class = "touch-input")
            text(class = "field") {"Tags, with commas between (the frame filters by them)"}
            Input(value = tags, label = "Tags, with commas between", placeholder = "breakfast, quick", class = "touch-input")
            RecipePictures(m = m)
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
