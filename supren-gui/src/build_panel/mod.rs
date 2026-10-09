/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

mod build_options;
pub mod files_panel;
mod helpers;
mod protocol_io;
pub mod settings;
mod spawn_task;
mod task_tab;
mod telemetry;
mod telemetry_panel;
pub mod text_prompt;

use std::collections::HashMap;
use std::time::Duration;

use gpui::prelude::FluentBuilder;
use gpui::{ClipboardItem, *};
use supren_build::{MemoryInfo, find_supren_port, is_bootsel_mode};

use build_options::*;
use helpers::*;
use task_tab::*;

use crate::scrollbar::{Scrollbar, ScrollbarShow};
use settings::SettingsState;

pub(crate) const SERIAL_BAUD_RATE: u32 = 2_000_000;

#[derive(Clone, PartialEq)]
pub(crate) enum DeviceStatus {
    NotFound,
    Bootsel,
    Connected(String),
}

fn check_device_status() -> DeviceStatus {
    if is_bootsel_mode() {
        return DeviceStatus::Bootsel;
    }
    if let Some(port) = find_supren_port() {
        return DeviceStatus::Connected(port);
    }
    DeviceStatus::NotFound
}

// ── BuildPanel ───────────────────────────────────────────────────────────────

pub struct BuildPanel {
    pub(crate) options: BuildOptions,
    pub(crate) tabs: Vec<TaskTab>,
    pub(crate) active_tab: usize,
    pub(crate) next_id: usize,
    pub(crate) tasks_scroll: ScrollHandle,
    pub(crate) show_errors_only: bool,
    pub(crate) device_status: DeviceStatus,
    pub(crate) last_firmware_elf: Option<std::path::PathBuf>,
    pub(crate) last_firmware_defmt: DefmtTransport,
    pub(crate) monitor_bootloader_tx: Option<std::sync::mpsc::SyncSender<()>>,
    pub(crate) monitor_stop_tx: Option<std::sync::mpsc::SyncSender<()>>,
    pub(crate) settings: Option<SettingsState>,
    /// Collapsed state for each settings section key. True = collapsed.
    pub(crate) section_collapsed: HashMap<String, bool>,
    /// Latest telemetry polled by the background 3-s poller (for status bar
    /// CPU bars). Kept across transient failures; cleared on disconnect.
    pub(crate) device_telemetry: Option<telemetry::DeviceTelemetry>,
    /// Live telemetry panel state (Some while the panel is open).
    pub(crate) telemetry_panel: Option<telemetry_panel::TelemetryPanelState>,
    /// Live Files (SD card browse/upload/delete) panel state (Some while open).
    pub(crate) files: Option<files_panel::FilesPanelState>,
    /// Host-only MP3 conversion tool. Does not require a connected device.
    pub(crate) audio_converter: Option<files_panel::convert::ConvertToolState>,
    /// Set for the duration of one background telemetry poll's actual I/O
    /// (open port, exchange frames, close), not just while the *decision*
    /// to poll is being made. The poller's "is the port free?" check and
    /// the poll's actual serial I/O happen in two separate steps (a main-
    /// thread check, then a background-thread task) — without this flag,
    /// a panel could open in the gap between them, and two independent
    /// connections would hit the same physical USB port at once, corrupting
    /// the byte stream on the device side. `open_files_panel`/
    /// `open_settings_panel`/`open_telemetry_panel` all check this too.
    pub(crate) telemetry_poll_in_flight: bool,
}

impl BuildPanel {
    pub fn new() -> Self {
        Self {
            options: BuildOptions {
                profile: BuildProfile::Debug,
                flash: false,
                clean: false,
                defmt: DefmtTransport::None,
            },
            tabs: Vec::new(),
            active_tab: 0,
            next_id: 0,
            tasks_scroll: ScrollHandle::new(),
            show_errors_only: false,
            device_status: DeviceStatus::NotFound,
            last_firmware_elf: None,
            last_firmware_defmt: DefmtTransport::None,
            monitor_bootloader_tx: None,
            monitor_stop_tx: None,
            settings: None,
            section_collapsed: HashMap::new(),
            device_telemetry: None,
            telemetry_panel: None,
            files: None,
            audio_converter: None,
            telemetry_poll_in_flight: false,
        }
    }

    pub fn init(&mut self, cx: &mut Context<Self>) {
        // Device status poller
        cx.spawn(async move |this, cx| {
            loop {
                let status = check_device_status();
                this.update(cx, |panel, cx| {
                    if panel.device_status != status {
                        panel.device_status = status;
                        cx.notify();
                    }
                })
                .ok();
                cx.background_spawn(async {
                    std::thread::sleep(Duration::from_secs(2));
                })
                .await;
            }
        })
        .detach();

        // CPU telemetry poller — polls GetAllTelemetryReq every 3 s when the
        // port is free (no serial monitor, no settings session open).
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_spawn(async {
                    std::thread::sleep(Duration::from_secs(3));
                })
                .await;

                // Only poll when connected and the port isn't in use. Claim
                // `telemetry_poll_in_flight` in the SAME synchronous update
                // as the check, before returning the port name — otherwise
                // a panel could open in the gap between "checked free" and
                // "actually started the I/O" below.
                let port_opt = this
                    .update(cx, |panel, _| {
                        if !panel.monitor_is_running()
                            && panel.settings.is_none()
                            && panel.files.is_none()
                            && !panel.telemetry_poll_in_flight
                            && let DeviceStatus::Connected(p) = &panel.device_status
                        {
                            panel.telemetry_poll_in_flight = true;
                            return Some(p.clone());
                        }
                        None
                    })
                    .ok()
                    .flatten();

                let result = if let Some(port_name) = port_opt {
                    cx.background_spawn(async move { telemetry::poll_telemetry_once(&port_name) })
                        .await
                } else {
                    None
                };

                this.update(cx, |panel, cx| {
                    // Release the claim taken above — a no-op if this cycle
                    // never actually polled (port_opt was None).
                    panel.telemetry_poll_in_flight = false;
                    // Keep the last good snapshot on transient failures; only
                    // clear on disconnect or when we get a fresh reading.
                    let is_connected = matches!(panel.device_status, DeviceStatus::Connected(_));
                    if !is_connected {
                        if panel.device_telemetry.is_some() {
                            panel.device_telemetry = None;
                            cx.notify();
                        }
                    } else if let Some(data) = result {
                        panel.device_telemetry = Some(data);
                        cx.notify();
                    }
                })
                .ok();
            }
        })
        .detach();
    }

    pub(crate) fn close_tab(&mut self, id: usize) {
        let Some(idx) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        if self.tabs[idx].command == "serial-monitor"
            && let Some(tx) = self.monitor_stop_tx.take()
        {
            let _ = tx.try_send(());
        }
        self.tabs.remove(idx);
        if self.tabs.is_empty() {
            self.active_tab = 0;
        } else {
            if idx < self.active_tab {
                self.active_tab -= 1;
            }
            self.active_tab = self.active_tab.min(self.tabs.len() - 1);
        }
    }

    pub(crate) fn monitor_is_running(&self) -> bool {
        self.monitor_stop_tx.is_some()
    }

    fn spawn_task(&mut self, command: &str, label: &str, cx: &mut Context<Self>) {
        spawn_task::spawn_task(self, command, label, cx);
    }

    fn open_serial_monitor(&mut self, cx: &mut Context<Self>) {
        self.audio_converter = None;
        spawn_task::open_serial_monitor(self, cx);
    }

    fn open_settings_panel(&mut self, cx: &mut Context<Self>) {
        self.audio_converter = None;
        settings::panel::open_settings_panel(self, cx);
    }

    fn open_telemetry_panel(&mut self, cx: &mut Context<Self>) {
        self.audio_converter = None;
        telemetry_panel::open_telemetry_panel(self, cx);
    }

    fn open_files_panel(&mut self, cx: &mut Context<Self>) {
        self.audio_converter = None;
        files_panel::open_files_panel(self, cx);
    }

    fn toggle_audio_converter(&mut self) {
        if self.audio_converter.is_some() {
            self.audio_converter = None;
            return;
        }
        if let Some(tx) = self.monitor_stop_tx.take() {
            let _ = tx.try_send(());
        }
        self.settings = None;
        telemetry_panel::close_telemetry_panel(self);
        files_panel::close_files_panel(self);
        self.audio_converter = Some(files_panel::convert::ConvertToolState::default());
    }

    fn render_settings_content(&mut self, cx: &mut Context<Self>) -> AnyElement {
        settings::panel::render_settings_content(self, cx)
    }

    fn render_telemetry_content(&mut self, cx: &mut Context<Self>) -> AnyElement {
        telemetry_panel::render_telemetry_content(self, cx)
    }

    fn render_files_content(&mut self, cx: &mut Context<Self>) -> AnyElement {
        files_panel::render_files_content(self, cx)
    }

    fn render_audio_converter(&mut self, cx: &mut Context<Self>) -> AnyElement {
        files_panel::convert::render_convert_tool(self, cx)
    }
}

// ── Render ───────────────────────────────────────────────────────────────────

impl Render for BuildPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let profile = self.options.profile;
        let flash = self.options.flash;
        let clean_opt = self.options.clean;
        let defmt = self.options.defmt;
        let build_label = self.options.label();

        // Device status (computed once, used in sidebar + status bar)
        let device_status = self.device_status.clone();
        let (dev_dot, dev_label, dev_port) = match &device_status {
            DeviceStatus::NotFound => (rgb(0x484f58), "No device", None),
            DeviceStatus::Bootsel => (rgb(0xfbbf24), "BOOTSEL", None),
            DeviceStatus::Connected(p) => (rgb(0x34d399), "Connected", Some(p.clone())),
        };

        let active_tab = if self.tabs.is_empty() {
            0
        } else {
            self.active_tab.min(self.tabs.len() - 1)
        };
        let audio_converter_open = self.audio_converter.is_some();

        // ── Sidebar ───────────────────────────────────────────────────────────
        let sidebar = div()
            .w(px(192.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(rgb(0x161b22))
            .border_r_1()
            .border_color(rgb(0x21262d))
            // ── Device section (top) ─────────────────────────────────────────
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .px_3()
                    .pt_3()
                    .pb_3()
                    .border_b_1()
                    .border_color(rgb(0x21262d))
                    .child(div().text_xs().text_color(rgb(0x6b7280)).child("DEVICE"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().size(px(8.)).rounded_full().bg(dev_dot))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div().text_sm().text_color(rgb(0xc9d1d9)).child(dev_label),
                                    )
                                    .when(dev_port.is_some(), |el| {
                                        el.child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(0x6b7280))
                                                .child(dev_port.clone().unwrap_or_default()),
                                        )
                                    }),
                            ),
                    )
                    // Monitor + Settings buttons — only when connected
                    .when(matches!(device_status, DeviceStatus::Connected(_)), |el| {
                        let settings_open = self.settings.is_some();
                        let telemetry_open = self.telemetry_panel.is_some();
                        let files_open = self.files.is_some();
                        let monitor_running = self.monitor_is_running();
                        el.child(
                            div()
                                .id("monitor-btn")
                                .w_full()
                                .px_3()
                                .py_1p5()
                                .rounded_md()
                                .text_sm()
                                .text_color(rgb(0xffffff))
                                .bg(rgb(0x1f6feb))
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(0x388bfd)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_serial_monitor(cx);
                                }))
                                .child("Monitor"),
                        )
                        .child(
                            div()
                                .id("telemetry-btn")
                                .w_full()
                                .px_3()
                                .py_1p5()
                                .rounded_md()
                                .text_sm()
                                .text_color(rgb(0xffffff))
                                .when(telemetry_open, |el| el.bg(rgb(0x0e7490)))
                                .when(!telemetry_open, |el| {
                                    el.bg(rgb(0x164e63))
                                        .hover(|s| s.bg(rgb(0x0e7490)))
                                        .cursor_pointer()
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_telemetry_panel(cx);
                                }))
                                .child(if telemetry_open {
                                    "Close Telemetry"
                                } else {
                                    "Telemetry"
                                }),
                        )
                        .child(
                            div()
                                .id("settings-btn")
                                .w_full()
                                .px_3()
                                .py_1p5()
                                .rounded_md()
                                .text_sm()
                                .text_color(rgb(0xffffff))
                                .when(settings_open, |el| el.bg(rgb(0x6b46c1)))
                                .when(!settings_open && !monitor_running, |el| {
                                    el.bg(rgb(0x4c1d95))
                                        .hover(|s| s.bg(rgb(0x6b46c1)))
                                        .cursor_pointer()
                                })
                                .when(monitor_running, |el| {
                                    el.bg(rgb(0x2d1b4e)).text_color(rgb(0x6b4fa0))
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if this.monitor_is_running() {
                                        return;
                                    }
                                    if this.settings.is_some() {
                                        this.settings = None;
                                    } else {
                                        this.open_settings_panel(cx);
                                    }
                                    cx.notify();
                                }))
                                .child(if monitor_running {
                                    "Settings locked"
                                } else if settings_open {
                                    "Close Settings"
                                } else {
                                    "Settings"
                                }),
                        )
                        .child(
                            div()
                                .id("files-btn")
                                .w_full()
                                .px_3()
                                .py_1p5()
                                .rounded_md()
                                .text_sm()
                                .text_color(rgb(0xffffff))
                                .when(files_open, |el| el.bg(rgb(0x0f5132)))
                                .when(!files_open && !monitor_running, |el| {
                                    el.bg(rgb(0x0b3d26))
                                        .hover(|s| s.bg(rgb(0x0f5132)))
                                        .cursor_pointer()
                                })
                                .when(monitor_running, |el| {
                                    el.bg(rgb(0x1a2b22)).text_color(rgb(0x4a7a5f))
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if this.monitor_is_running() {
                                        return;
                                    }
                                    this.open_files_panel(cx);
                                    cx.notify();
                                }))
                                .child(if monitor_running {
                                    "Files locked"
                                } else if files_open {
                                    "Close Files"
                                } else {
                                    "Files"
                                }),
                        )
                    })
                    .child(
                        div()
                            .id("audio-converter-btn")
                            .w_full()
                            .px_3()
                            .py_1p5()
                            .rounded_md()
                            .text_sm()
                            .text_color(rgb(0xffffff))
                            .when(audio_converter_open, |el| el.bg(rgb(0x9a6700)))
                            .when(!audio_converter_open, |el| {
                                el.bg(rgb(0x6e4c00))
                                    .hover(|s| s.bg(rgb(0x9a6700)))
                                    .cursor_pointer()
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_audio_converter();
                                cx.notify();
                            }))
                            .child(if audio_converter_open {
                                "Close Audio Converter"
                            } else {
                                "Audio Converter"
                            }),
                    )
                    // Flash Now button — only in BOOTSEL mode
                    .when(matches!(device_status, DeviceStatus::Bootsel), |el| {
                        el.child(
                            div()
                                .id("flash-now-btn")
                                .w_full()
                                .px_3()
                                .py_1p5()
                                .rounded_md()
                                .text_sm()
                                .text_color(rgb(0x000000))
                                .bg(rgb(0xfbbf24))
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(0xfcd34d)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.spawn_task("deploy", "Deploy", cx);
                                }))
                                .child("Flash Now"),
                        )
                    }),
            )
            // ── Firmware section ─────────────────────────────────────────────
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .px_3()
                    .pt_3()
                    .pb_3()
                    .border_b_1()
                    .border_color(rgb(0x21262d))
                    .child(div().text_xs().text_color(rgb(0x6b7280)).child("FIRMWARE"))
                    // defmt transport toggle
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_xs().text_color(rgb(0x8b949e)).child("defmt"))
                            .child(
                                div()
                                    .flex()
                                    .gap_1()
                                    .child(defmt_btn(
                                        cx,
                                        "defmt-none",
                                        "None",
                                        defmt,
                                        DefmtTransport::None,
                                    ))
                                    .child(defmt_btn(
                                        cx,
                                        "defmt-usb",
                                        "USB",
                                        defmt,
                                        DefmtTransport::Usb,
                                    ))
                                    .child(defmt_btn(
                                        cx,
                                        "defmt-rtt",
                                        "RTT",
                                        defmt,
                                        DefmtTransport::Rtt,
                                    )),
                            ),
                    )
                    // Profile toggle
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_xs().text_color(rgb(0x8b949e)).child("Profile"))
                            .child(
                                div()
                                    .flex()
                                    .gap_1()
                                    .child(
                                        div()
                                            .id("profile-debug")
                                            .px_2()
                                            .py_1()
                                            .rounded_md()
                                            .text_sm()
                                            .cursor_pointer()
                                            .when(profile == BuildProfile::Debug, |el| {
                                                el.bg(rgb(0x1f6feb)).text_color(rgb(0xffffff))
                                            })
                                            .when(profile != BuildProfile::Debug, |el| {
                                                el.bg(rgb(0x21262d))
                                                    .text_color(rgb(0x8b949e))
                                                    .hover(|s| {
                                                        s.bg(rgb(0x30363d))
                                                            .text_color(rgb(0xc9d1d9))
                                                    })
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.options.profile = BuildProfile::Debug;
                                                cx.notify();
                                            }))
                                            .child("Debug"),
                                    )
                                    .child(
                                        div()
                                            .id("profile-release")
                                            .px_2()
                                            .py_1()
                                            .rounded_md()
                                            .text_sm()
                                            .cursor_pointer()
                                            .when(profile == BuildProfile::Release, |el| {
                                                el.bg(rgb(0x1f6feb)).text_color(rgb(0xffffff))
                                            })
                                            .when(profile != BuildProfile::Release, |el| {
                                                el.bg(rgb(0x21262d))
                                                    .text_color(rgb(0x8b949e))
                                                    .hover(|s| {
                                                        s.bg(rgb(0x30363d))
                                                            .text_color(rgb(0xc9d1d9))
                                                    })
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.options.profile = BuildProfile::Release;
                                                cx.notify();
                                            }))
                                            .child("Release"),
                                    ),
                            ),
                    )
                    // Flash + Clean checkboxes
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_xs().text_color(rgb(0x8b949e)).child("Options"))
                            .child(
                                div()
                                    .id("flash-cb")
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.options.flash = !this.options.flash;
                                        cx.notify();
                                    }))
                                    .child(checkbox_box(flash))
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(rgb(0xc9d1d9))
                                            .child("Flash after build"),
                                    ),
                            )
                            .child(
                                div()
                                    .id("clean-cb")
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.options.clean = !this.options.clean;
                                        cx.notify();
                                    }))
                                    .child(checkbox_box(clean_opt))
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(rgb(0xc9d1d9))
                                            .child("Clean first"),
                                    ),
                            ),
                    )
                    // Build button
                    .child(
                        div()
                            .id("build-btn")
                            .w_full()
                            .px_3()
                            .py_1p5()
                            .rounded_md()
                            .text_sm()
                            .text_color(rgb(0xffffff))
                            .bg(rgb(0x238636))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(0x2ea043)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let cmd = this.options.xtask_command();
                                let lbl = this.options.label();
                                this.spawn_task(cmd, &lbl, cx);
                            }))
                            .child(format!("▶  {}", build_label)),
                    ),
            )
            // ── Quick tasks section (scrollable) ─────────────────────────────
            .child(
                div()
                    .flex_1()
                    .relative()
                    .child(
                        div()
                            .id("sidebar-tasks")
                            .absolute()
                            .inset_0()
                            .overflow_y_scroll()
                            .track_scroll(&self.tasks_scroll)
                            .flex()
                            .flex_col()
                            .gap_1()
                            .px_3()
                            .pt_3()
                            .pb_3()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(0x6b7280))
                                    .mb_1()
                                    .child("TASKS"),
                            )
                            .children(QUICK_TASKS.iter().enumerate().map(|(i, &(cmd, label))| {
                                div()
                                    .id(ElementId::Integer((1000 + i) as u64))
                                    .px_2()
                                    .py_1p5()
                                    .rounded_md()
                                    .text_sm()
                                    .text_color(rgb(0xc9d1d9))
                                    .bg(rgb(0x21262d))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgb(0x30363d)))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.spawn_task(cmd, label, cx);
                                    }))
                                    .child(label)
                            })),
                    )
                    .child(Scrollbar::vertical(&self.tasks_scroll).show(ScrollbarShow::Always)),
            );

        // ── Tab bar ───────────────────────────────────────────────────────────
        let mut tab_children: Vec<AnyElement> = Vec::new();
        for (i, tab) in self.tabs.iter().enumerate() {
            let is_active = i == active_tab;
            let error_count = tab.error_count;
            let (indicator, ind_color) = match tab.status {
                TaskStatus::Running => ("⟳", rgb(0xfbbf24)),
                TaskStatus::Success => ("✓", rgb(0x34d399)),
                TaskStatus::Failed => ("✗", rgb(0xf87171)),
            };
            let label = tab.label.clone();
            let display_label = truncate_label(&label, 16);
            let tab_id = tab.id;
            let close_id = ElementId::Integer(10000 + tab_id as u64);
            let clear_id = ElementId::Integer(20000 + tab_id as u64);
            let is_running = matches!(tab.status, TaskStatus::Running);
            let time_str = if let Some(dur) = tab.duration {
                format_duration(dur)
            } else {
                format_duration(tab.started_at.elapsed())
            };
            tab_children.push(
                div()
                    .id(ElementId::Integer(tab_id as u64))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .h_full()
                    .min_w(px(80.))
                    .max_w(px(180.))
                    .overflow_hidden()
                    .text_sm()
                    .cursor_pointer()
                    .border_r_1()
                    .border_color(rgb(0x21262d))
                    .when(is_active, |el| {
                        el.bg(rgb(0x0d1117)).text_color(rgb(0xf0f6fc))
                    })
                    .when(!is_active, |el| {
                        el.text_color(rgb(0x8b949e))
                            .hover(|s| s.bg(rgb(0x1c2128)).text_color(rgb(0xc9d1d9)))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.active_tab = i;
                        cx.notify();
                    }))
                    // Status indicator (with error count badge on failure)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(div().text_xs().text_color(ind_color).child(indicator))
                            .when(
                                matches!(tab.status, TaskStatus::Failed) && error_count > 0,
                                |el| {
                                    el.child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(0xf87171))
                                            .child(error_count.to_string()),
                                    )
                                },
                            ),
                    )
                    .child(display_label)
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(0x484f58))
                            .flex_shrink_0()
                            .child(time_str),
                    )
                    // Clear button (hidden while running)
                    .when(!is_running, |el| {
                        el.child(
                            div()
                                .id(clear_id)
                                .px_1()
                                .rounded_sm()
                                .text_xs()
                                .text_color(rgb(0x6b7280))
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(0x30363d)).text_color(rgb(0xc9d1d9)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    if let Some(tab) = this.tabs.iter_mut().find(|t| t.id == tab_id)
                                    {
                                        tab.logs.clear();
                                        tab.scroll = ScrollHandle::new();
                                        tab.error_count = 0;
                                    }
                                    cx.notify();
                                }))
                                .child("↺"),
                        )
                    })
                    // Close button
                    .child(
                        div()
                            .id(close_id)
                            .px_1()
                            .rounded_sm()
                            .text_xs()
                            .text_color(rgb(0x6b7280))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(0x30363d)).text_color(rgb(0xf87171)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.close_tab(tab_id);
                                cx.notify();
                            }))
                            .child("×"),
                    )
                    .into_any_element(),
            );
        }

        let tab_bar = div()
            .flex()
            .items_center()
            .h(px(36.))
            .overflow_hidden()
            .bg(rgb(0x161b22))
            .border_b_1()
            .border_color(rgb(0x21262d))
            .children(tab_children);

        // ── Status counts ─────────────────────────────────────────────────────
        let (n_running, n_failed, n_ok) =
            self.tabs
                .iter()
                .fold((0usize, 0usize, 0usize), |acc, t| match t.status {
                    TaskStatus::Running => (acc.0 + 1, acc.1, acc.2),
                    TaskStatus::Failed => (acc.0, acc.1 + 1, acc.2),
                    TaskStatus::Success => (acc.0, acc.1, acc.2 + 1),
                });

        // ── Log area ──────────────────────────────────────────────────────────
        let show_errors_only = self.show_errors_only;
        let active_compile_count = if self.tabs.is_empty() {
            0
        } else {
            self.tabs[active_tab].compile_count
        };
        let active_is_running =
            !self.tabs.is_empty() && matches!(self.tabs[active_tab].status, TaskStatus::Running);
        let log_area: AnyElement = if self.telemetry_panel.is_some() {
            self.render_telemetry_content(cx)
        } else if self.settings.is_some() {
            self.render_settings_content(cx)
        } else if self.files.is_some() {
            self.render_files_content(cx)
        } else if self.audio_converter.is_some() {
            self.render_audio_converter(cx)
        } else if self.tabs.is_empty() {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgb(0x0d1117))
                .text_sm()
                .text_color(rgb(0x6b7280))
                .child("No tasks running — configure options and click ▶ Build.")
                .into_any_element()
        } else {
            let all_log_text = self.tabs[active_tab].logs.join("\n");
            let log_lines: Vec<AnyElement> = self.tabs[active_tab]
                .logs
                .iter()
                .filter(|line| !show_errors_only || is_error_filter_line(line))
                .map(|line| {
                    div()
                        .font_family("monospace")
                        .text_sm()
                        .text_color(log_color(line))
                        .child(line.clone())
                        .into_any_element()
                })
                .collect();
            let scroll = self.tabs[active_tab].scroll.clone();

            // toolbar above log
            let toolbar = div()
                .flex()
                .items_center()
                .gap_2()
                .px_2()
                .h(px(28.))
                .bg(rgb(0x161b22))
                .border_b_1()
                .border_color(rgb(0x21262d))
                // compile progress (left side, fills remaining space)
                .child(div().flex_1().text_xs().text_color(rgb(0x484f58)).when(
                    active_is_running && active_compile_count > 0,
                    |el| {
                        el.text_color(rgb(0x6b7280))
                            .child(format!("Compiling ({} crates)…", active_compile_count))
                    },
                ))
                .child(
                    div()
                        .id("toggle-errors")
                        .px_2()
                        .py_px()
                        .rounded_sm()
                        .text_xs()
                        .cursor_pointer()
                        .when(show_errors_only, |el| {
                            el.bg(rgb(0x3d1f1f)).text_color(rgb(0xf87171))
                        })
                        .when(!show_errors_only, |el| {
                            el.text_color(rgb(0x6b7280))
                                .hover(|s| s.bg(rgb(0x21262d)).text_color(rgb(0xc9d1d9)))
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.show_errors_only = !this.show_errors_only;
                            cx.notify();
                        }))
                        .child("Errors only"),
                )
                .child(
                    div()
                        .id("copy-log")
                        .px_2()
                        .py_px()
                        .rounded_sm()
                        .text_xs()
                        .text_color(rgb(0x6b7280))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(0x21262d)).text_color(rgb(0xc9d1d9)))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(all_log_text.clone()));
                        }))
                        .child("Copy"),
                );

            div()
                .flex_1()
                .flex()
                .flex_col()
                .bg(rgb(0x0d1117))
                .child(toolbar)
                .child(
                    div()
                        .flex_1()
                        .relative()
                        .child(
                            div()
                                .id("log-output")
                                .absolute()
                                .inset_0()
                                .p_3()
                                .overflow_y_scroll()
                                .track_scroll(&scroll)
                                .children(log_lines),
                        )
                        .child(Scrollbar::vertical(&scroll).show(ScrollbarShow::Always)),
                )
                .into_any_element()
        };

        // ── Status bar ────────────────────────────────────────────────────────
        let active_memory: Vec<MemoryInfo> = if self.tabs.is_empty() {
            vec![]
        } else {
            self.tabs[active_tab].memory.clone()
        };

        let status_bar = div()
            .flex()
            .items_center()
            .gap_3()
            .px_3()
            .h(px(24.))
            .bg(rgb(0x010409))
            .border_t_1()
            .border_color(rgb(0x21262d))
            // USB device status (mirrors sidebar dot)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(div().size(px(6.)).rounded_full().bg(dev_dot))
                    .child(div().text_xs().text_color(rgb(0x6b7280)).child(dev_label)),
            )
            // Divider
            .child(div().w_px().h(px(12.)).bg(rgb(0x21262d)))
            // Task counts
            .when(n_running > 0, |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(div().size(px(6.)).rounded_full().bg(rgb(0xfbbf24)))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(0x8b949e))
                                .child(format!("{} running", n_running)),
                        ),
                )
            })
            .when(n_failed > 0, |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(div().size(px(6.)).rounded_full().bg(rgb(0xf87171)))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(0x8b949e))
                                .child(format!("{} failed", n_failed)),
                        ),
                )
            })
            .when(n_ok > 0, |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(div().size(px(6.)).rounded_full().bg(rgb(0x34d399)))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(0x8b949e))
                                .child(format!("{} done", n_ok)),
                        ),
                )
            })
            .when(self.tabs.is_empty(), |el| {
                el.child(div().text_xs().text_color(rgb(0x484f58)).child("Ready"))
            })
            // Spacer
            .child(div().flex_1())
            // CPU load bars (right side)
            .children({
                let mut cpu_els: Vec<AnyElement> = Vec::new();
                if let Some(ref cpu) = self.device_telemetry {
                    for (label, pct) in [("C0", cpu.cpu0_pct), ("C1", cpu.cpu1_pct)] {
                        let p = pct.clamp(0.0, 100.0);
                        let bar_color = if p > 85.0 {
                            rgb(0xf87171)
                        } else if p > 60.0 {
                            rgb(0xfbbf24)
                        } else {
                            rgb(0x34d399)
                        };
                        cpu_els.push(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(div().text_xs().text_color(rgb(0x484f58)).child(label))
                                .child(
                                    div()
                                        .w(px(40.))
                                        .h(px(4.))
                                        .rounded_full()
                                        .bg(rgb(0x21262d))
                                        .child(
                                            div()
                                                .h_full()
                                                .rounded_full()
                                                .bg(bar_color)
                                                .w(px(40.0 * p / 100.0)),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(0x6b7280))
                                        .child(format!("{:.0}%", p)),
                                )
                                .into_any_element(),
                        );
                    }
                    if !active_memory.is_empty() {
                        cpu_els.push(div().w_px().h(px(12.)).bg(rgb(0x21262d)).into_any_element());
                    }
                }
                cpu_els
            })
            // Memory bars (right side)
            .children(active_memory.iter().map(|r| {
                let pct = (r.used as f64 / r.total as f64).clamp(0.0, 1.0);
                let pct_str = format!("{:.1}%", pct * 100.0);
                let bar_color = if pct > 0.85 {
                    rgb(0xf87171)
                } else if pct > 0.60 {
                    rgb(0xfbbf24)
                } else {
                    rgb(0x1f6feb)
                };
                let display_name: &'static str = match r.name.as_str() {
                    "PERSISTENT_FLASH" => "STORAGE",
                    "BOOT_CONFIG" => "BOOT",
                    "FLASH" => "FLASH",
                    "RAM" => "RAM",
                    _ => "MEM",
                };
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(0x484f58))
                            .child(display_name),
                    )
                    .child(
                        div()
                            .w(px(48.))
                            .h(px(4.))
                            .rounded_full()
                            .bg(rgb(0x21262d))
                            .child(
                                div()
                                    .h_full()
                                    .rounded_full()
                                    .bg(bar_color)
                                    .w(px((48.0 * pct) as f32)),
                            ),
                    )
                    .child(div().text_xs().text_color(rgb(0x6b7280)).child(pct_str))
            }));

        // ── Root ──────────────────────────────────────────────────────────────
        div()
            .flex()
            .flex_col()
            .flex_1()
            .child(
                div().flex().flex_1().child(sidebar).child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .child(tab_bar)
                        .child(log_area),
                ),
            )
            .child(status_bar)
    }
}
