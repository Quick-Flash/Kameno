/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! One module per sidebar page.

mod build;
mod dashboard;
mod files;
mod logs;
mod memory;
mod settings;

use zgui::prelude::*;
use zgui::view::AnyView;

use crate::device::{Level, Status};
use crate::state::{AppState, Page};

use build::BuildProps;
pub use build::Options as BuildOptions;
use dashboard::DashboardProps;
use files::FilesProps;
pub use files::FilesState;
use logs::LogsProps;
use settings::SettingsPageProps;

/// The body of a page.
pub fn view(page: Page) -> AnyView {
    match page {
        Page::Dashboard => AnyView::new(view! { Dashboard() }),
        Page::Logs => AnyView::new(view! { Logs() }),
        Page::Build => AnyView::new(view! { Build() }),
        Page::Settings => AnyView::new(view! { SettingsPage() }),
        Page::Files => AnyView::new(view! { Files() }),
    }
}

/// What a page shows beside its title.
pub fn header_badge(page: Page) -> AnyView {
    let state = expect_context::<AppState>();
    match page {
        Page::Dashboard => AnyView::new(view! {
            if move || matches!(state.status.get(), Status::Connected { .. }) {
                row(class = "pill pill-green") {
                    box(class = "dot dot-green")
                    text {"Live · 2 Hz"}
                }
            } else {
                row(class = "pill pill-muted") {
                    text {"Offline"}
                }
            }
        }),
        Page::Logs => AnyView::new(view! {
            if move || matches!(state.status.get(), Status::Connected { .. }) {
                row(class = "pill pill-green") {
                    box(class = "dot dot-green")
                    text {"Streaming · defmt over USB"}
                }
            } else {
                row(class = "pill pill-muted") {
                    text {"Offline"}
                }
            }
        }),
        Page::Settings => {
            let settings = expect_context::<crate::settings::Settings>();
            AnyView::new(view! {
                if move || settings.load.get() == crate::settings::Load::Ready {
                    if move || settings.draft.with(|d| d.is_empty()) {
                        row(class = "pill pill-green") { text {"Synced with radio"} }
                    } else {
                        row(class = "pill pill-blue") { text {"Unsaved changes"} }
                    }
                }
            })
        }
        Page::Build => {
            let jobs = expect_context::<crate::jobs::Jobs>();
            AnyView::new(view! {
                if move || jobs.running() > 0 {
                    row(class = "pill pill-amber") {
                        text {{move || match jobs.running() {
                            1 => "1 job running".to_string(),
                            n => format!("{n} jobs running"),
                        }}}
                    }
                }
            })
        }
        Page::Files => AnyView::new(view! { row(class = "pill pill-muted") { text {"SD card"} } }),
    }
}

/// CSS class for a log level's colour.
pub fn level_class(level: Level) -> &'static str {
    match level {
        Level::Trace => "lvl-trace",
        Level::Debug => "lvl-debug",
        Level::Info => "lvl-info",
        Level::Warn => "lvl-warn",
        Level::Error => "lvl-error",
    }
}
