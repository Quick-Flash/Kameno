/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

mod ingredients;
use ingredients::*;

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
pub(super) fn EditPage() -> impl IntoView {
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
                    if move || m.waiting.with(Vec::is_empty) && (file.get().is_empty() || m.pictures_of(&file.get()).is_empty()) {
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
                    Choices(line = Line::Title(title))
                    text(class = "field") {"Tags"}
                    row(class = "chips wrap") {
                        for tag in move || {
                            let mut all = all_tags(m);
                            for tag in tags.get() {
                                if !all.iter().any(|t| t.eq_ignore_ascii_case(&tag)) {
                                    all.push(tag);
                                }
                            }
                            all
                        }, key = |t: &String| t.clone() { TagChip(tag = tag, tags = tags) }
                        Tap(class = "chip", on:click = new_tag) { text {"+ New"} }
                    }
                    text(class = "field") {"Notes"}
                    Textarea(value = notes, label = "Notes", placeholder = "Serves 4. From Grandma's card.", class = "input")
                    box(class = "gap low")
                }
            }
            if move || page.get() == Page::Ingredients {
                column(class = "body") {
                    Sources(e = e, steps = false)
                    Rows(e = e, steps = false)
                    box(class = "gap low")
                }
            }
            if move || page.get() == Page::Steps {
                column(class = "body") {
                    Sources(e = e, steps = true)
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
                    text {{move || match page.get() { Page::Dish => "Next: ingredients", Page::Ingredients => "Next: steps", Page::Steps if !s.online.get() => "Save for later", Page::Steps => "Save recipe" }}}
                }
            }
            MeasureSheet(e = e)
        }
    }
}

/// In the editor, the photos the recipe was read from, to compare with.
#[component]
fn Sources(e: Editor, steps: bool) -> impl IntoView {
    let m = State::current().recipes;
    let shown = RwSignal::new_local(false);
    let left = move || m.doubts.with(|d| d.iter().filter(|d| e.list(steps).with(|l| l.lines().contains(&d.line))).count());
    let says = move || match left() {
        0 => "Read from your photo".to_string(),
        1 => "1 line to compare with your photo".into(),
        n => format!("{n} lines to compare with your photo"),
    };
    view! {
        if move || m.sides.with(|all| !all.is_empty()) {
            column(class = "card sources") {
                Tap(class = "row", on:click = move |_| shown.update(|v| *v = !*v)) {
                    Icon(d = icons::PHOTO, size = 22)
                    text(class = "strong grow", class:warn = move || left() > 0) {{says}}
                    text(class = "link") {{move || if shown.get() { "Hide" } else { "Show" }}}
                }
                if move || shown.get() {
                    column(class = "source") {
                        for side in move || m.sides.with(|all| all.iter().map(|side| (side.file.clone(), side.ratio.to_string())).collect::<Vec<_>>()), key = |side: &(String, String)| side.0.clone() {
                            box(class = "paper", style:aspect-ratio = side.1.clone()) { image(class = "fill", src = side.0.clone()) }
                        }
                    }
                }
            }
        }
    }
}
