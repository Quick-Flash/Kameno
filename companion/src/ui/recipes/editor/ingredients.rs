/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

/// A line being written that may have been misread off a photo.
#[derive(Clone, Copy)]
pub(super) enum Line {
    Title(RwSignal<String, LocalStorage>),
    Row(Editor, bool, u32),
}

impl Line {
    fn text(self) -> String {
        match self {
            Line::Title(title) => title.get(),
            Line::Row(e, steps, id) => e.list(steps).with(|d| d.get(id).map(|r| format!("{} {}", r.amount, r.text).trim().to_string())).unwrap_or_default(),
        }
    }

    fn set(self, text: &str) {
        match self {
            Line::Title(title) => title.set(text.into()),
            Line::Row(e, steps, id) => {
                let (amount, text) = if steps { ("", text) } else { draft::split_amount(text) };
                e.list(steps).update(|d| if let Some(r) = d.get_mut(id) { (r.amount, r.text) = (amount.into(), text.into()) });
            }
        }
    }

    /// Its words in doubt: none once it is changed or settled.
    fn doubts(self) -> Option<Vec<Choice>> {
        let text = self.text();
        State::current().recipes.doubts.with(|d| d.iter().find(|d| d.line == text).map(|d| d.words.clone()))
    }

    /// Take `other` for doubtful word `n`, or all as it is. It is settled with
    /// its last word.
    fn settle(self, other: Option<(usize, &str)>) {
        let (doubts, text) = (State::current().recipes.doubts, self.text());
        let Some(at) = doubts.with_untracked(|d| d.iter().position(|d| d.line == text)) else { return };
        let mut line = doubts.with_untracked(|d| d[at].clone());
        if let Some((n, other)) = other {
            line.choose(n, other);
            self.set(&line.line);
        }
        doubts.update(|d| if other.is_none() || line.words.is_empty() { d.remove(at); } else { d[at] = line });
    }
}

/// Under a line that may be misread: what its doubtful words may be instead,
/// to tap, and that it is right.
#[component]
pub(super) fn Choices(line: Line) -> impl IntoView {
    view! {
        if move || line.doubts().is_some() {
            column(class = "choices") {
                for word in move || line.doubts().unwrap_or_default().into_iter().enumerate(), key = |w: &(usize, Choice)| w.clone() {
                    WordChoices(line = line, n = word.0, word = word.1)
                }
                Tap(class = "chip right", on:click = move |_| line.settle(None)) { Icon(d = icons::CHECK, size = 18) text {"It's right"} }
            }
        }
    }
}

#[component]
fn WordChoices(line: Line, n: usize, word: Choice) -> impl IntoView {
    let others = RwSignal::new_local(word.others);
    view! {
        row(class = "chips wrap") {
            text(class = "doubted") {{format!("{}?", word.word)}}
            for other in move || others.get(), key = |o: &String| o.clone() { OtherWord(line = line, n = n, word = other) }
        }
    }
}

#[component]
fn OtherWord(line: Line, n: usize, word: String) -> impl IntoView {
    let key = RwSignal::new_local(word.clone());
    view! { Tap(class = "chip", on:click = move |_| line.settle(Some((n, &key.get_untracked())))) { text {{word}} } }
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
    let line = Line::Row(e, false, id);
    let measure = move |_: &mut EventCx<'_, events::Click>| {
        list.update(|d| d.part_amount(id));
        e.measuring.set(Some(id));
        e.measure_open.set(true);
    };
    view! {
        column(class = "ingredient-of", class:odd = move || line.doubts().is_some()) {
            row(class = "ingredient") {
                Tap(class = "amount", class:none = move || amount().is_empty(), label = "How much", on:click = measure) {
                    text {{move || Some(amount()).filter(|a| !a.is_empty()).unwrap_or_else(|| "How much?".into())}}
                }
                Textarea(value = Binding::controlled(text, move |t: String| e.typed(false, id, &t)), label = "Ingredient", placeholder = "flour", node_ref = field, class = "input grow", on:key_down = move |ev| e.enter(false, id, ev))
                Round(icon = icons::X, size = 18, class = "bare-round", label = "Remove this ingredient", on:click = move |_| list.update(|d| d.remove(id)))
            }
            Choices(line = line)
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
    let line = Line::Row(e, true, id);
    let stuck = move |up| Signal::derive_local(move || !list.with(|d| d.can_move(id, up)));
    view! {
        column(class = "card stepcard", class:odd = move || line.doubts().is_some()) {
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
            Choices(line = line)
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
pub(super) fn Rows(e: Editor, steps: bool) -> impl IntoView {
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
pub(super) fn MissingPart(e: Editor, steps: bool, part: String) -> impl IntoView {
    let key = RwSignal::new_local(part.clone());
    view! {
        Tap(class = "chip", on:click = move |_| e.add(steps, |d| d.add_part(&key.get_untracked()))) { text {{format!("+ {part}")}} }
    }
}
