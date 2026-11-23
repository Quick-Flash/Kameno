/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Live view of the radio: loads, a CPU chart, tasks, memory and recent logs.

use zgui::canvas::zgui_color::Color;
use zgui::canvas::{Brush, ShapeBuilder};
use zgui::elements::kurbo::{self, BezPath};
use zgui::prelude::*;

use super::level_class;
use super::memory::MemoryCardProps;
use crate::state::{AppState, Sample};

#[component]
pub fn Dashboard() -> impl IntoView {
    let state = expect_context::<AppState>();
    let live = state.live;

    let uptime = move || {
        live.get()
            .map_or("—".into(), |l| format_uptime(l.data.uptime_ms))
    };
    let fps = move || {
        live.get()
            .and_then(|l| l.fps)
            .map_or("—".into(), |fps| format!("{fps:.1} fps"))
    };
    let core = move |i: usize| {
        move || {
            live.get()
                .map_or("—".into(), |l| format!("{:.1}%", l.data.load[i]))
        }
    };
    let core_sub = move |i: usize| {
        move || {
            live.get().map_or("not connected".into(), |l| {
                format!(
                    "tasks {:.1}% · scheduler {:.1}%",
                    l.data.load[i] - l.data.scheduler[i],
                    l.data.scheduler[i]
                )
            })
        }
    };

    view! {
        scroll(class = "page") {
            column(class = "content") {
                box(class = "grid4") {
                    Stat(label = "UPTIME", value = Signal::derive(uptime), sub = Signal::derive(move || "since last reset".to_string()))
                    Stat(label = "DISPLAY", value = Signal::derive(fps), sub = Signal::derive(move || "frames per second".to_string()))
                    Stat(label = "CORE 0", value = Signal::derive(core(0)), sub = Signal::derive(core_sub(0)))
                    Stat(label = "CORE 1", value = Signal::derive(core(1)), sub = Signal::derive(core_sub(1)))
                }
                box(class = "grid3") {
                    column(class = "card span2") {
                        row(class = "card__head") {
                            text(class = "caption") {"CPU LOAD · LAST 5 MIN"}
                            Legend(color = "#6aa8ff", label = "Core 0")
                            Legend(color = "#f2a541", label = "Core 1")
                            Legend(color = "#8a93a3", label = "Scheduler")
                        }
                        {cpu_chart(state)}
                    }
                    MemoryCard()
                }
                box(class = "grid3") {
                    column(class = "card span2") {
                        row(class = "card__head") {
                            text(class = "caption") {"TASKS"}
                            spacer()
                            text(class = "muted small") {"sorted by load"}
                        }
                        TaskTable()
                    }
                    RecentLog()
                }
            }
        }
    }
}

#[component]
fn Stat(
    label: &'static str,
    #[prop(into)] value: Signal<String>,
    #[prop(into)] sub: Signal<String>,
) -> impl IntoView {
    view! {
        column(class = "card stat") {
            text(class = "caption") {{label}}
            text(class = "stat__value") {{move || value.get()}}
            text(class = "muted small") {{move || sub.get()}}
        }
    }
}

#[component]
fn Legend(color: &'static str, label: &'static str) -> impl IntoView {
    view! {
        row(class = "legend") {
            box(class = "legend__swatch", style:background-color = color)
            text {{label}}
        }
    }
}

fn rgb(hex: u32, alpha: f32) -> Brush {
    let c = |shift: u32| ((hex >> shift) & 0xff) as f32 / 255.0;
    Brush::Solid(Color::srgb(c(16), c(8), c(0), alpha))
}

/// The chart's top value: the busiest point plus a fifth, in steps of 10 %, at least 20 %.
fn chart_top(samples: &[Sample]) -> f32 {
    let peak = samples.iter().flat_map(|s| s.load).fold(0.0_f32, f32::max);
    (((peak * 1.2) / 10.0).ceil() * 10.0).clamp(20.0, 100.0)
}

/// Line chart of both cores' load, with their scheduler share dashed.
fn cpu_chart(state: AppState) -> impl IntoView {
    let history = state.history;
    let top = Memo::new(move |_| history.with(|s| chart_top(s)));
    let canvas = zgui::elements::canvas().class("chart").draw(move |cx| {
        let width = f64::from(cx.size.width.0);
        let height = f64::from(cx.size.height.0);
        if width <= 0.0 || height <= 0.0 {
            return;
        }
        let left = 0.0;
        let top = top.get();
        history.with(|samples| {
            let y = |pct: f32| height - 8.0 - f64::from(pct / top) * (height - 16.0);

            for step in 0..=4 {
                let pct = top * step as f32 / 4.0;
                let mut grid = BezPath::new();
                grid.move_to((left, y(pct)));
                grid.line_to((width, y(pct)));
                cx.scene.push(
                    ShapeBuilder::new(grid)
                        .stroke(rgb(0x1f242c, 1.0), 1.0)
                        .build(),
                );
            }

            // The x axis covers the full history window, newest at the right.
            let Some(last) = samples.last() else { return };
            let span = super::super::state::HISTORY_LEN as f32 * 0.5;
            let x = |t: f32| left + f64::from(1.0 - (last.t - t) / span) * (width - left);
            let line = |value: &dyn Fn(&Sample) -> f32| {
                let mut path = BezPath::new();
                for (i, s) in samples.iter().enumerate() {
                    let point = (x(s.t), y(value(s)));
                    if i == 0 {
                        path.move_to(point);
                    } else {
                        path.line_to(point);
                    }
                }
                path
            };
            let dashed = kurbo::Stroke::new(1.5).with_dashes(0.0, [4.0, 4.0]);
            for (core, color) in [(0, 0x6aa8ff), (1, 0xf2a541)] {
                cx.scene.push(
                    ShapeBuilder::new(line(&|s| s.scheduler[core]))
                        .stroke_styled(rgb(color, 0.55), dashed.clone())
                        .build(),
                );
                cx.scene.push(
                    ShapeBuilder::new(line(&|s| s.load[core]))
                        .stroke(rgb(color, 1.0), 2.0)
                        .build(),
                );
            }
        });
    });
    // Labels sit on the grid lines: the canvas draws them 8 px in from each edge.
    let label = move |step: u8| move || format!("{:.0}%", top.get() * f32::from(4 - step) / 4.0);
    view! {
        row(class = "chart-box") {
            column(class = "chart-axis") {
                for step in move || vec![0_u8, 1, 2, 3, 4], key = |s: &u8| *s {
                    text {{label(step)}}
                }
            }
            {canvas}
        }
    }
}

#[component]
fn TaskTable() -> impl IntoView {
    let state = expect_context::<AppState>();
    let tasks = state.tasks;

    view! {
        column(class = "table") {
            row(class = "tr tr-head") {
                text(class = "td-name") {"Task"}
                text(class = "td-core") {"Core"}
                text(class = "td-load") {"Load"}
                text(class = "td-num") {"Wakes/s"}
                text(class = "td-num") {"Max poll"}
            }
            for task in move || tasks.get(), key = |t: &crate::state::TaskRow| t.name.clone() {
                TaskRowView(name = task.name.clone())
            }
            if move || tasks.with(Vec::is_empty) {
                text(class = "muted small", style:padding = "12px 10px") {"No task statistics yet."}
            }
        }
    }
}

/// A task row reads its own entry, so a kept row follows new numbers.
#[component]
fn TaskRowView(name: String) -> impl IntoView {
    let state = expect_context::<AppState>();
    let row = Memo::new(move |_| {
        state
            .tasks
            .with(|tasks| tasks.iter().find(|t| t.name == name).cloned())
    });
    let field = move |f: fn(&crate::state::TaskRow) -> String| {
        move || row.get().as_ref().map(f).unwrap_or_default()
    };
    let busiest = Memo::new(move |_| {
        state
            .tasks
            .with(|tasks| tasks.iter().map(|t| t.cpu_pct).fold(0.0_f32, f32::max))
    });
    // Bars are relative to the busiest task so small loads stay readable.
    let width = move || {
        row.get().map(|t| {
            format!(
                "{:.1}%",
                (t.cpu_pct / busiest.get().max(0.1) * 100.0).clamp(0.0, 100.0)
            )
        })
    };

    view! {
        row(class = "tr") {
            text(class = "td-name") {{field(|t| t.name.clone())}}
            text(class = "td-core") {{field(|t| t.core.to_string())}}
            row(class = "td-load") {
                box(class = "bar", style:flex = "1 1 0") {
                    box(class = "bar__fill", style:width = width)
                }
                text(class = "mono small", style:width = "52px", style:text-align = "right") {
                    {field(|t| format!("{:.1}%", t.cpu_pct))}
                }
            }
            text(class = "td-num") {
                {field(|t| t.wakes_per_s.map_or("—".into(), |w| format!("{w:.0}")))}
            }
            text(class = "td-num") {
                {field(|t| format!("{:.2} ms", t.max_poll_us as f32 / 1000.0))}
            }
        }
    }
}

#[component]
fn RecentLog() -> impl IntoView {
    let state = expect_context::<AppState>();
    let recent = Memo::new(move |_| {
        state.logs.with(|logs| {
            logs.iter()
                .rev()
                .take(10)
                .rev()
                .cloned()
                .collect::<Vec<_>>()
        })
    });

    view! {
        column(class = "card") {
            row(class = "card__head") {
                text(class = "caption") {"RECENT LOG"}
                spacer()
                control(
                    class = "muted small",
                    a11y:role = Role::Link,
                    on:click = move |_| state.page.set(crate::state::Page::Logs)
                ) {"Open logs"}
            }
            column(style:gap = "4px") {
                for line in move || recent.get(), key = |l: &crate::device::LogLine| l.id {
                    row(class = "logline") {
                        text(class = level_class(line.level)) {{line.level.name().to_uppercase()}}
                        text {{line.message.clone()}}
                    }
                }
                if move || recent.with(Vec::is_empty) {
                    text(class = "muted small") {"No log lines yet."}
                }
            }
        }
    }
}

fn format_uptime(ms: u32) -> String {
    let s = ms / 1000;
    match s {
        0..60 => format!("{s}s"),
        60..3600 => format!("{}m {:02}s", s / 60, s % 60),
        _ => format!("{}h {:02}m", s / 3600, (s / 60) % 60),
    }
}
