/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The radio's defmt log: filters, search, follow and save.

use std::collections::BTreeSet;

use zgui::geom::{DevicePx, Point};
use zgui::prelude::*;
use zgui::reactive::RenderEffect;
use zgui_ui::prelude::*;

use crate::device::{Level, LogLine, LogSource};
use crate::state::AppState;

/// Every row is one line high; long messages are cut, the full text is in Save.
const ROW: f32 = 22.0;

#[component]
pub fn Logs() -> impl IntoView {
    let state = expect_context::<AppState>();
    let logs = state.logs;

    let shown = RwSignal::new([false, false, true, true, true]);
    let query = RwSignal::new_local(String::new());
    let module = RwSignal::new_local(String::new());
    let follow = RwSignal::new_local(true);
    // While paused the view keeps the lines that existed when it paused.
    let paused_at = RwSignal::new(None::<u64>);
    let paused = RwSignal::new_local(false);

    let counts = Memo::new(move |_| {
        logs.with(|logs| {
            let mut counts = [0_usize; 5];
            for line in logs {
                counts[line.level as usize] += 1;
            }
            counts
        })
    });
    let modules = Memo::new(move |_| {
        logs.with(|logs| {
            logs.iter()
                .filter(|l| !l.module.is_empty())
                .map(|l| l.module.clone())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>()
        })
    });
    let visible = Memo::new(move |_| {
        let shown = shown.get();
        let query = query.get().to_lowercase();
        let module = module.get();
        let until = paused_at.get();
        logs.with(|logs| {
            logs.iter()
                .enumerate()
                .filter(|(_, l)| until.is_none_or(|id| l.id <= id))
                .filter(|(_, l)| shown[l.level as usize])
                .filter(|(_, l)| module.is_empty() || l.module == module)
                .filter(|(_, l)| query.is_empty() || l.message.to_lowercase().contains(&query))
                .map(|(i, _)| i)
                .collect::<Vec<_>>()
        })
    });

    let port = NodeRef::new();
    let following = RenderEffect::new(move |_| {
        let rows = visible.with(Vec::len);
        if follow.get() && rows > 0 {
            port.scroll_to(
                ScrollTarget::Offset(Point::new(DevicePx(0.0), DevicePx(f32::MAX))),
                ScrollBehavior::Instant,
            );
        }
    });
    on_cleanup_local(move || drop(following));

    let row = move |i: usize| {
        let line = move || {
            visible
                .with(|v| v.get(i).copied())
                .and_then(|index| logs.with(|logs| logs.get(index).cloned()))
        };
        let field =
            move |f: fn(&LogLine) -> String| move || line().map(|l| f(&l)).unwrap_or_default();
        let color = move || line().map(|l| level_color(l.level).to_string());
        let tint = move || match line().map(|l| l.level) {
            Some(Level::Error) => Some("#2a1618".to_string()),
            Some(Level::Warn) => Some("#211c12".to_string()),
            _ => None,
        };
        view! {
            row(class = "log-row", style:background-color = tint) {
                text(class = "log-time") {{field(|l| l.time.clone())}}
                text(style:color = color, style:width = "52px") {{field(|l| l.level.name().to_uppercase())}}
                text(class = "log-module") {{field(|l| short_module(&l.module))}}
                text(class = "log-msg") {{field(|l| l.message.clone())}}
            }
        }
    };

    let module_options = move || {
        let mut options =
            vec![view! { NativeSelectOption(value = "") {"All modules"} }.into_view()];
        options.extend(modules.get().into_iter().map(|m| {
            let label = short_module(&m);
            view! { NativeSelectOption(value = m) {{label}} }.into_view()
        }));
        options
    };

    view! {
        column(class = "page") {
            row(class = "toolbar") {
                for level in move || Level::ALL.to_vec(), key = |l: &Level| *l {
                    control(
                        class = "chip",
                        class:chip-on = move || shown.get()[level as usize],
                        a11y:role = Role::CheckBox,
                        a11y:toggled_on = move || shown.get()[level as usize],
                        on:click = move |_| shown.update(|s| s[level as usize] = !s[level as usize])
                    ) {
                        box(class = format!("dot {}", level_dot(level)))
                        text {{level.name()}}
                        text(class = "chip__count") {{move || format_count(counts.get()[level as usize])}}
                    }
                }
                box(style:width = "220px") {
                    Input(value = query, placeholder = "Search messages", label = "Search logs")
                }
                NativeSelect(value = module, size = NativeSelectSize::Sm) {{module_options}}
                spacer()
                Toggle(pressed = follow, variant = ToggleVariant::Outline, size = ToggleSize::Sm) {"Follow"}
                Toggle(
                    pressed = paused,
                    variant = ToggleVariant::Outline,
                    size = ToggleSize::Sm,
                    on_change = UnsyncCallback::new(move |on: bool| paused_at.set(if on {
                        logs.with_untracked(|l| l.last().map(|l| l.id)).or(Some(0))
                    } else {
                        None
                    }))
                ) {"Pause"}
                Button(variant = ButtonVariant::Outline, size = ButtonSize::Sm, on:click = move |_| logs.set(Vec::new())) {"Clear"}
                Button(variant = ButtonVariant::Outline, size = ButtonSize::Sm, on:click = move |_| save(state)) {"Save…"}
            }
            column(class = "log-body") {
                column(class = "card log-card") {
                    VirtualList(
                        count = Signal::derive_local(move || visible.with(Vec::len)),
                        row_size = ROW,
                        overscan = 8,
                        row = row,
                        node_ref = port,
                        label = "Log lines",
                        class = "log-list",
                        on:scroll = move |ev| follow.set(ev.is_at_end_vertically())
                    )
                    if move || visible.with(Vec::is_empty) {
                        column(class = "empty") {
                            text(class = "empty__title") {{move || empty_title(state)}}
                        }
                    }
                }
                row(class = "log-foot") {
                    {move || source_line(state.log_source.get())}
                    spacer()
                    text {{move || format!(
                        "{} lines · showing {}",
                        format_count(logs.with(Vec::len)),
                        format_count(visible.with(Vec::len))
                    )}}
                }
            }
        }
    }
}

fn level_color(level: Level) -> &'static str {
    match level {
        Level::Trace => "#8a93a3",
        Level::Debug => "#9aa3b2",
        Level::Info => "#6aa8ff",
        Level::Warn => "#f2a541",
        Level::Error => "#ff7a7a",
    }
}

fn level_dot(level: Level) -> &'static str {
    match level {
        Level::Trace | Level::Debug => "",
        Level::Info => "dot-blue",
        Level::Warn => "dot-amber",
        Level::Error => "dot-red",
    }
}

/// `supren::tasks::rm2` reads better as `tasks::rm2` in a narrow column.
fn short_module(module: &str) -> String {
    module
        .strip_prefix("supren::")
        .unwrap_or(module)
        .to_string()
}

fn format_count(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn empty_title(state: AppState) -> String {
    match state.log_source.get() {
        Some(LogSource::Missing(why)) => why,
        _ if state.logs.with(Vec::is_empty) => "No log lines yet.".into(),
        _ => "No lines match the filters.".into(),
    }
}

fn source_line(source: Option<LogSource>) -> impl IntoView {
    let (text, class) = match source {
        Some(LogSource::Elf { path, built }) => {
            let path = path
                .strip_prefix(crate::project_root())
                .unwrap_or(&path)
                .display()
                .to_string();
            let age = built
                .elapsed()
                .map(|d| format_age(d.as_secs()))
                .unwrap_or_default();
            (format!("defmt table: {path} · built {age}"), "mono")
        }
        Some(LogSource::Missing(why)) => (why, "lvl-warn"),
        None => ("Waiting for the radio".into(), ""),
    };
    view! { text(class = class) {{text}} }
}

fn format_age(secs: u64) -> String {
    match secs {
        0..60 => "just now".into(),
        60..3600 => format!("{} min ago", secs / 60),
        3600..86400 => format!("{} h ago", secs / 3600),
        _ => format!("{} days ago", secs / 86400),
    }
}

/// Writes every line (not only the filtered ones) to a file the user picks.
fn save(state: AppState) {
    let lines = state.logs.get_untracked();
    let toasts = use_toaster();
    spawn(async move {
        let saved = blocking(move || {
            let path = rfd::FileDialog::new()
                .set_file_name("supren-log.txt")
                .save_file()?;
            let text: String = lines
                .iter()
                .map(|l| {
                    format!(
                        "{} {:<5} {} {}\n",
                        l.time,
                        l.level.name().to_uppercase(),
                        l.module,
                        l.message
                    )
                })
                .collect();
            Some(std::fs::write(&path, text).map(|()| path))
        })
        .await;
        if let Some(toasts) = toasts {
            match saved {
                Some(Ok(path)) => {
                    toasts.push(Toast::new("Log saved").description(path.display().to_string()));
                }
                Some(Err(error)) => {
                    toasts.push(
                        Toast::new("Cannot save the log")
                            .description(error.to_string())
                            .kind(ToastKind::Error),
                    );
                }
                None => {}
            }
        }
    });
}
