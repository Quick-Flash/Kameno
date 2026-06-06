/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::time::{Duration, Instant};

use gpui::ScrollHandle;
use supren_build::MemoryInfo;

// ── Task tab ─────────────────────────────────────────────────────────────────

pub const MAX_TABS: usize = 8;

#[derive(Clone)]
pub enum TaskStatus {
    Running,
    Success,
    Failed,
}

pub enum Msg {
    Line(String),
    Done(bool),
}

pub struct TaskTab {
    pub id: usize,
    pub command: String,
    pub label: String,
    pub status: TaskStatus,
    pub logs: Vec<String>,
    pub scroll: ScrollHandle,
    pub error_count: usize,
    pub started_at: Instant,
    pub duration: Option<Duration>,
    pub compile_count: usize,
    pub memory: Vec<MemoryInfo>,
}

// ── Quick tasks (sidebar buttons) ────────────────────────────────────────────

pub const QUICK_TASKS: &[(&str, &str)] = &[
    ("fmt", "Format"),
    ("clippy", "Clippy"),
    ("test", "Test"),
    ("pre-commit", "Pre-Commit"),
    ("check-licenses", "Licenses"),
    ("deploy", "Deploy"),
    ("clean", "Clean"),
    ("build-gui-debug", "GUI (debug)"),
    ("build-gui-release", "GUI (release)"),
];
