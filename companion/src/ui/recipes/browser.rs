/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

/// One recipe to read, with its photos.
#[component]
pub(super) fn RecipePage() -> impl IntoView {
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
    view! {
        column(class = "card plainlist") {
            for line in move || {
                let lines = lines.get();
                let line = |(i, (n, l)): (usize, (Option<usize>, &String))| match n {
                    None => (i, true, l.trim_end_matches(':').to_string()),
                    Some(n) if numbers => (i, false, format!("{n}. {l}")),
                    Some(_) => (i, false, l.clone()),
                };
                recipe::numbered(&lines).enumerate().map(line).collect::<Vec<_>>()
            }, key = |l: &(usize, bool, String)| l.clone() { text(class = if line.1 { "partname" } else { "" }) {{line.2.clone()}} }
        }
    }
}

/// The tags in use, by name.
pub(super) fn all_tags(m: Recipes) -> Vec<String> {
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
    view! {
        column(class = "page") {
            row(class = "top") {
                text(class = "title grow") {"Recipes"}
                if move || s.frame.get().is_some() {
                    Round(icon = icons::SEARCH, label = "Search", on:click = move |_| m.search.set(Some(String::new())))
                }
            }
            column(class = "body") {
                Outbox(kind = FileKind::Recipe)
                if move || m.search.get().is_some() {
                    SearchField(search = m.search)
                }
                if move || s.frame.get().is_none() {
                    NoFrame(text = "Connect to your frame to see its recipes.")
                } else {
                    if move || !all_tags(m).is_empty() {
                        row(class = "chips") {
                            Chip(name = "All", on = Signal::derive_local(move || m.tag.with(String::is_empty)), on:click = move |_| m.tag.set(String::new()))
                            for tag in move || all_tags(m), key = |t: &String| t.clone() { FilterChip(tag = tag) }
                        }
                    }
                    if move || m.files.with(|f| f.as_ref().is_some_and(Vec::is_empty)) {
                        text(class = "hint") {"No recipes yet. Add one from a link, a card, or write it."}
                    }
                    column(class = "cards") {
                        for file in move || {
                            let tag = m.tag.get();
                            let mut all = m.files.get().unwrap_or_default();
                            m.read.with(|read| all.retain(|file| {
                                let r = read.get(file);
                                (tag.is_empty() || r.is_some_and(|r| r.tags.iter().any(|t| t.eq_ignore_ascii_case(&tag)))) && found(m.search, r.map_or(&title(file), |r| &r.title))
                            }));
                            all
                        }, key = |f: &String| f.clone() { RecipeCard(file = file) }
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
