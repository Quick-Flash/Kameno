/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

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

/// Bumped to stop reading photos.
pub(super) static READ: AtomicU64 = AtomicU64::new(0);

/// `picked` are more sides of the recipe being photographed.
fn add_sides(s: State, picked: Vec<Picked>) {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let m = s.recipes;
    s.sending.set(true);
    s.status.set("Opening the photo...".into());
    in_background(
        move || {
            let side = |photo: Picked| {
                let small = photo::open(&photo.name, &photo.bytes)?.thumbnail(SCAN_SIDE, SCAN_SIDE).to_rgb8();
                let file = platform::cache_dir().join(format!("kameno-scan-{}-{}.png", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
                small.save(&file).map_err(|e| e.to_string())?;
                Ok(Side { photo: Arc::new(photo), file: file.to_string_lossy().into_owned(), ratio: small.width() as f32 / small.height() as f32 })
            };
            picked.into_iter().map(side).collect()
        },
        move |result: Result<Vec<Side>, String>| {
            s.sending.set(false);
            match result {
                Ok(new) => {
                    s.status.set(String::new());
                    m.sides.update(|all| all.extend(new));
                    m.taking.set(true);
                }
                Err(e) => s.status.set(e),
            }
        },
    );
}

/// Read the photos taken, on this device, and open the editor on the recipe.
fn read_sides(s: State) {
    let m = s.recipes;
    let photos: Vec<Arc<Picked>> = m.sides.get_untracked().into_iter().map(|side| side.photo).collect();
    let run = READ.fetch_add(1, Ordering::Relaxed) + 1;
    let several = photos.len() > 1;
    s.sending.set(true);
    s.status.set(String::new());
    m.scan_progress.set(("Preparing reader...".into(), None));
    m.reading.set(Some(String::new()));
    let ui = ui();
    in_background(
        move || {
            let dir = platform::data_dir();
            let going = || READ.load(Ordering::Relaxed) == run;
            // What it is at, how far (in whole percents), and the line it reads.
            let last = std::cell::RefCell::new((String::new(), 0));
            let show = |what: String, part: f64, line: Option<String>| {
                let now = (what, (part * 100.0) as u32);
                if line.is_none() && *last.borrow() == now {
                    return going();
                }
                last.replace(now.clone());
                ui.post(move || {
                    if READ.load(Ordering::Relaxed) == run {
                        m.scan_progress.set((now.0, Some(part * 100.0)));
                        if let Some(line) = line {
                            m.reading.set(Some(line));
                        }
                    }
                });
                going()
            };
            if !scan::ready(&dir) {
                scan::download(&dir, |part| show("Downloading the reader, this once...".into(), part, None))?;
            }
            if !show("Opening photos...".into(), 0.0, None) {
                return Err("stopped".into());
            }
            let photos = photos.iter().map(|p| photo::open(&p.name, &p.bytes)).collect::<Result<Vec<_>, _>>()?;
            let which = |n: usize| if several { format!("Reading photo {} of {}...", n + 1, photos.len()) } else { "Reading the photo...".into() };
            // Estimate the first 80% across photos. Retrying a rotation must
            // not move the bar backwards. Sorting reports its own fraction.
            let done = std::cell::Cell::new(0.0_f64);
            let photo_progress = |n: usize, part: f64| {
                done.set(done.get().max(0.8 * (n as f64 + part) / photos.len() as f64));
                done.get()
            };
            // How many lines a photo has shows only at its end.
            let lines = std::cell::Cell::new(0);
            scan::read(&dir, &photos, |at| match at {
                scan::Progress::Looking(n, part) => {
                    // Not the last line of the photo before.
                    let clear = (lines.replace(0) > 0).then(String::new);
                    show(which(n), photo_progress(n, part * 0.4), clear)
                }
                scan::Progress::Reading(n, line) => {
                    lines.set(lines.get() + 1);
                    show(which(n), photo_progress(n, 1.0 - 0.6 * 0.93f64.powi(lines.get())), Some(line))
                }
                scan::Progress::Sorting(part) => show("Sorting recipe...".into(), 0.8 + 0.2 * part, Some(String::new())),
            })
        },
        move |result: Result<(Recipe, Vec<Unsure>), String>| {
            s.sending.set(false);
            m.reading.set(None);
            s.status.set(String::new());
            // Stopped meanwhile: back to the photos.
            if READ.load(Ordering::Relaxed) != run {
                return;
            }
            match result {
                Ok((recipe, doubts)) => {
                    // The photos stay, to compare with.
                    let sides = m.sides.get_untracked();
                    m.sides.set(Vec::new());
                    m.edit(String::new(), recipe, Vec::new());
                    m.sides.set(sides);
                    m.doubts.set(doubts);
                }
                Err(e) => s.status.set(e),
            }
        },
    );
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
    let begin = move |camera: bool| {
        m.adding.set(false);
        m.drop_sides();
        photos(s, camera, add_sides);
    };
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
                    OptionRow(icon = icons::CAM, colour = "green", title = "Photograph a card or book", text = "Front, back and as many pages as it has", on:click = move |_| begin(true))
                    OptionRow(icon = icons::PHOTO, colour = "mint", title = "Use photos of a card", text = "That you took before", on:click = move |_| begin(false))
                } else {
                    OptionRow(icon = icons::PHOTO, colour = "green", title = "Photos of a card or book", text = "Front, back and as many pages as it has", on:click = move |_| begin(false))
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

/// One side of the recipe among the photos taken: which it is, and ways to
/// move it forward and to leave it out.
#[component]
fn SideCard(file: String) -> impl IntoView {
    let m = State::current().recipes;
    let key = RwSignal::new_local(file.clone());
    let at = move || m.sides.with(|all| key.with(|k| all.iter().position(|side| side.file == *k))).unwrap_or(0);
    let forward = move |_: &mut EventCx<'_, events::Click>| {
        let n = at();
        if n > 0 {
            m.sides.update(|all| all.swap(n, n - 1));
        }
    };
    let remove = move |_: &mut EventCx<'_, events::Click>| {
        let file = key.get_untracked();
        let _ = std::fs::remove_file(&file);
        m.sides.update(|all| all.retain(|side| side.file != file));
        if m.sides.with_untracked(Vec::is_empty) {
            m.drop_sides();
        }
    };
    view! {
        box(class = "side") {
            image(class = "fill", src = file)
            box(class = "badge") { text {{move || (at() + 1).to_string()}} }
            if move || m.reading.get().is_none() {
                Tap(class = "unpin", label = "Leave this photo out", on:click = remove) { Icon(d = icons::X, size = 18) }
                if move || at() > 0 {
                    Tap(class = "unpin low", label = "Move this photo forward", on:click = forward) { Icon(d = icons::BACK, size = 18) }
                }
            }
        }
    }
}

/// The photos of a recipe while they are taken, and while they are read.
#[component]
pub(super) fn SidesPage() -> impl IntoView {
    let s = State::current();
    let m = s.recipes;
    let busy = Signal::derive_local(move || s.sending.get());
    let ready = RwSignal::new_local(scan::ready(&platform::data_dir()));
    let line = move || m.reading.get().unwrap_or_default();
    view! {
        column(class = "page over") {
            row(class = "top") {
                Round(icon = icons::BACK, label = "Do not use these photos", on:click = move |_| m.stop_reading())
                text(class = "title grow") {{move || if m.reading.get().is_some() { "Reading it" } else { "All of it?" }}}
            }
            column(class = "body") {
                row(class = "sides") {
                    for file in move || m.sides.with(|all| all.iter().map(|side| side.file.clone()).collect::<Vec<_>>()), key = |f: &String| f.clone() { SideCard(file = file) }
                }
                if move || m.reading.get().is_some() {
                    text(class = "readline") {{line}}
                } else {
                    text(class = "dim") {"Add the back and every other page, in the order to read them. It becomes one recipe."}
                    if move || !ready.get() {
                        column(class = "card") {
                            text(class = "strong") {"Needs a download, this once"}
                            text(class = "dim") {{format!("The reader is {:.1} GB: best on Wi-Fi. After that it needs no internet, and your photos never leave this {}.", scan::DOWNLOAD_GB, platform::DEVICE)}}
                        }
                    }
                }
                box(class = "gap low")
            }
            column(class = "foot") {
                if move || m.reading.get().is_some() {
                    text(class = "strong") {{move || {
                        let (stage, percent) = m.scan_progress.get();
                        match percent {
                            Some(value) => format!("{stage}  {}%", value as u32),
                            None => stage,
                        }
                    }}}
                    Progress(value = Signal::derive_local(move || m.scan_progress.with(|p| p.1)), label = "Recipe progress")
                    Tap(class = "quiet", on:click = move |_| m.stop_reading()) { text {"Stop"} }
                } else {
                    row(class = "row two") {
                        if move || platform::CAMERA {
                            Tap(class = "quiet", disabled = busy, on:click = move |_| photos(s, true, add_sides)) { Icon(d = icons::CAM) text {"Another side"} }
                        }
                        Tap(class = "quiet", disabled = busy, on:click = move |_| photos(s, false, add_sides)) { Icon(d = icons::PHOTO) text {{if platform::CAMERA { "From gallery" } else { "Another side" }}} }
                    }
                    Tap(class = "main", disabled = busy, on:click = move |_| read_sides(s)) { text {{move || if ready.get() { "Make the recipe" } else { "Download and make the recipe" }}} }
                }
            }
        }
    }
}
