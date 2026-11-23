/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Supren desktop app: device dashboard, settings, files, logs and builds.
//!
//! A library so the `snapshot` example can render the same view offscreen.

mod audio;
pub mod device;
mod files;
mod icons;
mod jobs;
mod pages;
mod palette;
mod settings;
mod shell;
mod state;
mod theme;
mod work;

use std::path::PathBuf;

use zgui::prelude::*;
use zgui_ui::prelude::*;
use zgui_ui_tokens::prelude::*;

use crate::shell::ShellProps;
use crate::state::AppState;
pub use crate::state::Page;

/// The Supren repository root (this crate's parent directory).
pub fn project_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(PathBuf::from)
        .unwrap_or_default()
}

#[component]
fn App(page: Page, start: Start, run: Option<&'static str>) -> impl IntoView {
    let state = AppState::new(start);
    state.page.set(page);
    provide_context(state);
    let jobs = jobs::Jobs::new();
    provide_context(jobs);
    if let Some(command) = run {
        let _ = jobs.start(jobs::Spec::task(command, command));
    }
    provide_context(pages::BuildOptions::new());
    provide_context(settings::Settings::new());
    provide_context(pages::FilesState::new());
    view! {
        ThemeProvider(dark = theme::components(), scheme = ColorScheme::Dark) {
            Toaster {
                Shell()
            }
        }
    }
}

/// Window size the app opens at.
pub const WIDTH: f32 = 1440.0;
pub const HEIGHT: f32 = 900.0;

/// The app-wide style sheet.
pub const SHEET: &str = theme::SHEET;

/// Starts the service that feeds the app. The app passes its event sink.
pub type Start = fn(Box<dyn Fn(device::Event) + Send>) -> device::Device;

/// Opens the app window and runs until it closes.
pub fn run() -> Result<(), zgui::Error> {
    zgui::app()
        .with_application_id("dev.supren.Gui")
        .with_title("Supren")
        .with_size(WIDTH, HEIGHT)
        .with_stylesheet(SHEET)
        .run(|| root_with(Page::Dashboard, device::Device::spawn, None))
}

/// The whole window, fed by `start` (the snapshot tool passes sample data),
/// optionally starting the `cargo xtask` command `run` once it opens.
pub fn root_with(page: Page, start: Start, run: Option<&'static str>) -> impl IntoView {
    view! { App(page = page, start = start, run = run) }
}
