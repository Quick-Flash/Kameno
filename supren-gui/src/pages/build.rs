/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Firmware builds, flashing and the repository checks, each in a terminal.

use std::time::Duration;

use zgui::prelude::*;
use zgui::reactive::LocalStorage;
use zgui::view::{AnyView, Dynamic};
use zgui_terminal::TerminalHandle;
use zgui_ui::prelude::*;

use crate::jobs::output::{Severity, StageState};
use crate::jobs::{Job, Jobs, Logs, Outcome, Profile, Spec, Stage, terminal_config};

/// Firmware options, kept while the app runs.
#[derive(Clone, Copy)]
pub struct Options {
    pub profile: RwSignal<Profile>,
    pub logs: RwSignal<Logs>,
    pub flash: RwSignal<bool, LocalStorage>,
    pub clean: RwSignal<bool, LocalStorage>,
}

impl Options {
    pub fn new() -> Self {
        Self {
            profile: RwSignal::new(Profile::Release),
            logs: RwSignal::new(Logs::Usb),
            flash: RwSignal::new_local(true),
            clean: RwSignal::new_local(false),
        }
    }

    pub fn spec(&self) -> Spec {
        Spec::firmware(
            self.profile.get_untracked(),
            self.logs.get_untracked(),
            self.flash.get_untracked(),
            self.clean.get_untracked(),
        )
    }
}

/// The repository checks, as `cargo xtask` commands.
const CHECKS: [(&str, &str); 7] = [
    ("Format", "fmt"),
    ("Clippy", "clippy"),
    ("Tests", "test"),
    ("No-panic", "no-panic"),
    ("Unused deps", "unused-deps"),
    ("Licenses", "check-licenses"),
    ("Pre-commit (all)", "pre-commit"),
];
const OTHER: [(&str, &str); 2] = [
    ("Clean target", "clean"),
    ("Build this app (release)", "build-gui-release"),
];

/// Starts `spec`, reporting a start failure as a toast.
pub fn run(spec: Spec) {
    let jobs = expect_context::<Jobs>();
    if let Err(error) = jobs.start(spec)
        && let Some(toasts) = use_toaster()
    {
        toasts.push(
            Toast::new("Cannot start the job")
                .description(error)
                .kind(ToastKind::Error),
        );
    }
}

#[component]
pub fn Build() -> impl IntoView {
    let jobs = expect_context::<Jobs>();
    view! {
        scroll(class = "page") {
            row(class = "content build") {
                column(class = "build__side") {
                    FirmwareCard()
                    ChecksCard()
                }
                column(class = "build__main") {
                    {Dynamic::new(move || match jobs.selected_job() {
                        Some(job) => AnyView::new(view! { JobView(job = job) }),
                        None => AnyView::new(view! {
                            column(class = "card empty") {
                                text(class = "empty__title") {"No jobs yet"}
                                text {"Build the firmware or run a check. Its output appears here."}
                            }
                        }),
                    })}
                    History()
                }
            }
        }
    }
}

#[component]
fn FirmwareCard() -> impl IntoView {
    let options = expect_context::<Options>();
    let label = move || {
        let profile = match options.profile.get() {
            Profile::Debug => "debug",
            Profile::Release => "release",
        };
        if options.flash.get() {
            format!("Build & Flash {profile}")
        } else {
            format!("Build {profile}")
        }
    };
    view! {
        column(class = "card") {
            text(class = "card__title") {"Firmware"}
            column(class = "field") {
                text(class = "caption") {"PROFILE"}
                {segmented(options.profile, vec![("Debug", Profile::Debug), ("Release", Profile::Release)])}
            }
            column(class = "field") {
                text(class = "caption") {"LOGS (DEFMT)"}
                {segmented(options.logs, vec![("Off", Logs::Off), ("USB", Logs::Usb), ("RTT", Logs::Rtt)])}
            }
            row(class = "switch-row") {
                Switch(checked = options.flash, a11y:label = "Flash after build")
                text {"Flash after build"}
            }
            row(class = "switch-row") {
                Switch(checked = options.clean, a11y:label = "Clean first")
                text {"Clean first"}
            }
            Button(on:click = move |_| run(options.spec())) {{label}}
            Button(variant = ButtonVariant::Outline, on:click = move |_| run(Spec::flash_last())) {"Flash last build"}
        }
    }
}

/// A row of buttons choosing one of `choices`.
fn segmented<T>(value: RwSignal<T>, choices: Vec<(&'static str, T)>) -> impl IntoView
where
    T: Copy + PartialEq + Send + Sync + 'static,
{
    view! {
        row(class = "seg", a11y:role = Role::RadioGroup) {
            for choice in move || choices.clone(), key = |c: &(&'static str, T)| c.0 {
                control(
                    class = "seg__item",
                    class:seg-on = move || value.get() == choice.1,
                    a11y:role = Role::RadioButton,
                    a11y:selected = move || value.get() == choice.1,
                    on:click = move |_| value.set(choice.1)
                ) {{choice.0}}
            }
        }
    }
}

#[component]
fn ChecksCard() -> impl IntoView {
    view! {
        column(class = "card list-card") {
            text(class = "caption list-card__label") {"CHECKS"}
            for check in move || CHECKS.to_vec(), key = |c: &(&str, &str)| c.1 {
                CheckRow(title = check.0, command = check.1)
            }
            text(class = "caption list-card__label") {"OTHER"}
            for other in move || OTHER.to_vec(), key = |c: &(&str, &str)| c.1 {
                CheckRow(title = other.0, command = other.1)
            }
        }
    }
}

/// A check with the result of its latest run.
#[component]
fn CheckRow(title: &'static str, command: &'static str) -> impl IntoView {
    let jobs = expect_context::<Jobs>();
    let latest = move || {
        jobs.list
            .with(|list| list.iter().find(|j| j.spec.command == command).cloned())
    };
    let color = move || {
        Some(
            latest()
                .map_or("#4a515c", |j| outcome_color(j.outcome.get()))
                .to_string(),
        )
    };
    let result = move || {
        latest().map_or("not run".into(), |j| match j.outcome.get() {
            Outcome::Running => "running…".into(),
            Outcome::Succeeded => format!("✓ {}", clock(j.elapsed())),
            Outcome::Failed(_) => format!("✗ {}", clock(j.elapsed())),
            Outcome::Cancelled => "cancelled".into(),
        })
    };
    view! {
        control(
            class = "list-row",
            a11y:role = Role::Button,
            on:click = move |_| run(Spec::task(title, command))
        ) {
            box(class = "dot", style:background-color = color)
            text(style:font-weight = "500") {{title}}
            spacer()
            text(class = "mono muted small") {{result}}
        }
    }
}

// The view macro wraps a path-named component in braces.
#[allow(unused_braces)]
#[component]
fn JobView(job: Job) -> impl IntoView {
    let output = job.output;
    let outcome = job.outcome;
    let tab = RwSignal::new(Severity::Warning);
    let showing_terminal = RwSignal::new(true);
    let handle = RwSignal::new_local(None::<TerminalHandle>);
    let query = RwSignal::new_local(String::new());

    // Elapsed time ticks once a second while the job runs.
    let tick = RwSignal::new(0_u32);
    let interval = StoredValue::new_local(Some(set_interval(Duration::from_secs(1), move || {
        tick.update(|t| *t += 1);
    })));
    on_cleanup_local(move || interval.set_value(None));

    let elapsed = {
        let job = job.clone();
        move || {
            tick.get();
            clock(job.elapsed())
        }
    };
    let jobs = expect_context::<Jobs>();
    let id = job.id;
    let status = move || match job.outcome.get() {
        Outcome::Running => ("pill pill-amber", "Running".to_string()),
        Outcome::Succeeded => ("pill pill-green", "Succeeded".to_string()),
        Outcome::Failed(code) => (
            "pill pill-red",
            code.map_or("Failed".into(), |c| format!("Failed · exit {c}")),
        ),
        Outcome::Cancelled => ("pill pill-muted", "Cancelled".to_string()),
    };
    let progress = move || {
        output.with(|o| {
            let compiling = o.stages.first() == Some(&(Stage::Compile, StageState::Active))
                || o.stages.is_empty();
            o.progress
                .filter(|_| compiling && outcome.get() == Outcome::Running)
                .map(|(done, total)| format!("{:.1}%", done as f32 * 100.0 / total.max(1) as f32))
        })
    };
    let session = job.session.clone();
    let search = move || {
        if let Some(handle) = handle.get_untracked() {
            let text = query.get_untracked();
            if text.is_empty() {
                handle.search_clear();
            } else {
                handle.search(text, Default::default());
            }
        }
    };

    view! {
        column(class = "card job") {
            row(class = "card__head") {
                text(class = "card__title") {{job.spec.title.clone()}}
                {move || {
                    let (class, label) = status();
                    view! { row(class = class) { text {{label}} } }
                }}
                text(class = "mono muted") {{elapsed}}
                spacer()
                if move || outcome.get() == Outcome::Running {
                    Button(variant = ButtonVariant::Outline, size = ButtonSize::Sm, on:click = move |_| jobs.cancel(id)) {"Cancel"}
                }
            }
            if move || output.with(|o| !o.stages.is_empty()) {
                row(class = "stages") {
                    for stage in move || output.with(|o| o.stages.clone()), key = |s: &(Stage, StageState)| s.0 {
                        StageView(stage = stage.0)
                    }
                }
            }
            if move || progress().is_some() {
                box(class = "bar") {
                    box(class = "bar__fill", style:width = progress)
                }
            }
        }
        column(class = "card output") {
            row(class = "output__bar") {
                row(class = "seg seg-auto") {
                    control(
                        class = "seg__item",
                        class:seg-on = move || showing_terminal.get(),
                        on:click = move |_| showing_terminal.set(true)
                    ) {"Output"}
                    control(
                        class = "seg__item",
                        class:seg-on = move || !showing_terminal.get() && tab.get() == Severity::Warning,
                        on:click = move |_| { showing_terminal.set(false); tab.set(Severity::Warning) }
                    ) {{move || format!("Warnings {}", output.with(|o| o.warnings))}}
                    control(
                        class = "seg__item",
                        class:seg-on = move || !showing_terminal.get() && tab.get() == Severity::Error,
                        on:click = move |_| { showing_terminal.set(false); tab.set(Severity::Error) }
                    ) {{move || format!("Errors {}", output.with(|o| o.errors))}}
                }
                spacer()
                box(style:width = "220px") {
                    Input(
                        value = query,
                        placeholder = "Search output",
                        label = "Search output",
                        on_change = UnsyncCallback::new(move |_: String| search())
                    )
                }
                Button(
                    variant = ButtonVariant::Outline,
                    size = ButtonSize::Sm,
                    on:click = move |_| if let Some(h) = handle.get_untracked() {
                        h.select_all();
                        h.copy(ClipboardKind::Standard);
                        h.clear_selection();
                    }
                ) {"Copy all"}
            }
            if move || showing_terminal.get() {
                zgui_terminal::Terminal(
                    session = session.clone(),
                    config = terminal_config(),
                    on_ready = Box::new(move |h: TerminalHandle| handle.set(Some(h))) as Box<dyn Fn(TerminalHandle)>,
                    class = "term"
                )
            } else {
                column(class = "diagnostics") {
                    for d in move || output.with(|o| {
                        o.diagnostics.iter().enumerate()
                            .filter(|(_, d)| d.severity == tab.get())
                            .map(|(i, d)| (i, d.text.clone()))
                            .collect::<Vec<_>>()
                    }), key = |d: &(usize, String)| d.0 {
                        text(class = "diag") {{d.1.clone()}}
                    }
                    if move || output.with(|o| !o.diagnostics.iter().any(|d| d.severity == tab.get())) {
                        text(class = "muted") {"None."}
                    }
                }
            }
        }
    }
}

/// One stage of the tracker, reading its own state.
#[component]
fn StageView(stage: Stage) -> impl IntoView {
    let jobs = expect_context::<Jobs>();
    let state = move || {
        jobs.selected_job()
            .and_then(|j| {
                j.output
                    .with(|o| o.stages.iter().find(|s| s.0 == stage).map(|s| s.1))
            })
            .unwrap_or(StageState::Waiting)
    };
    let mark = move || match state() {
        StageState::Done => "✓",
        StageState::Failed => "✗",
        StageState::Active => "•",
        StageState::Waiting => "",
    };
    view! {
        row(
            class = "stage",
            class:stage-done = move || state() == StageState::Done,
            class:stage-active = move || state() == StageState::Active,
            class:stage-failed = move || state() == StageState::Failed
        ) {
            box(class = "stage__mark") { text {{mark}} }
            text {{stage.name()}}
        }
    }
}

#[component]
fn History() -> impl IntoView {
    let jobs = expect_context::<Jobs>();
    view! {
        column(class = "card list-card") {
            text(class = "caption list-card__label") {"HISTORY"}
            for job in move || jobs.list.get(), key = |j: &Job| j.id {
                HistoryRow(job = job)
            }
            if move || jobs.list.with(Vec::is_empty) {
                text(class = "muted small", style:padding = "4px 10px 8px") {"Nothing has run yet."}
            }
        }
    }
}

#[component]
fn HistoryRow(job: Job) -> impl IntoView {
    let jobs = expect_context::<Jobs>();
    let id = job.id;
    let result = {
        let job = job.clone();
        move || match job.outcome.get() {
            Outcome::Running => "running".to_string(),
            Outcome::Succeeded => format!("succeeded · {}", clock(job.elapsed())),
            Outcome::Failed(_) => format!("failed · {}", clock(job.elapsed())),
            Outcome::Cancelled => "cancelled".to_string(),
        }
    };
    view! {
        control(
            class = "list-row",
            class:list-row-on = move || jobs.selected.get() == Some(id),
            a11y:role = Role::Button,
            on:click = move |_| jobs.selected.set(Some(id))
        ) {
            box(class = "dot", style:background-color = move || Some(outcome_color(job.outcome.get()).to_string()))
            text(style:font-weight = "500") {{job.spec.title.clone()}}
            text(class = "muted small") {{result}}
            spacer()
            text(class = "mono muted small") {{started_at(job.started)}}
        }
    }
}

fn outcome_color(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Running => "#f2a541",
        Outcome::Succeeded => "#3fd69a",
        Outcome::Failed(_) => "#ff7a7a",
        Outcome::Cancelled => "#4a515c",
    }
}

fn clock(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 60 {
        format!("{}m {:02}s", s / 60, s % 60)
    } else {
        format!("{s}s")
    }
}

/// How long ago a job started.
fn started_at(started: std::time::Instant) -> String {
    let ago = started.elapsed().as_secs();
    match ago {
        0..60 => "just now".into(),
        60..3600 => format!("{} min ago", ago / 60),
        _ => format!("{} h ago", ago / 3600),
    }
}
