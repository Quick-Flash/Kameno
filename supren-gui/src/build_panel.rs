/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::mpsc;
use std::time::Duration;

use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::scrollbar::Scrollbar;

#[derive(Clone)]
enum TaskStatus {
    Idle,
    Running,
    Success,
    Failed,
}

enum Msg {
    Line(String),
    Done(bool),
}

// All tasks except run-gui (pointless from inside the GUI)
const TASKS: &[(&str, &str)] = &[
    ("build-debug", "Build (debug)"),
    ("build-release", "Build (release)"),
    ("build-debug-deploy", "Build + Deploy (debug)"),
    ("build-release-deploy", "Build + Deploy (release)"),
    ("deploy", "Deploy"),
    ("clean", "Clean"),
    ("clean-build-debug", "Clean + Build (debug)"),
    ("clean-build-release", "Clean + Build (release)"),
    ("clean-build-debug-deploy", "Clean + Build + Deploy (debug)"),
    (
        "clean-build-release-deploy",
        "Clean + Build + Deploy (release)",
    ),
    ("build-gui-debug", "Build GUI (debug)"),
    ("build-gui-release", "Build GUI (release)"),
    ("fmt", "Format"),
    ("clippy", "Clippy"),
    ("test", "Test"),
    ("check-licenses", "Check Licenses"),
    ("pre-commit", "Pre-Commit"),
];

pub struct BuildPanel {
    selected: usize,
    dropdown_open: bool,
    running: bool,
    logs: Vec<String>,
    status: TaskStatus,
    log_scroll: ScrollHandle,
}

impl BuildPanel {
    pub fn new() -> Self {
        Self {
            selected: 0,
            dropdown_open: false,
            running: false,
            logs: Vec::new(),
            status: TaskStatus::Idle,
            log_scroll: ScrollHandle::new(),
        }
    }

    fn is_at_bottom(&self) -> bool {
        let max = self.log_scroll.max_offset();
        if max.height <= px(0.) {
            return true;
        }
        // offset.y is 0 at top, -max.height at bottom
        let dist_from_bottom = max.height + self.log_scroll.offset().y;
        dist_from_bottom < px(50.)
    }

    fn run_selected(&mut self, cx: &mut Context<Self>) {
        if self.running {
            return;
        }
        let command = TASKS[self.selected].0;
        self.running = true;
        self.dropdown_open = false;
        self.status = TaskStatus::Running;
        self.logs = vec![format!("▶ cargo xtask {}", command)];
        self.log_scroll = ScrollHandle::new();
        cx.notify();

        let root = project_root();
        let (tx, rx) = mpsc::channel::<Msg>();

        // Merge stderr into stdout via shell so both streams are live and interleaved
        let sh_cmd = format!("cargo xtask {} 2>&1", command);
        std::thread::spawn(move || {
            let result = std::process::Command::new("sh")
                .args(["-c", &sh_cmd])
                .current_dir(&root)
                .env("CARGO_TERM_COLOR", "never")
                .env("CARGO_TERM_PROGRESS_WHEN", "never")
                .stdout(Stdio::piped())
                .spawn();

            match result {
                Err(e) => {
                    let _ = tx.send(Msg::Line(format!("Error: {}", e)));
                    let _ = tx.send(Msg::Done(false));
                }
                Ok(mut child) => {
                    let stdout = child.stdout.take().unwrap();
                    for line in std::io::BufReader::new(stdout).lines() {
                        match line {
                            Ok(l) => {
                                let clean = clean_log_line(&l);
                                if !clean.is_empty() && tx.send(Msg::Line(clean)).is_err() {
                                    break;
                                }
                            }
                            Err(_) => break,
                        }
                    }
                    let success = child.wait().map(|s| s.success()).unwrap_or(false);
                    let _ = tx.send(Msg::Done(success));
                }
            }
        });

        cx.spawn(async move |this, cx| {
            loop {
                match rx.try_recv() {
                    Ok(Msg::Line(line)) => {
                        this.update(cx, |panel, cx| {
                            panel.logs.push(line);
                            if panel.is_at_bottom() {
                                panel.log_scroll.scroll_to_bottom();
                            }
                            cx.notify();
                        })
                        .ok();
                    }
                    Ok(Msg::Done(success)) => {
                        // Drain any remaining lines before setting final status
                        while let Ok(Msg::Line(line)) = rx.try_recv() {
                            this.update(cx, |panel, cx| {
                                panel.logs.push(line);
                                panel.log_scroll.scroll_to_bottom();
                                cx.notify();
                            })
                            .ok();
                        }
                        this.update(cx, |panel, cx| {
                            panel.status = if success {
                                TaskStatus::Success
                            } else {
                                TaskStatus::Failed
                            };
                            panel.running = false;
                            cx.notify();
                        })
                        .ok();
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => {
                        cx.background_spawn(async {
                            std::thread::sleep(Duration::from_millis(16));
                        })
                        .await;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        this.update(cx, |panel, cx| {
                            panel.status = TaskStatus::Failed;
                            panel.running = false;
                            cx.notify();
                        })
                        .ok();
                        break;
                    }
                }
            }
        })
        .detach();
    }
}

impl Render for BuildPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let running = self.running;
        let dropdown_open = self.dropdown_open;
        let selected = self.selected;
        let selected_label = TASKS[selected].1;
        let at_bottom = self.is_at_bottom();

        let (status_text, status_color): (String, Rgba) = match &self.status {
            TaskStatus::Idle => ("Ready".into(), rgb(0x6b7280)),
            TaskStatus::Running => (format!("⟳  {}", TASKS[selected].0), rgb(0xfbbf24)),
            TaskStatus::Success => ("✓  Success".into(), rgb(0x34d399)),
            TaskStatus::Failed => ("✗  Failed".into(), rgb(0xf87171)),
        };

        // Log lines (collected before cx.listener calls)
        let log_lines: Vec<AnyElement> = self
            .logs
            .iter()
            .map(|line| {
                div()
                    .text_sm()
                    .text_color(log_color(line))
                    .child(line.clone())
                    .into_any_element()
            })
            .collect();

        // Toolbar
        let toolbar = div()
            .flex()
            .items_center()
            .gap_2()
            .px_4()
            .h(px(48.0))
            .bg(rgb(0x161b22))
            .child(
                // Dropdown trigger
                div()
                    .id("dropdown-trigger")
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_1p5()
                    .rounded_md()
                    .bg(rgb(0x21262d))
                    .text_sm()
                    .text_color(rgb(0xc9d1d9))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(0x30363d)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.dropdown_open = !this.dropdown_open;
                        cx.notify();
                    }))
                    .child(selected_label)
                    .child(if dropdown_open { "  ▲" } else { "  ▼" }),
            )
            .child(
                // Run button
                div()
                    .id("run-btn")
                    .px_3()
                    .py_1p5()
                    .rounded_md()
                    .text_sm()
                    .when(running, |el| el.text_color(rgb(0x6b7280)).bg(rgb(0x21262d)))
                    .when(!running, |el| {
                        el.text_color(rgb(0xffffff))
                            .bg(rgb(0x238636))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(0x2ea043)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.run_selected(cx);
                            }))
                    })
                    .child("▶  Run"),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_3()
                    .child(
                        // Jump-to-bottom button: only shown when scrolled away from tail
                        div().id("follow-btn").when(!at_bottom, |el| {
                            el.px_2()
                                .py_1()
                                .rounded_md()
                                .text_sm()
                                .text_color(rgb(0xfbbf24))
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(0x21262d)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.log_scroll.scroll_to_bottom();
                                    cx.notify();
                                }))
                                .child("⬇ Jump to bottom")
                        }),
                    )
                    .child(div().text_sm().text_color(status_color).child(status_text)),
            );

        // Dropdown list (only rendered when open)
        let mut dropdown_items: Vec<AnyElement> = Vec::new();
        if dropdown_open {
            for (i, &(_cmd, label)) in TASKS.iter().enumerate() {
                let is_selected = i == selected;
                let item = div()
                    .id(ElementId::Integer(i as u64))
                    .px_4()
                    .py_1p5()
                    .text_sm()
                    .text_color(if is_selected {
                        rgb(0xffffff)
                    } else {
                        rgb(0xc9d1d9)
                    })
                    .bg(if is_selected {
                        rgb(0x1f6feb)
                    } else {
                        rgb(0x0d1117)
                    })
                    .cursor_pointer()
                    .when(!is_selected, |el| el.hover(|s| s.bg(rgb(0x21262d))))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected = i;
                        this.dropdown_open = false;
                        cx.notify();
                    }))
                    .child(label);
                dropdown_items.push(item.into_any_element());
            }
        }

        // Assemble layout
        let mut children: Vec<AnyElement> = vec![toolbar.into_any_element()];

        if dropdown_open {
            children.push(
                div()
                    .id("dropdown-list")
                    .flex_col()
                    .max_h(px(280.0))
                    .overflow_y_scroll()
                    .bg(rgb(0x0d1117))
                    .border_1()
                    .border_color(rgb(0x30363d))
                    .children(dropdown_items)
                    .into_any_element(),
            );
        }

        children.push(
            div()
                .flex_1()
                .relative()
                .bg(rgb(0x0d1117))
                .child(
                    div()
                        .id("log-output")
                        .absolute()
                        .inset_0()
                        .p_3()
                        .overflow_y_scroll()
                        .track_scroll(&self.log_scroll)
                        .children(log_lines),
                )
                .child(Scrollbar::vertical(&self.log_scroll))
                .into_any_element(),
        );

        div().flex().flex_col().flex_1().children(children)
    }
}

fn clean_log_line(s: &str) -> String {
    // CR overwrite: last segment wins (simulates terminal \r behavior)
    let last = s.split('\r').next_back().unwrap_or(s);
    strip_ansi(last)
}

fn strip_ansi(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut result = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == 0x1b {
            i += 1;
            if i < bytes.len() && bytes[i] == b'[' {
                // CSI sequence: skip until final byte (0x40–0x7e)
                i += 1;
                while i < bytes.len() && !(0x40..=0x7e).contains(&bytes[i]) {
                    i += 1;
                }
                i += 1;
            } else if i < bytes.len() {
                // 2-byte Fe sequence
                i += 1;
            }
        } else {
            result.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&result).into_owned()
}

fn log_color(line: &str) -> Rgba {
    if line.starts_with("error") || line.contains("error[E") {
        rgb(0xf87171)
    } else if line.starts_with("warning") {
        rgb(0xfbbf24)
    } else if line.starts_with("✓") || line.contains("Finished") || line.contains("completed") {
        rgb(0x34d399)
    } else if line.starts_with("▶") || line.starts_with("Compiling") {
        rgb(0x60a5fa)
    } else {
        rgb(0x9ca3af)
    }
}

fn project_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}
