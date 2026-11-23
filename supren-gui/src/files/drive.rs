/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Uploads through USB drive mode: the radio's SD card as a drive on this
//! computer (Linux, through udisks).
//!
//! Uploads queue on one worker. The radio enters drive mode once for
//! everything queued, including uploads added while it copies, and leaves
//! when the queue is empty.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use crate::device::Device;

/// How long the worker keeps the card mounted for another upload to arrive.
const LINGER: Duration = Duration::from_millis(1500);

/// Files to copy into `dir` on the card.
pub struct Job {
    pub id: u64,
    pub dir: String,
    pub paths: Vec<PathBuf>,
}

/// What the worker reports about one job.
pub enum Update {
    Progress {
        detail: String,
        progress: Option<f32>,
    },
    Done(usize),
    Failed(String),
}

/// The card's partition, found by the SCSI identity the firmware reports
/// (vendor `Supren`, product `SD Card`).
fn partition() -> Option<PathBuf> {
    let by_id = std::fs::read_dir("/dev/disk/by-id").ok()?;
    let mut disk = None;
    for entry in by_id.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("usb-Supren_SD_Card") {
            continue;
        }
        let target = std::fs::canonicalize(entry.path()).ok()?;
        if name.ends_with("-part1") {
            return Some(target);
        }
        disk = Some(target);
    }
    disk
}

fn mount_point(device: &Path) -> Option<PathBuf> {
    let mounts = std::fs::read_to_string("/proc/mounts").ok()?;
    mounts.lines().find_map(|line| {
        let mut fields = line.split_whitespace();
        let source = fields.next()?;
        let target = fields.next()?;
        (Path::new(source) == device).then(|| PathBuf::from(target.replace("\\040", " ")))
    })
}

fn udisks(args: &[&str]) -> Result<String, String> {
    let out = Command::new("udisksctl")
        .args(args)
        .arg("--no-user-interaction")
        .output()
        .map_err(|e| format!("Cannot run udisksctl: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Waits for the card to appear and returns its partition and mount point,
/// mounting it if the desktop has not.
fn wait_for_mount(timeout: Duration) -> Result<(PathBuf, PathBuf), String> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if let Some(part) = partition() {
            if let Some(at) = mount_point(&part) {
                return Ok((part, at));
            }
            let device = part.to_string_lossy().into_owned();
            if udisks(&["mount", "-b", &device]).is_ok()
                && let Some(at) = mount_point(&part)
            {
                return Ok((part, at));
            }
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    Err("The SD card did not appear as a drive on this computer".into())
}

fn progress(report: &dyn Fn(u64, Update), id: u64, detail: String, progress: Option<f32>) {
    report(id, Update::Progress { detail, progress });
}

/// Reads a job's files, converting MP3s to WAV.
fn prepare(job: &Job, report: &dyn Fn(u64, Update)) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut files = Vec::new();
    for path in &job.paths {
        let name = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("mp3"))
        {
            progress(report, job.id, format!("Converting {name} to WAV"), None);
            let wav = crate::audio::convert_mp3_to_wav(path)?;
            files.push((wav.file_name, wav.bytes));
        } else {
            let bytes = std::fs::read(path).map_err(|e| format!("Cannot read {name}: {e}"))?;
            files.push((name, bytes));
        }
    }
    Ok(files)
}

fn copy(
    mount: &Path,
    job: &Job,
    files: Vec<(String, Vec<u8>)>,
    report: &dyn Fn(u64, Update),
) -> Result<usize, String> {
    let target = mount.join(&job.dir);
    let total = files.len();
    for (done, (name, bytes)) in files.into_iter().enumerate() {
        let share = done as f32 / total.max(1) as f32;
        progress(report, job.id, format!("Copying {name}"), Some(share));
        let write = || -> std::io::Result<()> {
            use std::io::Write;
            let mut file = std::fs::File::create(target.join(&name))?;
            file.write_all(&bytes)?;
            file.sync_all()
        };
        write().map_err(|error| format!("Cannot write {name}: {error}"))?;
    }
    Ok(total)
}

/// Runs uploads until every sender is dropped.
pub fn worker(device: Device, jobs: Receiver<Job>, report: impl Fn(u64, Update)) {
    while let Ok(first) = jobs.recv() {
        let mut queue = VecDeque::from([first]);
        let mut mount: Option<(PathBuf, PathBuf)> = None;
        // Jobs copied in this session; they finish once the radio is back.
        let mut copied: Vec<(u64, usize)> = Vec::new();

        loop {
            queue.extend(jobs.try_iter());
            let Some(job) = queue.pop_front() else {
                match jobs.recv_timeout(LINGER) {
                    Ok(job) => {
                        queue.push_back(job);
                        continue;
                    }
                    Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => break,
                }
            };
            let files = match prepare(&job, &report) {
                Ok(files) => files,
                Err(message) => {
                    report(job.id, Update::Failed(message));
                    continue;
                }
            };
            if mount.is_none() {
                let detail = "Switching the radio to USB drive mode".to_string();
                progress(&report, job.id, detail, None);
                let entered = super::set_drive_mode(&device, true)
                    .and_then(|()| wait_for_mount(Duration::from_secs(30)));
                match entered {
                    Ok(found) => mount = Some(found),
                    Err(message) => {
                        report(job.id, Update::Failed(message.clone()));
                        for job in queue.drain(..).chain(jobs.try_iter()) {
                            report(job.id, Update::Failed(message.clone()));
                        }
                        break;
                    }
                }
            }
            let Some((_, at)) = &mount else { break };
            match copy(at, &job, files, &report) {
                Ok(count) => {
                    let detail = "Copied · finishing the queue".to_string();
                    progress(&report, job.id, detail, Some(1.0));
                    copied.push((job.id, count));
                }
                Err(message) => report(job.id, Update::Failed(message)),
            }
        }

        let Some((part, _)) = mount else { continue };
        // Unmounting flushes everything before the radio takes the card back.
        let unmounted = udisks(&["unmount", "-b", &part.to_string_lossy()])
            .map(|_| ())
            .map_err(|e| format!("Cannot unmount the card: {e}"));
        for (id, _) in &copied {
            progress(&report, *id, "Switching the radio back".into(), Some(1.0));
        }
        let back = switch_back(&device);
        for (id, count) in copied {
            match (&unmounted, &back) {
                (Ok(()), Ok(())) => report(id, Update::Done(count)),
                (Err(e), _) | (_, Err(e)) => report(id, Update::Failed(e.clone())),
            }
        }
    }
}

/// Leaves USB drive mode once the radio's serial port is back.
pub fn switch_back(device: &Device) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        // Requests fail at once while the radio is not connected.
        let attempt = device.request(
            supren_protocol::messages::MessageType::HelloReq,
            Vec::new(),
            Box::new(|_| true),
            Duration::from_secs(1),
        );
        if attempt.is_ok() {
            return super::set_drive_mode(device, false);
        }
        if Instant::now() >= deadline {
            return Err("The radio did not come back to leave USB drive mode".into());
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}
