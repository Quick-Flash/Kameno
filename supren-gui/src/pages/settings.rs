/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Every setting the radio reports, with a typed control and unsaved-change tracking.

use supren_protocol::messages::CalibrationTarget;
use zgui::prelude::*;
use zgui::reactive::RenderEffect;
use zgui::view::{AnyView, Dynamic};
use zgui_ui::prelude::*;

use crate::device::Status;
use crate::settings::{Entry, Key, Kind, Load, Loaded, Settings, calibrate};
use crate::state::AppState;
use crate::work::off_thread;

/// `global_settings` → `Global settings`, `Mode2` → `Mode 2`, `Mhz275` → `275 MHz`.
fn humanize(name: &str) -> String {
    let name = name.trim_start_matches('_');
    if let Some(mhz) = name.strip_prefix("Mhz") {
        return format!("{mhz} MHz");
    }
    let mut words = String::new();
    let mut previous: Option<char> = None;
    for c in name.chars() {
        match c {
            '_' => words.push(' '),
            c if c.is_ascii_digit() && previous.is_some_and(|p| p.is_ascii_alphabetic()) => {
                words.push(' ');
                words.push(c);
            }
            c => words.push(c),
        }
        previous = Some(c);
    }
    if let Some(first) = words.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    words
}

/// Groups shown on the page, in id order.
fn visible_groups(data: &Loaded) -> Vec<(u8, String)> {
    data.groups
        .iter()
        .filter(|(_, name)| !name.starts_with('_'))
        .map(|(id, name)| (*id, humanize(name)))
        .collect()
}

/// A profile's display name: its index plus its `name` setting.
fn profile_name(data: &Loaded, group: u8, index: u8) -> String {
    let name = data
        .entries
        .iter()
        .find(|e| e.group == group && e.name.ends_with("name") && e.kind() == Kind::Text)
        .and_then(|e| data.values.get(&(Some(index), e.id)).map(|v| e.format(v)))
        .filter(|n| !n.is_empty());
    match name {
        Some(name) => format!("{} · {name}", index + 1),
        None => format!("Profile {}", index + 1),
    }
}

#[component]
pub fn SettingsPage() -> impl IntoView {
    let app = expect_context::<AppState>();
    let settings = expect_context::<Settings>();

    view! {
        column(class = "page") {
            {Dynamic::new(move || {
                let connected = matches!(app.status.get(), Status::Connected { .. });
                match (connected, settings.load.get()) {
                    (_, Load::Ready) => AnyView::new(view! { Editor() }),
                    (false, _) => AnyView::new(view! {
                        column(class = "empty") {
                            text(class = "empty__title") {"Connect the radio to edit its settings"}
                            text {"Settings are read from the radio over USB."}
                        }
                    }),
                    (true, Load::Failed(message)) => AnyView::new(view! {
                        column(class = "empty") {
                            text(class = "empty__title") {"Cannot read the settings"}
                            text {{message}}
                            Button(on:click = move |_| settings.reload(app.device())) {"Try again"}
                        }
                    }),
                    (true, _) => AnyView::new(view! {
                        column(class = "empty") {
                            Spinner(label = "Reading settings")
                            text {"Reading settings from the radio…"}
                        }
                    }),
                }
            })}
        }
    }
}

#[component]
fn Editor() -> impl IntoView {
    let app = expect_context::<AppState>();
    let settings = expect_context::<Settings>();
    let filter = RwSignal::new_local(String::new());
    let toasts = use_toaster();
    // The command palette hands a setting's name over to filter on.
    let handover = RenderEffect::new(move |_| {
        let query = settings.query.get();
        if !query.is_empty() {
            filter.set(query);
            settings.query.set(String::new());
        }
    });
    on_cleanup_local(move || drop(handover));

    let groups = Memo::new(move |_| settings.data.with(visible_groups));
    // One anchor per group card, so the list on the left can scroll to it.
    let anchors = StoredValue::new_local(std::collections::HashMap::<u8, NodeRef>::new());
    let anchor = move |group: u8| {
        anchors
            .with_value(|a| a.get(&group).copied())
            .unwrap_or_else(|| {
                let node = NodeRef::new();
                anchors.update_value(|a| {
                    a.insert(group, node);
                });
                node
            })
    };
    let changes = move || settings.draft.with(|d| d.len());
    let changed_names = move || {
        let keys: Vec<Key> = settings.draft.with(|d| d.keys().copied().collect());
        settings.data.with(|data| {
            let mut names: Vec<String> = keys
                .iter()
                .filter_map(|(_, id)| data.entries.iter().find(|e| e.id == *id))
                .map(Entry::label)
                .collect();
            names.sort();
            names.dedup();
            names.join(", ")
        })
    };
    view! {
        scroll(class = "page") {
            row(class = "content settings") {
                column(class = "settings__side") {
                    text(class = "caption") {"FILTER"}
                    Input(value = filter, placeholder = "Find a setting", label = "Find a setting")
                    column(class = "settings__groups") {
                        for group in move || groups.get(), key = |g: &(u8, String)| g.0 {
                            GroupLink(group = group.0, label = group.1.clone(), anchor = anchor(group.0))
                        }
                    }
                    ProfilePicker()
                }
                column(class = "settings__main") {
                    for group in move || groups.get(), key = |g: &(u8, String)| g.0 {
                        GroupCard(group = group.0, label = group.1.clone(), filter = filter, anchor = anchor(group.0))
                    }
                    Calibration()
                }
            }
        }
        if move || changes() > 0 {
            row(class = "savebar") {
                box(class = "dot dot-blue")
                text(style:font-weight = "600") {{move || match changes() {
                    1 => "1 unsaved change".to_string(),
                    n => format!("{n} unsaved changes"),
                }}}
                text(class = "muted small") {{changed_names}}
                spacer()
                Button(
                    variant = ButtonVariant::Outline,
                    disabled = Signal::derive_local(move || settings.busy.get()),
                    on:click = move |_| settings.draft.update(|d| d.clear())
                ) {"Revert"}
                Button(
                    disabled = Signal::derive_local(move || settings.busy.get()),
                    on:click = move |_| apply(app, settings, toasts)
                ) {{move || if settings.busy.get() { "Saving…" } else { "Apply to radio" }}}
            }
        }
    }
}

fn apply(app: AppState, settings: Settings, toasts: Option<zgui_ui::toast::ToastQueue>) {
    settings.apply(app.device(), move |errors| {
        if let Some(toasts) = toasts {
            if errors.is_empty() {
                toasts.push(Toast::new("Settings saved").kind(ToastKind::Success));
            } else {
                toasts.push(
                    Toast::new("Some settings were not saved")
                        .description(errors.join("\n"))
                        .kind(ToastKind::Error),
                );
            }
        }
    });
}

#[component]
fn GroupLink(group: u8, label: String, anchor: NodeRef) -> impl IntoView {
    let settings = expect_context::<Settings>();
    let count = move || {
        settings
            .data
            .with(|d| d.entries.iter().filter(|e| e.group == group).count())
    };
    view! {
        control(
            class = "list-row",
            a11y:role = Role::Link,
            on:click = move |_| anchor.scroll_to(ScrollTarget::IntoViewStart, ScrollBehavior::Smooth)
        ) {
            text(style:font-weight = "500") {{label}}
            spacer()
            text(class = "muted small") {{move || count().to_string()}}
        }
    }
}

#[component]
fn ProfilePicker() -> impl IntoView {
    let app = expect_context::<AppState>();
    let settings = expect_context::<Settings>();
    let instanced = Memo::new(move |_| {
        settings
            .data
            .with(|d| d.instanced.iter().next().map(|(g, n)| (*g, *n)))
    });
    let chosen = RwSignal::new_local(settings.profile.get_untracked().to_string());
    let follow = RenderEffect::new(move |_| {
        if let Ok(index) = chosen.get().parse::<u8>() {
            settings.profile.set(index);
        }
    });
    on_cleanup_local(move || drop(follow));
    let options = move || {
        let Some((group, count)) = instanced.get() else {
            return Vec::new();
        };
        settings.data.with(|d| {
            (0..count)
                .map(|i| {
                    let label = profile_name(d, group, i);
                    view! { NativeSelectOption(value = i.to_string()) {{label}} }.into_view()
                })
                .collect::<Vec<_>>()
        })
    };
    let active = move || settings.data.with(Loaded::active_profile);

    view! {
        if move || instanced.get().is_some() {
            column(class = "field", style:padding-top = "16px") {
                text(class = "caption") {"PROFILE"}
                NativeSelect(value = chosen) {{options}}
                if move || settings.profile.get() != active() {
                    Button(
                        variant = ButtonVariant::Outline,
                        size = ButtonSize::Sm,
                        on:click = move |_| settings.activate(app.device(), settings.profile.get_untracked())
                    ) {"Make this the active profile"}
                } else {
                    text(class = "muted small") {"This is the active profile."}
                }
            }
        }
    }
}

#[component]
fn GroupCard(
    group: u8,
    label: String,
    filter: RwSignal<String, zgui::reactive::LocalStorage>,
    anchor: NodeRef,
) -> impl IntoView {
    let settings = expect_context::<Settings>();
    let instanced = move || settings.data.with(|d| d.instanced.contains_key(&group));
    let entries = Memo::new(move |_| {
        let query = filter.get().to_lowercase();
        settings.data.with(|d| {
            d.entries
                .iter()
                .filter(|e| e.group == group)
                .filter(|e| {
                    query.is_empty()
                        || e.label().to_lowercase().contains(&query)
                        || e.name.contains(&query)
                })
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    let title = {
        let label = label.clone();
        move || {
            if instanced() {
                settings
                    .data
                    .with(|d| profile_name(d, group, settings.profile.get()))
            } else {
                label.clone()
            }
        }
    };
    let note = move || {
        if !instanced() {
            "shared by all profiles".to_string()
        } else if settings.profile.get() == settings.data.with(Loaded::active_profile) {
            "active profile".to_string()
        } else {
            "not the active profile".to_string()
        }
    };

    view! {
        if move || !entries.with(Vec::is_empty) {
            column(class = "card group", node_ref = anchor) {
                row(class = "group__head") {
                    text(class = "card__title") {{title.clone()}}
                    spacer()
                    text(class = "muted small") {{note}}
                }
                for entry in move || entries.get(), key = |e: &Entry| e.id {
                    SettingRow(entry = entry, instanced = instanced())
                }
            }
        }
    }
}

#[component]
fn SettingRow(entry: Entry, instanced: bool) -> impl IntoView {
    let settings = expect_context::<Settings>();
    let id = entry.id;
    let key = move || (instanced.then(|| settings.profile.get()), id);
    let dirty = move || settings.draft.with(|d| d.contains_key(&key()));
    let change = {
        let entry = entry.clone();
        Memo::new(move |_| {
            let k = key();
            let before = settings.data.with(|d| d.values.get(&k).cloned())?;
            let after = settings.draft.with(|d| d.get(&k).cloned())?;
            Some(format!(
                "{} → {}",
                entry.format(&before),
                entry.format(&after)
            ))
        })
    };
    let label = entry.label();
    let hint = entry.hint();
    let has_hint = hint.is_some();
    let control = control_for(entry, Signal::derive(key));

    view! {
        row(class = "setting", class:setting-dirty = dirty) {
            column(class = "setting__name") {
                row(style:gap = "8px", style:align-items = "center") {
                    text(style:font-weight = "500") {{label}}
                    if move || change.with(Option::is_some) {
                        row(class = "pill pill-blue") { text {{move || change.get().unwrap_or_default()}} }
                    }
                }
                if move || has_hint {
                    text(class = "muted small") {{hint.clone().unwrap_or_default()}}
                }
            }
            row(class = "setting__control") {{control}}
        }
    }
}

/// The control for one setting, writing edits into the draft.
fn control_for(entry: Entry, key: Signal<Key>) -> AnyView {
    let settings = expect_context::<Settings>();
    let current = {
        let entry = entry.clone();
        move || {
            settings
                .value(key.get())
                .map(|v| entry.format(&v))
                .unwrap_or_default()
        }
    };
    if entry.readonly() {
        return AnyView::new(view! { text(class = "mono muted") {{current}} });
    }
    match entry.kind() {
        Kind::Bool => {
            let checked = Binding::controlled(
                Signal::derive_local(move || {
                    settings
                        .value(key.get())
                        .is_some_and(|v| v.first() != Some(&0))
                }),
                move |on: bool| settings.edit(key.get_untracked(), vec![u8::from(on)]),
            );
            AnyView::new(view! { Switch(checked = checked, a11y:label = entry.label()) })
        }
        Kind::Enum if entry.variants.len() <= 4 => {
            let variants = entry.variants.clone();
            AnyView::new(view! {
                row(class = "seg seg-auto", a11y:role = Role::RadioGroup) {
                    for variant in move || variants.clone(), key = |v: &(u8, String)| v.0 {
                        control(
                            class = "seg__item",
                            class:seg-on = move || settings.value(key.get()).and_then(|v| v.first().copied()) == Some(variant.0),
                            a11y:role = Role::RadioButton,
                            on:click = move |_| settings.edit(key.get_untracked(), vec![variant.0])
                        ) {{humanize(&variant.1)}}
                    }
                }
            })
        }
        Kind::Enum => {
            let value = Binding::controlled(
                Signal::derive_local(move || {
                    settings
                        .value(key.get())
                        .and_then(|v| v.first().copied())
                        .unwrap_or(0)
                        .to_string()
                }),
                move |v: String| {
                    if let Ok(n) = v.parse::<u8>() {
                        settings.edit(key.get_untracked(), vec![n]);
                    }
                },
            );
            let variants = StoredValue::new(entry.variants.clone());
            let options = move || {
                variants
                    .get_value()
                    .iter()
                    .map(|(value, name)| {
                        let label = humanize(name);
                        view! { NativeSelectOption(value = value.to_string()) {{label}} }
                            .into_view()
                    })
                    .collect::<Vec<_>>()
            };
            AnyView::new(view! { NativeSelect(value = value) {{options}} })
        }
        Kind::Number {
            float: false,
            min: Some(min),
            max: Some(max),
        } if max - min <= 1000.0 => {
            let read = {
                let entry = entry.clone();
                move || {
                    settings
                        .value(key.get())
                        .and_then(|v| entry.number(&v))
                        .unwrap_or(min)
                }
            };
            let value = Binding::controlled(Signal::derive_local(read.clone()), {
                let entry = entry.clone();
                move |v: f64| {
                    if let Some(bytes) = entry.encode_number(v) {
                        settings.edit(key.get_untracked(), bytes);
                    }
                }
            });
            AnyView::new(view! {
                Slider(value = value, min = min, max = max, step = 1.0, label = entry.label())
                text(class = "mono setting__value") {{move || format!("{}", read())}}
            })
        }
        _ => {
            // Typed entry: the field keeps what the user types; valid text becomes the draft.
            let text = RwSignal::new_local(current());
            let invalid = RwSignal::new(false);
            let resync = {
                let entry = entry.clone();
                RenderEffect::new(move |_| {
                    let shown = current();
                    let typed = text.get_untracked();
                    if entry.parse(&typed).map(|b| entry.format(&b)) != Some(shown.clone()) {
                        text.set(shown);
                        invalid.set(false);
                    }
                })
            };
            on_cleanup_local(move || drop(resync));
            let on_change = UnsyncCallback::new(move |typed: String| match entry.parse(&typed) {
                Some(bytes) => {
                    invalid.set(false);
                    settings.edit(key.get_untracked(), bytes);
                }
                None => invalid.set(true),
            });
            AnyView::new(view! {
                box(style:width = "240px") {
                    Input(value = text, on_change = on_change, invalid = Signal::derive_local(move || invalid.get()))
                }
            })
        }
    }
}

#[component]
fn Calibration() -> impl IntoView {
    let app = expect_context::<AppState>();
    let toasts = use_toaster();
    let start = move |target: CalibrationTarget| {
        let device = app.device();
        off_thread(
            move || calibrate(&device, target),
            move |result| {
                if let Some(toasts) = toasts {
                    toasts.push(match result {
                        Ok(()) => Toast::new("Calibration started")
                            .description("Follow the prompts on the radio's screen."),
                        Err(e) => Toast::new("Cannot start calibration")
                            .description(e)
                            .kind(ToastKind::Error),
                    });
                }
            },
        );
    };
    let sticks = start;
    view! {
        row(class = "card calibration") {
            column(style:flex = "1 1 300px", style:gap = "4px") {
                text(class = "card__title") {"Calibration"}
                text(class = "muted") {"Runs on the radio. Follow the prompts on its screen."}
            }
            Button(variant = ButtonVariant::Outline, on:click = move |_| sticks(CalibrationTarget::Sticks)) {"Calibrate sticks"}
            Button(variant = ButtonVariant::Outline, on:click = move |_| start(CalibrationTarget::Buttons)) {"Calibrate buttons"}
        }
    }
}
