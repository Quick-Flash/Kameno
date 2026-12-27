/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! What every screen is made of: icons, buttons, headers, chips, and the
//! two questions the app asks over a screen (delete this? what name?).

use std::rc::Rc;

use zgui::prelude::*;
use zgui::vocab::PropValue;
use zgui_ui::overlay::SurfaceElevation;
use zgui_ui::prelude::*;

use super::{Over, State, icons, settings::FrameChoicesProps};

/// One of [`icons`], `size` px square.
#[component]
pub fn Icon(#[prop(into)] d: Signal<&'static str, LocalStorage>, #[prop(default = 24)] size: u32) -> impl IntoView {
    view! {
        vector(
            class = "icon",
            prop:svg = move || PropValue::from(d.get()),
            style:width = move || Some(format!("{size}px")),
            style:height = move || Some(format!("{size}px"))
        )
    }
}

/// Anything pressed. `label` names it where its content does not.
#[component]
pub fn Tap(
    #[prop(into, optional)] label: Option<String>,
    #[prop(into, default = Signal::stored_local(false))] disabled: Signal<bool, LocalStorage>,
    #[prop(into, optional)] class: Classes,
    #[prop(attrs)] attrs: Attrs,
    children: Children,
) -> impl IntoView {
    let mut semantics = A11yBinding::new(Role::Button).disabled(move || disabled.get());
    if let Some(label) = label {
        semantics = semantics.label(label);
    }
    let own = Attrs::new().state(zgui::vocab::UiState::DISABLED, move || disabled.get()).a11y_from(semantics);
    view! {
        control(class = "tap", tabindex = Focus::Sequential, {..own}, {..attrs}, class = class) {
            {children.into_view_once()}
        }
    }
}

/// A round button holding an icon.
#[component]
pub fn Round(
    #[prop(into)] icon: Signal<&'static str, LocalStorage>,
    label: &'static str,
    #[prop(default = 24)] size: u32,
    #[prop(into, default = Signal::stored_local(false))] disabled: Signal<bool, LocalStorage>,
    #[prop(into, optional)] class: Classes,
    #[prop(attrs)] attrs: Attrs,
) -> impl IntoView {
    view! {
        Tap(label = label, disabled = disabled, {..attrs}, class = "round", class = class) { Icon(d = icon, size = size) }
    }
}

/// An icon on a soft patch of colour (`blue`, `green`, `mint`, `red`, `amber`).
#[component]
pub fn Tint(icon: &'static str, colour: &'static str) -> impl IntoView {
    view! { box(class = "tint", class = colour) { Icon(d = icon, size = 26) } }
}

/// A row in a sheet: what it does and a line about it.
#[component]
pub fn OptionRow(icon: &'static str, colour: &'static str, title: &'static str, #[prop(into)] text: String, #[prop(attrs)] attrs: Attrs) -> impl IntoView {
    view! {
        Tap(class = "option", {..attrs}) {
            Tint(icon = icon, colour = colour)
            column(class = "grow") {
                text(class = "strong") {{title}}
                text(class = "dim") {{text}}
            }
            Icon(d = icons::NEXT, size = 20)
        }
    }
}

/// One of several choices, `on` or not.
#[component]
pub fn Chip(#[prop(into)] name: String, #[prop(into)] on: Signal<bool, LocalStorage>, #[prop(attrs)] attrs: Attrs) -> impl IntoView {
    view! {
        Tap(class = "chip", class:on = move || on.get(), {..attrs}) { text {{name}} }
    }
}

/// A question over everything: delete `title`?
#[derive(Clone)]
pub struct Ask {
    pub title: String,
    pub text: String,
    pub yes: Rc<dyn Fn()>,
}

/// Ask before deleting.
pub fn ask(s: State, title: String, text: impl Into<String>, yes: impl Fn() + 'static) {
    s.ask.set(Some(Ask { title, text: text.into(), yes: Rc::new(yes) }));
    s.asking.set(true);
}

/// "Delete this?", the one way anything is deleted.
#[component]
pub fn DeleteDialog() -> impl IntoView {
    let s = State::current();
    over_sheets();
    let field = move |part: fn(&Ask) -> &String| s.ask.with(|a| a.as_ref().map(|a| part(a).clone()).unwrap_or_default());
    let yes = move |_: &mut EventCx<'_, events::Click>| {
        let asked = s.ask.get_untracked();
        s.asking.set(false);
        if let Some(asked) = asked {
            (asked.yes)();
        }
    };
    view! {
        AlertDialog(open = s.asking) {
            AlertDialogContent(class = "dialog") {
                Tint(icon = icons::TRASH, colour = "red")
                AlertDialogTitle {{move || field(|a| &a.title)}}
                AlertDialogDescription {{move || field(|a| &a.text)}}
                Tap(class = "delete", on:click = yes) { text {"Delete"} }
                Tap(class = "quiet", on:click = move |_| s.asking.set(false)) { text {"Keep"} }
            }
        }
    }
}

/// Put this scope's dialog above a sheet that asks for it.
fn over_sheets() {
    SurfaceElevation::raise(OverlayLayer::Modal).publish();
}

/// A name to be typed.
#[derive(Clone)]
pub struct Naming {
    pub title: &'static str,
    pub example: &'static str,
    pub done: Rc<dyn Fn(String)>,
}

/// Ask for a name; `done` gets it once it is not empty.
pub fn name(s: State, title: &'static str, example: &'static str, done: impl Fn(String) + 'static) {
    s.typed.set(String::new());
    s.naming.set(Some(Naming { title, example, done: Rc::new(done) }));
    s.naming_open.set(true);
}

#[component]
pub fn NameDialog() -> impl IntoView {
    let s = State::current();
    over_sheets();
    let create = move |_: &mut EventCx<'_, events::Click>| {
        let typed = s.typed.get_untracked().trim().to_string();
        let asked = s.naming.get_untracked();
        if let (Some(asked), false) = (asked, typed.is_empty()) {
            s.naming_open.set(false);
            (asked.done)(typed);
        }
    };
    let example = move || s.naming.with(|n| n.as_ref().map_or("", |n| n.example));
    view! {
        Dialog(open = s.naming_open) {
            DialogContent(class = "dialog", dismiss_control = false) {
                DialogTitle {{move || s.naming.with(|n| n.as_ref().map_or("", |n| n.title))}}
                Input(value = s.typed, label = "Name", placeholder = example(), class = "input")
                Tap(class = "main", on:click = create) { text {"Create"} }
                Tap(class = "quiet", on:click = move |_| s.naming_open.set(false)) { text {"Cancel"} }
            }
        }
    }
}

/// What the app is doing or did last, with how far it is, above the
/// screen's foot. A tap puts it away.
#[component]
pub fn StatusBar() -> impl IntoView {
    let s = State::current();
    view! {
        if move || !s.status.with(String::is_empty) || s.progress.get().is_some() {
            Tap(class = "status", on:click = move |_| s.status.set(String::new())) {
                text {{move || s.status.get()}}
                if move || s.progress.get().is_some() {
                    Progress(value = Signal::derive_local(move || s.progress.get().map(|v| v * 100.0)), max = 100.0, label = "Progress")
                }
            }
        }
    }
}

/// What a screen shows while there is no frame.
#[component]
pub fn NoFrame(text: &'static str) -> impl IntoView {
    let s = State::current();
    view! {
        if move || s.over.get() == Over::Nothing && s.found.with(|ips| !ips.is_empty()) {
            FrameChoices()
        } else {
            column(class = "empty") {
                Tint(icon = icons::WIFI, colour = "mint")
                text(class = "hint") {{text}}
                Tap(class = "main short", on:click = move |_| s.set_up()) { text {"Find my frame"} }
            }
        }
    }
}

/// A search field in a header, with a button that closes it.
#[component]
pub fn SearchField(search: RwSignal<Option<String>, LocalStorage>) -> impl IntoView {
    let typed = Signal::derive_local(move || search.get().unwrap_or_default());
    view! {
        row(class = "row") {
            Input(value = Binding::controlled(typed, move |t| search.set(Some(t))), label = "Search", placeholder = "Search", class = "input grow")
            Round(icon = icons::X, label = "Stop searching", on:click = move |_| search.set(None))
        }
    }
}

/// Whether `name` is looked for.
pub fn found(search: RwSignal<Option<String>, LocalStorage>, name: &str) -> bool {
    search.with(|q| q.as_ref().is_none_or(|q| name.to_lowercase().contains(&q.trim().to_lowercase())))
}
