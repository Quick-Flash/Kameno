/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `cargo xtask` jobs: each runs in a terminal, and its output is also read
//! for stages and diagnostics.

pub mod output;
mod transport;

use std::time::{Duration, Instant};

use zgui::prelude::*;
use zgui::reactive::LocalStorage;
use zgui_terminal::TerminalSession;
use zgui_terminal::transport::TerminalSize;

use output::Output;
pub use output::Stage;

/// Jobs kept in the history, including finished ones.
const KEEP: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Debug,
    Release,
}

/// Where firmware logs go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Logs {
    Off,
    Usb,
    Rtt,
}

/// What to run.
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub title: String,
    /// `cargo xtask` subcommand.
    pub command: &'static str,
    pub logs: Logs,
    /// The stages to track, in order; empty for jobs without stages.
    pub stages: Vec<Stage>,
}

impl Spec {
    pub fn firmware(profile: Profile, logs: Logs, flash: bool, clean: bool) -> Self {
        use Profile::{Debug, Release};
        let command = match (clean, profile, flash) {
            (false, Debug, false) => "build-debug",
            (false, Release, false) => "build-release",
            (false, Debug, true) => "build-debug-deploy",
            (false, Release, true) => "build-release-deploy",
            (true, Debug, false) => "clean-build-debug",
            (true, Release, false) => "clean-build-release",
            (true, Debug, true) => "clean-build-debug-deploy",
            (true, Release, true) => "clean-build-release-deploy",
        };
        let mut stages = vec![Stage::Compile, Stage::Uf2];
        if flash {
            stages.extend([Stage::Flash, Stage::Reconnect]);
        }
        let profile = match profile {
            Debug => "debug",
            Release => "release",
        };
        let logs_label = match logs {
            Logs::Off => "",
            Logs::Usb => " · logs over USB",
            Logs::Rtt => " · logs over RTT",
        };
        let action = if flash { "Build & Flash" } else { "Build" };
        Self {
            title: format!("{action} · {profile}{logs_label}"),
            command,
            logs,
            stages,
        }
    }

    pub fn flash_last() -> Self {
        Self {
            title: "Flash last build".into(),
            command: "deploy",
            logs: Logs::Off,
            stages: vec![Stage::Flash, Stage::Reconnect],
        }
    }

    pub fn task(title: &str, command: &'static str) -> Self {
        Self {
            title: title.into(),
            command,
            logs: Logs::Off,
            stages: Vec::new(),
        }
    }

    /// Whether this job leaves a new firmware image behind.
    pub fn builds_firmware(&self) -> bool {
        self.stages.contains(&Stage::Uf2)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Running,
    Succeeded,
    Failed(Option<i32>),
    Cancelled,
}

/// One run of `cargo xtask`.
#[derive(Clone)]
pub struct Job {
    pub id: u64,
    pub spec: Spec,
    pub started: Instant,
    pub outcome: RwSignal<Outcome>,
    pub ended: RwSignal<Option<Duration>>,
    pub output: RwSignal<Output>,
    pub session: TerminalSession,
    killer: std::sync::Arc<
        std::sync::Mutex<Box<dyn zgui_terminal::portable_pty::ChildKiller + Send + Sync>>,
    >,
}

impl Job {
    pub fn cancel(&self) {
        if self.outcome.get_untracked() == Outcome::Running {
            if let Ok(mut killer) = self.killer.lock() {
                let _ = killer.kill();
            }
            self.outcome.set(Outcome::Cancelled);
        }
    }

    /// Time since the start, or the run's length once it ended.
    pub fn elapsed(&self) -> Duration {
        self.ended.get().unwrap_or_else(|| self.started.elapsed())
    }
}

/// All jobs, newest first, plus which one the Build page shows.
#[derive(Clone, Copy)]
pub struct Jobs {
    pub list: RwSignal<Vec<Job>, LocalStorage>,
    pub selected: RwSignal<Option<u64>>,
    /// Bumped when a firmware build finishes, so its readers reload.
    pub firmware_built: RwSignal<u64>,
    next_id: StoredValue<u64>,
}

impl Jobs {
    pub fn new() -> Self {
        Self {
            list: RwSignal::new_local(Vec::new()),
            selected: RwSignal::new(None),
            firmware_built: RwSignal::new(0),
            next_id: StoredValue::new(1),
        }
    }

    pub fn running(&self) -> usize {
        self.list.with(|jobs| {
            jobs.iter()
                .filter(|j| j.outcome.get() == Outcome::Running)
                .count()
        })
    }

    pub fn selected_job(&self) -> Option<Job> {
        let id = self.selected.get()?;
        self.list
            .with(|jobs| jobs.iter().find(|j| j.id == id).cloned())
    }

    /// Starts `spec` and shows it. Errors when the process cannot start.
    pub fn start(&self, spec: Spec) -> Result<(), String> {
        let id = self.next_id.get_value();
        self.next_id.set_value(id + 1);

        let output = RwSignal::new(Output::new(&spec.stages));
        let outcome = RwSignal::new(Outcome::Running);
        let ended = RwSignal::new(None);
        let started = Instant::now();
        let firmware_built = self.firmware_built;
        let builds_firmware = spec.builds_firmware();

        let ui = ui();
        let tap = {
            let ui = ui.clone();
            move |bytes: Vec<u8>| ui.post(move || output.update(|o| o.feed(&bytes)))
        };
        let exit = move |code: Option<i32>| {
            ui.post(move || {
                ended.set(Some(started.elapsed()));
                if outcome.get_untracked() == Outcome::Running {
                    let success = code == Some(0);
                    outcome.set(if success {
                        Outcome::Succeeded
                    } else {
                        Outcome::Failed(code)
                    });
                    output.update(|o| o.finish(success));
                    if success && builds_firmware {
                        firmware_built.update(|n| *n += 1);
                    }
                }
            });
        };

        let mut command = zgui_terminal::portable_pty::CommandBuilder::new("cargo");
        command.args(["xtask", spec.command]);
        command.cwd(crate::project_root());
        command.env("TERM", "xterm-256color");
        command.env("COLORTERM", "truecolor");
        match spec.logs {
            Logs::Off => {}
            Logs::Usb => command.env("SUPREN_DEFMT_TRANSPORT", "defmt-over-usb"),
            Logs::Rtt => command.env("SUPREN_DEFMT_TRANSPORT", "defmt-rtt"),
        }
        let (pty, killer) = transport::JobPty::spawn(command, tap, exit)?;
        let session = TerminalSession::start(
            Box::new(pty),
            terminal_config(),
            TerminalSize {
                columns: 120,
                lines: 32,
                cell_width: 8,
                cell_height: 17,
            },
        )
        .map_err(|e| e.to_string())?;

        let job = Job {
            id,
            spec,
            started,
            outcome,
            ended,
            output,
            session,
            killer: std::sync::Arc::new(std::sync::Mutex::new(killer)),
        };
        self.list.update(|jobs| {
            jobs.insert(0, job);
            // Drop the oldest finished jobs beyond the limit.
            while jobs.len() > KEEP {
                let Some(index) = jobs
                    .iter()
                    .rposition(|j| j.outcome.get_untracked() != Outcome::Running)
                else {
                    break;
                };
                jobs.remove(index);
            }
        });
        self.selected.set(Some(id));
        Ok(())
    }

    pub fn cancel(&self, id: u64) {
        let job = self
            .list
            .with_untracked(|jobs| jobs.iter().find(|j| j.id == id).cloned());
        if let Some(job) = job {
            job.cancel();
        }
    }

    /// Called when the radio connects; completes a waiting Reconnect stage.
    pub fn radio_connected(&self) {
        self.list.with_untracked(|jobs| {
            for job in jobs {
                job.output.update(|o| o.reconnected());
            }
        });
    }
}

pub fn terminal_config() -> zgui_terminal::TerminalConfig {
    zgui_terminal::TerminalConfig {
        font_family: vec![
            "JetBrains Mono".into(),
            "DejaVu Sans Mono".into(),
            "monospace".into(),
        ],
        font_size: 13.0,
        line_height: 1.25,
        padding: 12.0,
        scrollback: 20_000,
        copy_on_select: false,
        ..zgui_terminal::TerminalConfig::default()
    }
}
