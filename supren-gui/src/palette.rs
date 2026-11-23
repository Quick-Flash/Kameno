/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Ctrl K: every page, action and setting in one searchable list.

use zgui::prelude::*;
use zgui::reactive::LocalStorage;
use zgui_ui::prelude::*;

use crate::jobs::{Jobs, Spec};
use crate::pages::BuildOptions;
use crate::settings::{Entry, Settings};
use crate::state::{AppState, Page};

/// The repository checks the palette offers.
const CHECKS: [(&str, &str); 7] = [
    ("Run format", "fmt"),
    ("Run clippy", "clippy"),
    ("Run tests", "test"),
    ("Run no-panic check", "no-panic"),
    ("Run unused-deps check", "unused-deps"),
    ("Run license check", "check-licenses"),
    ("Run pre-commit (all checks)", "pre-commit"),
];

#[component]
pub fn Palette(open: RwSignal<bool, LocalStorage>) -> impl IntoView {
    let app = expect_context::<AppState>();
    let jobs = expect_context::<Jobs>();
    let options = expect_context::<BuildOptions>();
    let settings = expect_context::<Settings>();
    let toasts = StoredValue::new_local(use_toaster());

    let close = move || open.set(false);
    let go = move |page: Page| {
        app.page.set(page);
        close();
    };
    let start = move |spec: Spec| {
        if let Err(error) = jobs.start(spec)
            && let Some(toasts) = toasts.get_value()
        {
            toasts.push(
                Toast::new("Cannot start the job")
                    .description(error)
                    .kind(ToastKind::Error),
            );
        }
        app.page.set(Page::Build);
        close();
    };
    let entries = Memo::new(move |_| {
        settings.data.with(|d| {
            d.entries
                .iter()
                .filter(|e| d.groups.get(&e.group).is_some_and(|g| !g.starts_with('_')))
                .cloned()
                .collect::<Vec<_>>()
        })
    });

    view! {
        CommandDialog(open = open, title = "Search actions") {
            Command {
                CommandInput(placeholder = "Search pages, actions and settings", label = "Search")
                CommandList {
                    CommandGroup(label = "Pages") {
                        for page in move || Page::ALL.to_vec(), key = |p: &Page| *p {
                            CommandItem(
                                value = format!("page.{}", page.title()),
                                text = format!("Go to {}", page.title()),
                                on_select = UnsyncCallback::new(move |()| go(page))
                            ) {
                                {format!("Go to {}", page.title())}
                            }
                        }
                    }
                    CommandSeparator()
                    CommandGroup(label = "Firmware") {
                        CommandItem(
                            value = "build.firmware",
                            text = "Build firmware with the current options",
                            on_select = UnsyncCallback::new(move |()| start(options.spec()))
                        ) {
                            {move || options.spec().title}
                        }
                        CommandItem(
                            value = "build.flash-last",
                            text = "Flash last build",
                            on_select = UnsyncCallback::new(move |()| start(Spec::flash_last()))
                        ) {"Flash last build"}
                        CommandItem(
                            value = "device.bootsel",
                            text = "Reboot the radio to BOOTSEL",
                            on_select = UnsyncCallback::new(move |()| {
                                app.device().reboot_to_bootsel();
                                close();
                            })
                        ) {"Reboot the radio to BOOTSEL"}
                    }
                    CommandGroup(label = "Checks") {
                        for check in move || CHECKS.to_vec(), key = |c: &(&str, &str)| c.1 {
                            CommandItem(
                                value = format!("check.{}", check.1),
                                text = check.0.to_string(),
                                on_select = UnsyncCallback::new(move |()| start(Spec::task(check.0.trim_start_matches("Run "), check.1)))
                            ) {
                                {check.0}
                                CommandShortcut {{format!("xtask {}", check.1)}}
                            }
                        }
                    }
                    CommandGroup(label = "Radio") {
                        CommandItem(
                            value = "settings.reload",
                            text = "Read settings from the radio again",
                            on_select = UnsyncCallback::new(move |()| {
                                settings.reload(app.device());
                                go(Page::Settings);
                            })
                        ) {"Read settings from the radio again"}
                        CommandItem(
                            value = "logs.clear",
                            text = "Clear the log",
                            on_select = UnsyncCallback::new(move |()| {
                                app.logs.set(Vec::new());
                                close();
                            })
                        ) {"Clear the log"}
                    }
                    CommandGroup(label = "Settings") {
                        for entry in move || entries.get(), key = |e: &Entry| e.id {
                            SettingItem(entry = entry, open = open)
                        }
                    }
                    CommandEmpty {"Nothing matches."}
                }
            }
        }
    }
}

/// One setting in the palette; choosing it opens Settings filtered to it.
#[component]
fn SettingItem(entry: Entry, open: RwSignal<bool, LocalStorage>) -> impl IntoView {
    let app = expect_context::<AppState>();
    let settings = expect_context::<Settings>();
    let label = StoredValue::new(entry.label());
    let name = StoredValue::new(entry.name.clone());
    view! {
        CommandItem(
            value = format!("setting.{}", entry.id),
            text = format!("Setting: {}", entry.label()),
            on_select = UnsyncCallback::new(move |()| {
                settings.query.set(label.get_value());
                app.page.set(Page::Settings);
                open.set(false);
            })
        ) {
            {label.get_value()}
            CommandShortcut {{name.get_value()}}
        }
    }
}
