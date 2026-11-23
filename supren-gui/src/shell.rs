/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The window chrome: sidebar, device card and page header.

use zgui::prelude::*;
use zgui::view::Dynamic;
use zgui_ui::prelude::*;

use crate::device::Status;
use crate::icons;
use crate::pages;
use crate::palette::PaletteProps;
use crate::state::{AppState, Page};

#[component]
pub fn Shell() -> impl IntoView {
    let state = expect_context::<AppState>();
    let page = state.page;
    let jobs = expect_context::<crate::jobs::Jobs>();
    let palette = RwSignal::new_local(false);
    // Keys reach the shell's listener even when nothing has focus.
    let shell = NodeRef::new();
    let shortcuts =
        zgui::reactive::RenderEffect::new(move |previous: Option<Option<WindowShortcut>>| {
            drop(previous);
            shell.get();
            shell.window_shortcut()
        });
    on_cleanup_local(move || drop(shortcuts));

    // On every connect: finish a waiting flash stage and read the settings,
    // which a new firmware may have changed.
    let settings = expect_context::<crate::settings::Settings>();
    let reconnect = zgui::reactive::RenderEffect::new(move |_| {
        if matches!(state.status.get(), Status::Connected { .. }) {
            jobs.radio_connected();
            settings.reload(state.device());
        }
    });
    on_cleanup_local(move || drop(reconnect));

    // While files are dragged over the window, `.app` matches `:state(drag-over)`:
    // the style sheet shows the overlay. The count is only for its wording.
    let dragged = RwSignal::new(0_usize);
    provide_context(Dragged(dragged));

    // Files dropped on any page upload into the folder the Files page shows.
    let files = expect_context::<pages::FilesState>();
    let toasts = StoredValue::new_local(zgui_ui::prelude::use_toaster());
    let dropped = move |paths: Vec<std::path::PathBuf>| {
        if matches!(state.status.get_untracked(), Status::Connected { .. }) {
            page.set(Page::Files);
            files.upload(state, paths);
        } else if let Some(toasts) = toasts.get_value() {
            toasts.push(Toast::new("Connect the radio to upload files").kind(ToastKind::Warning));
        }
    };

    view! {
        row(
            class = "app",
            node_ref = shell,
            on:drop = move |ev| dropped(ev.paths.clone()),
            on:drag_enter = move |ev| dragged.set(ev.paths.len()),
            on:key_down = move |ev| {
                if focus_is_text_entry() || ev.modifiers.alt() {
                    return;
                }
                if ev.modifiers.primary()
                    && matches!(&ev.key, Key::Character(c) if c.eq_ignore_ascii_case("k"))
                {
                    ev.prevent_default();
                    palette.set(true);
                    return;
                }
                if ev.modifiers.primary() {
                    return;
                }
                if let Key::Character(c) = &ev.key
                    && let Some(index) = c.parse::<usize>().ok().and_then(|n| n.checked_sub(1))
                    && let Some(next) = Page::ALL.get(index)
                {
                    page.set(*next);
                }
            }
        ) {
            Sidebar()
            column(class = "main") {
                row(class = "top") {
                    text(class = "top__title") {{move || page.get().title()}}
                    {Dynamic::new(move || pages::header_badge(page.get()))}
                    spacer()
                    control(
                        class = "search",
                        a11y:role = Role::Button,
                        a11y:label = "Search actions",
                        on:click = move |_| palette.set(true)
                    ) {
                        vector(class = "search__icon", prop:svg = icons::SEARCH)
                        text {"Search actions"}
                        spacer()
                        text(class = "kbd") {"Ctrl K"}
                    }
                }
                column(class = "page") {
                    {Dynamic::new(move || pages::view(page.get()))}
                }
                DropOverlay()
            }
            Palette(open = palette)
        }
    }
}

/// How many files the drag over the window carries.
#[derive(Clone, Copy)]
struct Dragged(RwSignal<usize>);

/// Shown by the style sheet while files are dragged over the window.
#[component]
fn DropOverlay() -> impl IntoView {
    let state = expect_context::<AppState>();
    let files = expect_context::<pages::FilesState>();
    let Dragged(count) = expect_context::<Dragged>();
    let title = move || {
        let what = match count.get() {
            1 => "1 file".to_string(),
            n => format!("{n} files"),
        };
        if matches!(state.status.get(), Status::Connected { .. }) {
            format!("Drop {what} to upload to SD:/{}", files.dir.get())
        } else {
            "Connect the radio to upload files".to_string()
        }
    };
    view! {
        column(class = "drop-overlay") {
            column(class = "drop-overlay__box") {
                vector(class = "drop-overlay__icon", prop:svg = icons::UPLOAD)
                text(class = "drop-overlay__title") {{title}}
                text(class = "muted") {"MP3 files convert to 44.1 kHz WAV. Uploads queue, so you can keep dropping."}
            }
        }
    }
}

#[component]
fn Sidebar() -> impl IntoView {
    view! {
        column(class = "side", a11y:role = Role::Navigation, a11y:label = "Main") {
            row(class = "brand") {
                vector(class = "brand__mark", prop:svg = icons::RADIO)
                text {"Supren"}
            }
            for entry in move || Page::ALL.into_iter().enumerate().collect::<Vec<_>>(),
                key = |entry: &(usize, Page)| entry.1
            {
                NavItem(index = entry.0, item = entry.1)
            }
            DeviceCard()
        }
    }
}

#[component]
fn NavItem(index: usize, item: Page) -> impl IntoView {
    let page = expect_context::<AppState>().page;
    view! {
        control(
            class = "nav",
            class:nav-on = move || page.get() == item,
            a11y:role = Role::Tab,
            a11y:selected = move || page.get() == item,
            on:click = move |_| page.set(item)
        ) {
            vector(class = "nav__icon", prop:svg = icons::page(item))
            text {{item.title()}}
            spacer()
            text(class = "kbd") {{(index + 1).to_string()}}
        }
    }
}

#[component]
fn DeviceCard() -> impl IntoView {
    let state = expect_context::<AppState>();
    let status = state.status;

    let title = move || match status.get() {
        Status::Connected { .. } => "Connected",
        Status::Bootsel => "BOOTSEL",
        Status::Connecting(_) => "Connecting…",
        Status::Error { .. } => "Cannot connect",
        Status::NotFound => "No radio",
    };
    let detail = move || match status.get() {
        Status::Connected { port, .. } | Status::Connecting(port) => port,
        Status::Bootsel => "Ready for a UF2".into(),
        Status::Error { message, .. } => message,
        Status::NotFound => "Plug the radio in over USB".into(),
    };
    let version = move || match status.get() {
        Status::Connected { info, .. } => Some(format!(
            "fw {}.{}.{}",
            info.fw_version >> 16,
            (info.fw_version >> 8) & 0xff,
            info.fw_version & 0xff,
        )),
        _ => None,
    };

    view! {
        column(class = "dev", a11y:role = Role::Status) {
            row(class = "dev__state") {
                box(
                    class = "dot",
                    class:dot-green = move || matches!(status.get(), Status::Connected { .. }),
                    class:dot-amber = move || matches!(status.get(), Status::Bootsel | Status::Connecting(_)),
                    class:dot-red = move || matches!(status.get(), Status::Error { .. })
                )
                text {{title}}
            }
            text(class = "dev__detail") {{detail}}
            if move || version().is_some() {
                text(class = "dev__port") {{move || version().unwrap_or_default()}}
            }
            if move || matches!(status.get(), Status::Connected { .. }) {
                row(class = "dev__actions") {
                    Button(
                        variant = ButtonVariant::Outline,
                        size = ButtonSize::Sm,
                        on:click = move |_| state.device().reboot_to_bootsel()
                    ) {"BOOTSEL"}
                }
            }
        }
    }
}
