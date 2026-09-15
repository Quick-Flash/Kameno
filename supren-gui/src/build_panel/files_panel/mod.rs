/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

pub mod align_wav;
pub mod convert;
pub mod protocol;

use std::sync::mpsc;
use std::time::Duration;

use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, ScrollHandle, *};

use super::BuildPanel;
use crate::build_panel::text_prompt::{self, TextPromptState};
use crate::scrollbar::{Scrollbar, ScrollbarShow};

#[derive(Clone, PartialEq)]
pub enum FilesStatus {
    Connecting,
    Loading,
    Ready,
    Error(String),
}

#[derive(Clone)]
pub struct FileEntryUi {
    pub name: String,
    pub size: u32,
    pub is_dir: bool,
}

pub enum FilesCmd {
    Refresh,
    Navigate(String),
    LoadMore,
    Delete(String),
    Mkdir(String),
    Rename { old_path: String, new_path: String },
    EnterMassStorage,
    ExitMassStorage,
}

pub enum FilesMsg {
    Connected,
    Entries {
        entries: Vec<FileEntryUi>,
        has_more: bool,
        /// True for `LoadMore` (append to the existing page), false for a
        /// fresh listing (`Refresh`/`Navigate`) that replaces it.
        append: bool,
    },
    DeleteDone(String),
    DeleteError(String),
    MkdirDone(String),
    MkdirError(String),
    RenameDone(String),
    RenameError(String),
    Error(String),
    /// Device acked the request and is rebooting; the connection is about to
    /// drop as a normal, expected side effect — not a fault.
    MassStorageEntered,
    MassStorageExited,
    MassStorageError(String),
}

pub struct FilesPanelState {
    pub status: FilesStatus,
    pub current_path: String,
    pub entries: Vec<FileEntryUi>,
    pub has_more: bool,
    pub cmd_tx: mpsc::SyncSender<FilesCmd>,
    pub scroll: ScrollHandle,
    pub last_error: Option<String>,
    pub mass_storage_notice: Option<String>,
    /// Full old path being renamed, alongside the open prompt dialog.
    pub rename_prompt: Option<(String, TextPromptState)>,
    pub align_wav_status: Option<align_wav::AlignWavStatus>,
}

pub fn open_files_panel(panel: &mut BuildPanel, cx: &mut Context<BuildPanel>) {
    if panel.files.is_some() {
        close_files_panel(panel);
        cx.notify();
        return;
    }
    // The background telemetry poller's "port is free" check and its actual
    // serial I/O are two separate steps; this flag is set for the duration
    // of the I/O itself. Opening a new connection while it's set would put
    // two independent connections on the same physical USB port at once,
    // corrupting the byte stream on the device side. The poll is brief —
    // just don't open this time; the button can be clicked again.
    if panel.telemetry_poll_in_flight {
        return;
    }

    // Mutually exclusive with the monitor, Settings, and Telemetry — all
    // share the one serial port.
    if let Some(tx) = panel.monitor_stop_tx.take() {
        let _ = tx.try_send(());
    }
    panel.settings = None;
    super::telemetry_panel::close_telemetry_panel(panel);

    let port_name = match &panel.device_status {
        super::DeviceStatus::Connected(p) => p.clone(),
        _ => return,
    };

    let (msg_tx, msg_rx) = mpsc::channel::<FilesMsg>();
    let (cmd_tx, cmd_rx) = mpsc::sync_channel::<FilesCmd>(8);
    let msg_rx = std::sync::Arc::new(std::sync::Mutex::new(msg_rx));

    panel.files = Some(FilesPanelState {
        status: FilesStatus::Connecting,
        current_path: String::new(),
        entries: Vec::new(),
        has_more: false,
        cmd_tx,
        scroll: ScrollHandle::new(),
        last_error: None,
        mass_storage_notice: None,
        rename_prompt: None,
        align_wav_status: None,
    });
    cx.notify();

    std::thread::spawn(move || {
        protocol::run_files_protocol(port_name, msg_tx, cmd_rx);
    });

    cx.spawn(async move |this, cx| {
        loop {
            let rx = msg_rx.clone();
            let result = cx
                .background_spawn(async move {
                    rx.lock().unwrap().recv_timeout(Duration::from_millis(100))
                })
                .await;

            let msg = match result {
                Ok(msg) => msg,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            };

            let done = this
                .update(cx, |panel, cx| {
                    let Some(state) = &mut panel.files else {
                        return true;
                    };
                    match msg {
                        FilesMsg::Connected => {
                            state.status = FilesStatus::Loading;
                            let _ = state.cmd_tx.try_send(FilesCmd::Refresh);
                        }
                        FilesMsg::Entries {
                            entries,
                            has_more,
                            append,
                        } => {
                            if append {
                                state.entries.extend(entries);
                            } else {
                                state.entries = entries;
                            }
                            state.has_more = has_more;
                            state.status = FilesStatus::Ready;
                        }
                        FilesMsg::DeleteDone(_path) => {
                            let _ = state.cmd_tx.try_send(FilesCmd::Refresh);
                        }
                        FilesMsg::DeleteError(err) => {
                            state.last_error = Some(err);
                        }
                        FilesMsg::MkdirDone(_path) => {
                            let _ = state.cmd_tx.try_send(FilesCmd::Refresh);
                        }
                        FilesMsg::MkdirError(err) => {
                            state.last_error = Some(err);
                        }
                        FilesMsg::RenameDone(_path) => {
                            let _ = state.cmd_tx.try_send(FilesCmd::Refresh);
                        }
                        FilesMsg::RenameError(err) => {
                            state.last_error = Some(err);
                        }
                        FilesMsg::Error(err) => {
                            state.status = FilesStatus::Error(err);
                        }
                        FilesMsg::MassStorageEntered => {
                            state.mass_storage_notice = Some(
                                "Device is rebooting into USB drive mode and will disconnect now. \
                                 It will appear as a normal drive on this computer — reconnect here \
                                 and click \"Exit USB Drive Mode\" when done."
                                    .to_string(),
                            );
                        }
                        FilesMsg::MassStorageExited => {
                            state.mass_storage_notice = Some(
                                "Device is rebooting back to normal mode and will disconnect now."
                                    .to_string(),
                            );
                        }
                        FilesMsg::MassStorageError(err) => {
                            state.last_error = Some(err);
                        }
                    }
                    cx.notify();
                    false
                })
                .unwrap_or(true);
            if done {
                break;
            }
        }
    })
    .detach();
}

pub fn close_files_panel(panel: &mut BuildPanel) {
    // Dropping the state drops `cmd_tx`; the background thread's next
    // `rx.recv()` returns `Err` and it exits on its own.
    panel.files = None;
}

/// No text-input dialog for naming a new folder (this codebase's only
/// existing text-entry widget is a dedicated inline settings-value editor —
/// reusing that isolated-view machinery here would be a bigger detour than
/// this button itself) — instead default to "New Folder", "New Folder 2",
/// etc., picking the first name not already present in the current listing.
fn next_new_folder_name(entries: &[FileEntryUi]) -> String {
    let base = "New Folder";
    if !entries.iter().any(|e| e.name == base) {
        return base.to_string();
    }
    let mut n = 2;
    loop {
        let candidate = format!("{} {}", base, n);
        if !entries.iter().any(|e| e.name == candidate) {
            return candidate;
        }
        n += 1;
    }
}

fn format_size(bytes: u32) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    let b = bytes as f64;
    if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}

pub fn render_files_content(panel: &mut BuildPanel, cx: &mut Context<BuildPanel>) -> AnyElement {
    let Some(state) = &panel.files else {
        return div().into_any_element();
    };

    let toolbar = div()
        .flex()
        .items_center()
        .gap_2()
        .px_3()
        .h(px(32.))
        .bg(rgb(0x161b22))
        .border_b_1()
        .border_color(rgb(0x21262d))
        .child(div().text_sm().text_color(rgb(0xc9d1d9)).child("Files"))
        .child(div().flex_1())
        .when_some(state.last_error.clone(), |el, err| {
            el.child(div().text_xs().text_color(rgb(0xf87171)).child(err))
        });

    let body = render_browse_tab(panel, cx);
    let has_rename_prompt = panel
        .files
        .as_ref()
        .is_some_and(|f| f.rename_prompt.is_some());

    let content = div()
        .flex_1()
        .flex()
        .flex_col()
        .bg(rgb(0x0d1117))
        .child(toolbar)
        .child(body)
        .into_any_element();

    if !has_rename_prompt {
        return content;
    }
    let prompt_ref = panel
        .files
        .as_ref()
        .and_then(|f| f.rename_prompt.as_ref().map(|(_, p)| p));
    text_prompt::render_with_prompt(
        content,
        prompt_ref,
        cx,
        "Rename",
        |this, cx| {
            let Some(f) = &mut this.files else { return };
            let Some((old_path, prompt)) = f.rename_prompt.take() else {
                return;
            };
            let new_name = prompt.current_value(cx);
            let new_name = new_name.trim();
            if new_name.is_empty() || new_name == old_path.rsplit('/').next().unwrap_or("") {
                return;
            }
            let new_path = match old_path.rsplit_once('/') {
                Some((dir, _)) => format!("{}/{}", dir, new_name),
                None => new_name.to_string(),
            };
            let _ = f.cmd_tx.try_send(FilesCmd::Rename { old_path, new_path });
        },
        |this, _cx| {
            if let Some(f) = &mut this.files {
                f.rename_prompt = None;
            }
        },
    )
}

fn render_browse_tab(panel: &mut BuildPanel, cx: &mut Context<BuildPanel>) -> AnyElement {
    let Some(state) = &panel.files else {
        return div().into_any_element();
    };

    let status_str = match &state.status {
        FilesStatus::Connecting => "Connecting…".to_string(),
        FilesStatus::Loading => "Loading…".to_string(),
        FilesStatus::Ready => format!("{} entries", state.entries.len()),
        FilesStatus::Error(e) => format!("Error: {}", e),
    };
    let is_ready = matches!(state.status, FilesStatus::Ready);
    let current_path = state.current_path.clone();
    let has_more = state.has_more;
    let mass_storage_notice = state.mass_storage_notice.clone();
    let align_wav_status = state.align_wav_status.clone();
    let scroll = state.scroll.clone();
    let parent_path = parent_path(&current_path);

    // Breadcrumb: clicking a segment navigates to the path up to (and
    // including) that segment; "/" is always the root.
    let segments: Vec<&str> = current_path.split('/').filter(|s| !s.is_empty()).collect();
    let mut crumb_children: Vec<AnyElement> = Vec::new();
    crumb_children.push(breadcrumb_seg("/", String::new(), cx));
    let mut so_far = String::new();
    for seg in &segments {
        if !so_far.is_empty() {
            so_far.push('/');
        }
        so_far.push_str(seg);
        crumb_children.push(
            div()
                .text_xs()
                .text_color(rgb(0x484f58))
                .child("/")
                .into_any_element(),
        );
        crumb_children.push(breadcrumb_seg(seg, so_far.clone(), cx));
    }

    let toolbar = div()
        .flex()
        .items_center()
        .gap_3()
        .px_3()
        .h(px(36.))
        .border_b_1()
        .border_color(rgb(0x161b22))
        .child(
            div()
                .id("files-home-btn")
                .px_2()
                .py_px()
                .rounded_sm()
                .text_xs()
                .bg(rgb(0x21262d))
                .text_color(rgb(0xc9d1d9))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(0x30363d)))
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(f) = &mut this.files {
                        let _ = f.cmd_tx.try_send(FilesCmd::Navigate(String::new()));
                    }
                    cx.notify();
                }))
                .child("Home"),
        )
        .child(
            div()
                .id("files-up-btn")
                .px_2()
                .py_px()
                .rounded_sm()
                .text_xs()
                .when(current_path.is_empty(), |el| {
                    el.bg(rgb(0x161b22)).text_color(rgb(0x484f58))
                })
                .when(!current_path.is_empty(), |el| {
                    el.bg(rgb(0x21262d))
                        .text_color(rgb(0xc9d1d9))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(0x30363d)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(f) = &mut this.files {
                                let _ = f.cmd_tx.try_send(FilesCmd::Navigate(parent_path.clone()));
                            }
                            cx.notify();
                        }))
                })
                .child("Up"),
        )
        .child(
            div()
                .flex_1()
                .overflow_x_hidden()
                .text_xs()
                .text_color(rgb(0xc9d1d9))
                .child(format!("Path: /{}", current_path)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .flex_1()
                .children(crumb_children),
        )
        .child(
            div()
                .id("files-mkdir-btn")
                .px_2()
                .py_px()
                .rounded_sm()
                .text_xs()
                .when(is_ready, |el| {
                    el.bg(rgb(0x21262d))
                        .text_color(rgb(0xc9d1d9))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(0x30363d)))
                })
                .when(!is_ready, |el| {
                    el.bg(rgb(0x21262d)).text_color(rgb(0x484f58))
                })
                .when(is_ready, |el| {
                    el.on_click(cx.listener(|this, _, _, cx| {
                        if let Some(f) = &mut this.files {
                            let name = next_new_folder_name(&f.entries);
                            let target = if f.current_path.is_empty() {
                                name
                            } else {
                                format!("{}/{}", f.current_path, name)
                            };
                            let _ = f.cmd_tx.try_send(FilesCmd::Mkdir(target));
                        }
                        cx.notify();
                    }))
                })
                .child("New Folder"),
        )
        .child(
            div()
                .id("files-enter-mass-storage-btn")
                .px_2()
                .py_px()
                .rounded_sm()
                .text_xs()
                .when(is_ready, |el| {
                    el.bg(rgb(0x21262d))
                        .text_color(rgb(0xc9d1d9))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(0x30363d)))
                })
                .when(!is_ready, |el| {
                    el.bg(rgb(0x21262d)).text_color(rgb(0x484f58))
                })
                .when(is_ready, |el| {
                    el.on_click(cx.listener(|this, _, _, cx| {
                        if let Some(f) = &mut this.files {
                            let _ = f.cmd_tx.try_send(FilesCmd::EnterMassStorage);
                        }
                        cx.notify();
                    }))
                })
                .child("USB Drive Mode…"),
        )
        .child(
            div()
                .id("files-exit-mass-storage-btn")
                .px_2()
                .py_px()
                .rounded_sm()
                .text_xs()
                .bg(rgb(0x21262d))
                .text_color(rgb(0xc9d1d9))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(0x30363d)))
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(f) = &mut this.files {
                        let _ = f.cmd_tx.try_send(FilesCmd::ExitMassStorage);
                    }
                    cx.notify();
                }))
                .child("Exit USB Drive Mode"),
        )
        .child(
            div()
                .id("files-align-wav-btn")
                .px_2()
                .py_px()
                .rounded_sm()
                .text_xs()
                .bg(rgb(0x21262d))
                .text_color(rgb(0xc9d1d9))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(0x30363d)))
                .on_click(cx.listener(|this, _, _, cx| {
                    align_wav::trigger_align_wav(this, cx);
                }))
                .child("Fix WAV Alignment…"),
        )
        .child(div().text_xs().text_color(rgb(0x6b7280)).child(status_str));

    if !is_ready {
        let is_err = matches!(state.status, FilesStatus::Error(_));
        return div()
            .flex_1()
            .flex()
            .flex_col()
            .child(toolbar)
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_sm()
                    .text_color(if is_err { rgb(0xf87171) } else { rgb(0x6b7280) })
                    .child(match &state.status {
                        FilesStatus::Connecting => "Connecting to device…".to_string(),
                        FilesStatus::Loading => "Loading file list…".to_string(),
                        FilesStatus::Error(e) => e.clone(),
                        FilesStatus::Ready => unreachable!(),
                    }),
            )
            .into_any_element();
    }

    let mut rows: Vec<AnyElement> = Vec::new();
    for (i, entry) in state.entries.iter().enumerate() {
        let name = entry.name.clone();
        let is_dir = entry.is_dir;
        let size_str = if is_dir {
            "—".to_string()
        } else {
            format_size(entry.size)
        };
        let nav_target = if current_path.is_empty() {
            name.clone()
        } else {
            format!("{}/{}", current_path, name)
        };
        let del_target = nav_target.clone();
        let rename_target = nav_target.clone();
        let rename_name = name.clone();
        let icon = if is_dir { "📁" } else { "📄" };

        rows.push(
            div()
                .id(ElementId::Integer(i as u64))
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .py_2()
                .border_b_1()
                .border_color(rgb(0x161b22))
                .when(is_dir, |el| {
                    el.cursor_pointer().hover(|s| s.bg(rgb(0x0d1117)))
                })
                .when(is_dir, |el| {
                    el.on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(f) = &mut this.files {
                            let _ = f.cmd_tx.try_send(FilesCmd::Navigate(nav_target.clone()));
                        }
                        cx.notify();
                    }))
                })
                .child(div().text_sm().child(icon))
                .child(
                    div()
                        .flex_1()
                        .text_sm()
                        .text_color(rgb(0xc9d1d9))
                        .child(name),
                )
                .child(
                    div()
                        .w(px(80.))
                        .text_xs()
                        .text_color(rgb(0x6b7280))
                        .child(size_str),
                )
                .child(
                    div()
                        .id(ElementId::Integer((2u64 << 32) | i as u64))
                        .px_2()
                        .py_px()
                        .rounded_sm()
                        .text_xs()
                        .text_color(rgb(0x8b949e))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(0x21262d)).text_color(rgb(0xc9d1d9)))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if let Some(f) = &mut this.files {
                                let (prompt, _input) =
                                    TextPromptState::open(window, cx, "Rename", &rename_name);
                                f.rename_prompt = Some((rename_target.clone(), prompt));
                            }
                            cx.notify();
                        }))
                        .child("Rename"),
                )
                .child(
                    div()
                        .id(ElementId::Integer((1u64 << 32) | i as u64))
                        .px_2()
                        .py_px()
                        .rounded_sm()
                        .text_xs()
                        .text_color(rgb(0xf87171))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(0x3d1f1f)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(f) = &mut this.files {
                                let _ = f.cmd_tx.try_send(FilesCmd::Delete(del_target.clone()));
                            }
                            cx.notify();
                        }))
                        .child("Delete"),
                )
                .into_any_element(),
        );
    }
    if has_more {
        rows.push(
            div()
                .id("files-load-more")
                .px_3()
                .py_2()
                .text_xs()
                .text_color(rgb(0x6b7280))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(0x0d1117)).text_color(rgb(0xc9d1d9)))
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(f) = &mut this.files {
                        let _ = f.cmd_tx.try_send(FilesCmd::LoadMore);
                    }
                    cx.notify();
                }))
                .child("Load more…")
                .into_any_element(),
        );
    }

    let mass_storage_banner: Option<AnyElement> = mass_storage_notice.map(|notice| {
        div()
            .flex()
            .items_center()
            .px_3()
            .h(px(28.))
            .bg(rgb(0x1c2333))
            .border_b_1()
            .border_color(rgb(0x21262d))
            .text_xs()
            .text_color(rgb(0x8b949e))
            .child(notice)
            .into_any_element()
    });

    let align_wav_banner: Option<AnyElement> = align_wav_status.map(|status| {
        let text = match status {
            align_wav::AlignWavStatus::Running => "Aligning WAV files…".to_string(),
            align_wav::AlignWavStatus::Cancelled => {
                "Fix WAV Alignment: no folder selected.".to_string()
            }
            align_wav::AlignWavStatus::Done {
                aligned,
                already_aligned,
                errors,
            } => {
                let mut text = format!(
                    "Fix WAV Alignment: {} fixed, {} already aligned",
                    aligned.len(),
                    already_aligned
                );
                if !errors.is_empty() {
                    text.push_str(&format!(
                        ", {} error(s): {}",
                        errors.len(),
                        errors.join("; ")
                    ));
                }
                text
            }
        };
        div()
            .id("files-align-wav-banner")
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .h(px(28.))
            .bg(rgb(0x1c2333))
            .border_b_1()
            .border_color(rgb(0x21262d))
            .text_xs()
            .text_color(rgb(0x8b949e))
            .child(div().flex_1().child(text))
            .child(
                div()
                    .id("files-align-wav-dismiss")
                    .cursor_pointer()
                    .hover(|s| s.text_color(rgb(0xc9d1d9)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(f) = &mut this.files {
                            f.align_wav_status = None;
                        }
                        cx.notify();
                    }))
                    .child("✕"),
            )
            .into_any_element()
    });

    div()
        .flex_1()
        .flex()
        .flex_col()
        .child(toolbar)
        .children(mass_storage_banner)
        .children(align_wav_banner)
        .child(
            div()
                .flex_1()
                .relative()
                .child(
                    div()
                        .id("files-scroll")
                        .absolute()
                        .inset_0()
                        .overflow_y_scroll()
                        .track_scroll(&scroll)
                        .flex()
                        .flex_col()
                        .children(rows),
                )
                .child(Scrollbar::vertical(&scroll).show(ScrollbarShow::Always)),
        )
        .into_any_element()
}

fn breadcrumb_seg(label: &str, target: String, cx: &mut Context<BuildPanel>) -> AnyElement {
    div()
        .id(ElementId::Name(format!("crumb-{}", target).into()))
        .text_xs()
        .text_color(rgb(0x8b949e))
        .cursor_pointer()
        .hover(|s| s.text_color(rgb(0xc9d1d9)))
        .on_click(cx.listener(move |this, _, _, cx| {
            if let Some(f) = &mut this.files {
                let _ = f.cmd_tx.try_send(FilesCmd::Navigate(target.clone()));
            }
            cx.notify();
        }))
        .child(label.to_string())
        .into_any_element()
}

fn parent_path(path: &str) -> String {
    path.rsplit_once('/')
        .map(|(parent, _)| parent.to_string())
        .unwrap_or_default()
}
