/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! App-wide state, fed by the device service.

use std::collections::HashMap;
use std::time::Instant;

use zgui::prelude::*;

use crate::device::{Device, Event, LogLine, LogSource, Status, TaskStat, Telemetry};

/// The views in the sidebar, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    Dashboard,
    Settings,
    Files,
    Logs,
    Build,
}

impl Page {
    pub const ALL: [Page; 5] = [
        Page::Dashboard,
        Page::Settings,
        Page::Files,
        Page::Logs,
        Page::Build,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Page::Dashboard => "Dashboard",
            Page::Settings => "Settings",
            Page::Files => "Files",
            Page::Logs => "Logs",
            Page::Build => "Build",
        }
    }
}

/// Telemetry history kept for the charts: five minutes at two samples a second.
pub const HISTORY_LEN: usize = 600;
/// Log lines kept in memory.
pub const LOG_LIMIT: usize = 50_000;

/// One point of the CPU chart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// Device uptime in seconds.
    pub t: f32,
    pub load: [f32; 2],
    pub scheduler: [f32; 2],
}

/// The latest telemetry plus rates derived from the previous snapshot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Live {
    pub data: Telemetry,
    /// Display frames per second, once two snapshots exist.
    pub fps: Option<f32>,
}

/// One task with rates derived between two polls.
#[derive(Clone, Debug, PartialEq)]
pub struct TaskRow {
    pub name: String,
    pub core: u8,
    pub cpu_pct: f32,
    pub wakes_per_s: Option<f32>,
    /// Longest single poll since boot, in microseconds (1 MHz embassy tick).
    pub max_poll_us: u32,
    pub missed_deadlines: u32,
}

#[derive(Clone, Copy)]
pub struct AppState {
    pub page: RwSignal<Page>,
    pub status: RwSignal<Status>,
    pub live: RwSignal<Option<Live>>,
    pub history: RwSignal<Vec<Sample>>,
    pub tasks: RwSignal<Vec<TaskRow>>,
    pub logs: RwSignal<Vec<LogLine>>,
    pub log_source: RwSignal<Option<LogSource>>,
    pub device: StoredValue<Device>,
    /// Previous task counters, for rates.
    previous_tasks: StoredValue<Option<(Instant, HashMap<String, u32>)>>,
}

impl AppState {
    /// Creates the state and starts the service that feeds it. Call on the UI thread.
    pub fn new(start: crate::Start) -> Self {
        let page = RwSignal::new(Page::Dashboard);
        let status = RwSignal::new(Status::NotFound);
        let live = RwSignal::new(None);
        let history = RwSignal::new(Vec::with_capacity(HISTORY_LEN));
        let tasks = RwSignal::new(Vec::new());
        let logs = RwSignal::new(Vec::new());
        let log_source = RwSignal::new(None);
        let previous_tasks = StoredValue::new(None);

        // The device handle is stored after the service starts, but the
        // service only reaches the state through posted closures, which run
        // on this thread after `new` returns.
        let ui = ui();
        let cell = std::sync::Arc::new(std::sync::OnceLock::<AppState>::new());
        let events = {
            let cell = cell.clone();
            move |event: Event| {
                let cell = cell.clone();
                ui.post(move || {
                    // Events still queued when the window closes arrive after
                    // the state is gone.
                    if let Some(state) = cell.get()
                        && !state.previous_tasks.is_disposed()
                    {
                        state.apply(event);
                    }
                });
            }
        };
        let device = StoredValue::new(start(Box::new(events)));
        let state = Self {
            page,
            status,
            live,
            history,
            tasks,
            logs,
            log_source,
            device,
            previous_tasks,
        };
        let _ = cell.set(state);
        state
    }

    pub fn device(&self) -> Device {
        self.device.get_value()
    }

    fn apply(&self, event: Event) {
        match event {
            Event::Status(status) => {
                if !matches!(status, Status::Connected { .. }) {
                    self.live.set(None);
                    self.tasks.set(Vec::new());
                    self.previous_tasks.set_value(None);
                }
                self.status.set(status);
            }
            Event::Telemetry(data) => self.telemetry(data),
            Event::Tasks(tasks) => self.task_stats(tasks),
            Event::Logs(lines) => self.logs.update(|logs| {
                logs.extend(lines);
                if logs.len() > LOG_LIMIT {
                    let excess = logs.len() - LOG_LIMIT;
                    logs.drain(..excess);
                }
            }),
            Event::LogSource(source) => self.log_source.set(Some(source)),
        }
    }

    fn telemetry(&self, data: Telemetry) {
        let previous = self.live.get_untracked();
        let fps = previous.and_then(|p| {
            let dt = data.uptime_ms.checked_sub(p.data.uptime_ms)?;
            let frames = data.frame_count.checked_sub(p.data.frame_count)?;
            (dt > 0).then(|| frames as f32 * 1000.0 / dt as f32)
        });
        // A reboot restarts uptime: start the chart again.
        if previous.is_some_and(|p| data.uptime_ms < p.data.uptime_ms) {
            self.history.update(Vec::clear);
        }
        self.live.set(Some(Live { data, fps }));
        self.history.update(|history| {
            if history.len() == HISTORY_LEN {
                history.remove(0);
            }
            history.push(Sample {
                t: data.uptime_ms as f32 / 1000.0,
                load: data.load,
                scheduler: data.scheduler,
            });
        });
    }

    fn task_stats(&self, stats: Vec<TaskStat>) {
        let now = Instant::now();
        let previous = self.previous_tasks.get_value();
        let mut rows: Vec<TaskRow> = stats
            .iter()
            .map(|stat| {
                let wakes_per_s = previous.as_ref().and_then(|(at, counts)| {
                    let before = *counts.get(&stat.name)?;
                    let runs = stat.run_count.checked_sub(before)?;
                    let dt = now.duration_since(*at).as_secs_f32();
                    (dt > 0.0).then(|| runs as f32 / dt)
                });
                TaskRow {
                    name: stat.name.clone(),
                    core: stat.core,
                    cpu_pct: stat.cpu_pct,
                    wakes_per_s,
                    max_poll_us: stat.max_poll_ticks,
                    missed_deadlines: stat.missed_deadlines,
                }
            })
            .collect();
        rows.sort_by(|a, b| b.cpu_pct.total_cmp(&a.cpu_pct));
        self.previous_tasks.set_value(Some((
            now,
            stats.into_iter().map(|s| (s.name, s.run_count)).collect(),
        )));
        self.tasks.set(rows);
    }
}
