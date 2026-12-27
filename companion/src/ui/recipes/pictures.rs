/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

/// Where the frame's picture `name` is kept here.
pub(super) fn kept_file(name: &str) -> PathBuf {
    platform::cache_dir().join(format!("recipe-pictures/{}", name.to_lowercase()))
}

pub(super) fn keep(name: &str, jpeg: &[u8]) {
    let to = kept_file(name);
    if let Some(dir) = to.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(to, jpeg);
}

/// Bumped to stop reading (a new listing or another frame).
pub(super) static FETCH: AtomicU64 = AtomicU64::new(0);

/// `picked` as a picture for the frame's screen.
pub(super) fn made(picked: &Picked) -> Result<Waiting, String> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let (_, jpeg) = photo::prepare(&picked.name, &picked.bytes)?;
    let file = platform::cache_dir().join(format!("meal-{}-{}.jpg", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&file, &jpeg).map_err(|e| e.to_string())?;
    Ok(Waiting { file: file.to_string_lossy().into_owned(), jpeg: Arc::new(jpeg) })
}

/// What to do with photos from the camera or the gallery.
type Then = fn(State, Vec<Picked>);

pub(super) fn photos(s: State, camera: bool, then: Then) {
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
pub(super) fn add_pictures(s: State, picked: Vec<Picked>) {
    let m = s.recipes;
    let writing = m.editing.get_untracked().is_some();
    let target = if writing { None } else { s.frame.get_untracked().zip(m.open.get_untracked()) };
    if !writing && target.is_none() { return; }
    let refresh_frame = target.as_ref().map(|(frame, _)| *frame);
    let mut taken = m.pictures.get_untracked();
    s.sending.set(true);
    s.status.set(if writing { "Opening the photo..." } else { "Sending the photo..." }.into());
    in_background(
        move || {
            let made = picked.iter().map(made).collect::<Result<Vec<_>, _>>()?;
            if let Some((frame, file)) = target {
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
            if let Some(frame) = refresh_frame {
                refresh(s, frame);
            }
        },
    );
}

/// Send `picture` as another one of recipe `file`; its name there.
pub(super) fn send_picture(frame: Frame, file: &str, taken: &[String], picture: &Waiting) -> Result<String, String> {
    let to = recipe::picture_name(file, taken);
    let reply = http::upload_recipe_picture(frame.http(), &to, &picture.jpeg)?;
    if !reply.ok() {
        return Err(reply.body);
    }
    keep(&to, &picture.jpeg);
    let _ = std::fs::remove_file(&picture.file);
    Ok(to)
}

/// The picture kept of `name`, if it is here.
#[component]
pub(super) fn Picture(name: Signal<Option<String>, LocalStorage>) -> impl IntoView {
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
pub(super) fn RecipeCard(file: String) -> impl IntoView {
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
pub(super) fn Meals(file: Signal<String, LocalStorage>) -> impl IntoView {
    let s = State::current();
    let m = s.recipes;
    view! {
        row(class = "strip") {
            for name in move || {
                let file = file.get();
                if file.is_empty() { Vec::new() } else { m.pictures_of(&file) }
            }, key = |n: &String| n.clone() {
                Meal(name = name)
            }
            for path in move || m.waiting.get().into_iter().map(|w| w.file).collect::<Vec<_>>(), key = |f: &String| f.clone() {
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
