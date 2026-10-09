/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::mpsc;
use std::time::Duration;

use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, *};

use super::telemetry::{
    DeviceTelemetry, TaskStat, check_connection, request_task_stats, request_telemetry,
};
use super::{BuildPanel, SERIAL_BAUD_RATE};

pub enum TelemetryStatus {
    Connecting,
    Live,
    Disconnected,
}

pub enum TelemetryMsg {
    Update {
        data: DeviceTelemetry,
        fps: f32,
        tasks: Vec<TaskStat>,
    },
    Disconnected,
}

pub struct TelemetryPanelState {
    pub status: TelemetryStatus,
    pub latest: DeviceTelemetry,
    pub fps: f32,
    pub tasks: Vec<TaskStat>,
    pub stop_tx: mpsc::SyncSender<()>,
}

pub fn open_telemetry_panel(panel: &mut BuildPanel, cx: &mut Context<BuildPanel>) {
    if panel.telemetry_panel.is_some() {
        // Toggle off
        close_telemetry_panel(panel);
        cx.notify();
        return;
    }
    // See files_panel::open_files_panel's identical check: avoids racing
    // the background telemetry poller's actual serial I/O with a brand new
    // connection on the same physical USB port.
    if panel.telemetry_poll_in_flight {
        return;
    }

    // Mutually exclusive with monitor, settings, and files.
    if let Some(tx) = panel.monitor_stop_tx.take() {
        let _ = tx.try_send(());
    }
    panel.settings = None;
    super::files_panel::close_files_panel(panel);

    let port_name = match &panel.device_status {
        super::DeviceStatus::Connected(p) => p.clone(),
        _ => return,
    };

    let (msg_tx, msg_rx) = mpsc::channel::<TelemetryMsg>();
    let (stop_tx, stop_rx) = mpsc::sync_channel::<()>(1);

    panel.telemetry_panel = Some(TelemetryPanelState {
        status: TelemetryStatus::Connecting,
        latest: DeviceTelemetry::default(),
        fps: 0.0,
        tasks: vec![],
        stop_tx,
    });
    cx.notify();

    // Background thread: opens port once, polls every 1 s until stopped.
    std::thread::spawn(move || {
        let mut port = match serialport::new(&port_name, SERIAL_BAUD_RATE)
            .timeout(Duration::from_millis(500))
            .open()
        {
            Ok(p) => p,
            Err(_) => {
                let _ = msg_tx.send(TelemetryMsg::Disconnected);
                return;
            }
        };

        let mut reader = super::protocol_io::FrameReader::new();
        let mut seq = 0;
        if check_connection(&mut port, &mut reader, &mut seq).is_none() {
            let _ = msg_tx.send(TelemetryMsg::Disconnected);
            return;
        }

        let mut prev_frame_count: Option<u32> = None;

        loop {
            if stop_rx.try_recv().is_ok() {
                break;
            }

            if let Some(data) = request_telemetry(&mut port, &mut reader, &mut seq) {
                let fps = prev_frame_count
                    .map(|prev| data.frame_count.wrapping_sub(prev) as f32)
                    .unwrap_or(0.0);
                prev_frame_count = Some(data.frame_count);
                let tasks = request_task_stats(&mut port, &mut reader, &mut seq);
                if msg_tx
                    .send(TelemetryMsg::Update { data, fps, tasks })
                    .is_err()
                {
                    break;
                }
            }

            // Sleep 1 s, checking stop every 100 ms.
            for _ in 0..10 {
                if stop_rx.try_recv().is_ok() {
                    let _ = msg_tx.send(TelemetryMsg::Disconnected);
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }

        let _ = msg_tx.send(TelemetryMsg::Disconnected);
    });

    // GPUI async loop: drains the channel and updates panel state.
    cx.spawn(async move |this, cx| {
        loop {
            let msg = this
                .update(cx, |_, _| {})
                .ok()
                .and_then(|_| msg_rx.try_recv().ok());

            match msg {
                Some(TelemetryMsg::Update { data, fps, tasks }) => {
                    this.update(cx, |panel, cx| {
                        if let Some(state) = &mut panel.telemetry_panel {
                            state.latest = data;
                            state.fps = fps;
                            if !tasks.is_empty() {
                                state.tasks = tasks;
                            }
                            state.status = TelemetryStatus::Live;
                        }
                        cx.notify();
                    })
                    .ok();
                }
                Some(TelemetryMsg::Disconnected) => {
                    this.update(cx, |panel, cx| {
                        if let Some(state) = &mut panel.telemetry_panel {
                            state.status = TelemetryStatus::Disconnected;
                        }
                        cx.notify();
                    })
                    .ok();
                    break;
                }
                None => {
                    cx.background_spawn(async {
                        std::thread::sleep(Duration::from_millis(50));
                    })
                    .await;
                }
            }
        }
    })
    .detach();
}

pub fn close_telemetry_panel(panel: &mut BuildPanel) {
    if let Some(state) = panel.telemetry_panel.take() {
        let _ = state.stop_tx.try_send(());
    }
}

pub fn render_telemetry_content(
    panel: &mut BuildPanel,
    cx: &mut Context<BuildPanel>,
) -> AnyElement {
    let Some(state) = &panel.telemetry_panel else {
        return div().into_any_element();
    };

    let data = state.latest.clone();
    let fps = state.fps;
    let tasks = state.tasks.clone();
    let (dot_color, status_label) = match state.status {
        TelemetryStatus::Connecting => (rgb(0xfbbf24), "Connecting…"),
        TelemetryStatus::Live => (rgb(0x34d399), "Live"),
        TelemetryStatus::Disconnected => (rgb(0xf87171), "Disconnected"),
    };

    // Format uptime as H:MM:SS
    let s_total = data.uptime_ms / 1000;
    let uptime_str = format!(
        "{}:{:02}:{:02}",
        s_total / 3600,
        (s_total % 3600) / 60,
        s_total % 60
    );

    div()
        .flex_1()
        .flex()
        .flex_col()
        .bg(rgb(0x0d1117))
        // ── Header ──────────────────────────────────────────────────────────
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .h(px(36.))
                .bg(rgb(0x161b22))
                .border_b_1()
                .border_color(rgb(0x21262d))
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(0xc9d1d9))
                        .child("Device Telemetry"),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(div().size(px(6.)).rounded_full().bg(dot_color))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(0x6b7280))
                                .child(status_label),
                        ),
                )
                .child(
                    div()
                        .id("close-telemetry")
                        .ml_3()
                        .px_2()
                        .py_px()
                        .rounded_sm()
                        .text_xs()
                        .text_color(rgb(0x6b7280))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(0x21262d)).text_color(rgb(0xc9d1d9)))
                        .on_click(cx.listener(|this, _, _, cx| {
                            close_telemetry_panel(this);
                            cx.notify();
                        }))
                        .child("Close"),
                ),
        )
        // ── Content ──────────────────────────────────────────────────────────
        .child(
            div()
                .flex_1()
                .p_6()
                .flex()
                .flex_col()
                .gap_6()
                // ── System stats row ─────────────────────────────────────────
                .child(
                    div()
                        .flex()
                        .gap_4()
                        .child(stat_card("UPTIME", uptime_str))
                        .child(stat_card("FRAMES", format!("{}", data.frame_count)))
                        .child(stat_card("FPS", format!("{:.1}", fps))),
                )
                // ── CPU section ──────────────────────────────────────────────
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(div().text_xs().text_color(rgb(0x6b7280)).child("CPU LOAD"))
                        .child(cpu_bar_row("Core 0", data.cpu0_pct))
                        .child(cpu_bar_row("Core 1", data.cpu1_pct))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(0x6b7280))
                                .pt_2()
                                .child("SCHEDULER OVERHEAD"),
                        )
                        .child(cpu_bar_row("Sched 0", data.scheduler0_overhead_pct))
                        .child(cpu_bar_row("Sched 1", data.scheduler1_overhead_pct)),
                )
                // ── Per-task breakdown ───────────────────────────────────────
                .when(!tasks.is_empty(), |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .child(div().text_xs().text_color(rgb(0x6b7280)).child("TASKS"))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(0x484f58))
                                            .child(format!("{} tasks", tasks.len())),
                                    ),
                            )
                            .children(tasks.into_iter().map(|t| {
                                task_bar_row(
                                    t.name,
                                    t.cpu_pct,
                                    t.run_count,
                                    t.missed_deadlines,
                                    t.max_lateness_ticks,
                                    t.max_poll_ticks,
                                )
                            })),
                    )
                }),
        )
        .into_any_element()
}

fn stat_card(label: &'static str, value: impl Into<SharedString>) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .p_3()
        .rounded_md()
        .bg(rgb(0x161b22))
        .border_1()
        .border_color(rgb(0x21262d))
        .min_w(px(120.))
        .child(div().text_xs().text_color(rgb(0x6b7280)).child(label))
        .child(
            div()
                .text_lg()
                .font_family("monospace")
                .text_color(rgb(0xc9d1d9))
                .child(value.into()),
        )
}

fn task_bar_row(
    label: String,
    pct: f32,
    run_count: u32,
    missed_deadlines: u32,
    max_lateness_ticks: u32,
    max_poll_ticks: u32,
) -> impl IntoElement {
    let p = pct.clamp(0.0, 100.0);
    let bar_color = if p > 85.0 {
        rgb(0xf87171)
    } else if p > 60.0 {
        rgb(0xfbbf24)
    } else {
        rgb(0x22d3ee)
    };
    div()
        .flex()
        .items_center()
        .gap_3()
        .child(
            div()
                .w(px(160.))
                .text_xs()
                .text_color(rgb(0x8b949e))
                .font_family("monospace")
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .h(px(6.))
                .rounded_full()
                .bg(rgb(0x21262d))
                .child(
                    div()
                        .h_full()
                        .rounded_full()
                        .bg(bar_color)
                        .w(relative(p / 100.0)),
                ),
        )
        .child(
            div()
                .w(px(48.))
                .text_right()
                .text_xs()
                .font_family("monospace")
                .text_color(rgb(0xc9d1d9))
                .child(format!("{:.1}%", p)),
        )
        .child(
            div()
                .w(px(210.))
                .text_right()
                .text_xs()
                .font_family("monospace")
                .text_color(rgb(0x484f58))
                .child(format!(
                    "×{} m{} late:{}t poll:{}t",
                    run_count, missed_deadlines, max_lateness_ticks, max_poll_ticks
                )),
        )
}

fn cpu_bar_row(label: &'static str, pct: f32) -> impl IntoElement {
    let p = pct.clamp(0.0, 100.0);
    let bar_color = if p > 85.0 {
        rgb(0xf87171)
    } else if p > 60.0 {
        rgb(0xfbbf24)
    } else {
        rgb(0x34d399)
    };
    div()
        .flex()
        .items_center()
        .gap_3()
        .child(
            div()
                .w(px(56.))
                .text_sm()
                .text_color(rgb(0x8b949e))
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .h(px(8.))
                .rounded_full()
                .bg(rgb(0x21262d))
                .child(
                    div()
                        .h_full()
                        .rounded_full()
                        .bg(bar_color)
                        .w(relative(p / 100.0)),
                ),
        )
        .child(
            div()
                .w(px(48.))
                .text_right()
                .text_sm()
                .font_family("monospace")
                .text_color(rgb(0xc9d1d9))
                .child(format!("{:.1}%", p)),
        )
}
