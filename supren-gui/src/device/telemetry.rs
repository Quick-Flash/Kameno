/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Telemetry and task-statistics responses.

use supren_protocol::body::{DoneBody, Items, TaskStatBody, ValueBody, decode_body};
use supren_protocol::messages::MessageType;

use super::Frame;

// Must match supren/src/protocol_handler.rs.
const ID_UPTIME_MS: u16 = 0x8001;
const ID_FRAME_COUNT: u16 = 0x8002;
const ID_CPU0_LOAD_X10: u16 = 0x8005;
const ID_CPU1_LOAD_X10: u16 = 0x8006;
const ID_SCHEDULER0_X10: u16 = 0x8007;
const ID_SCHEDULER1_X10: u16 = 0x8008;

/// One telemetry snapshot. Loads are percent of the core, total (tasks plus
/// scheduler); `scheduler` is the scheduler's own part of it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Telemetry {
    pub uptime_ms: u32,
    pub frame_count: u32,
    pub load: [f32; 2],
    pub scheduler: [f32; 2],
}

/// Per-task counters since boot. `core` is the core that last polled it.
#[derive(Clone, Debug, PartialEq)]
pub struct TaskStat {
    pub name: String,
    pub core: u8,
    pub cpu_pct: f32,
    pub run_count: u32,
    pub missed_deadlines: u32,
    pub max_poll_ticks: u32,
}

/// A response ends at `GetAllDone`, or at any frame that is neither data nor done.
pub fn is_done(frame: &Frame) -> bool {
    frame.msg_type != MessageType::ValueChunk as u8
        && frame.msg_type != MessageType::TaskStatFrame as u8
}

/// Decodes a complete `GetAllTelemetryReq` response. A short or malformed
/// response gives `None`, so the caller keeps its last good snapshot.
pub fn parse_telemetry(frames: &[Frame]) -> Option<Telemetry> {
    let (done, chunks) = frames.split_last()?;
    let done: DoneBody =
        (done.msg_type == MessageType::GetAllDone as u8).then(|| decode_body(&done.payload))??;
    let mut data = Telemetry::default();
    let mut count = 0;
    for chunk in chunks {
        if chunk.msg_type != MessageType::ValueChunk as u8 {
            return None;
        }
        let mut items = Items::<ValueBody>::new(&chunk.payload);
        for item in items.by_ref() {
            count += 1;
            let &[a, b, c, d] = item.value else {
                return None;
            };
            let raw = u32::from_le_bytes([a, b, c, d]);
            let pct = raw as f32 / 10.0;
            match item.id {
                ID_UPTIME_MS => data.uptime_ms = raw,
                ID_FRAME_COUNT => data.frame_count = raw,
                ID_CPU0_LOAD_X10 => data.load[0] = pct,
                ID_CPU1_LOAD_X10 => data.load[1] = pct,
                ID_SCHEDULER0_X10 => data.scheduler[0] = pct,
                ID_SCHEDULER1_X10 => data.scheduler[1] = pct,
                _ => {}
            }
        }
        if items.is_malformed() {
            return None;
        }
    }
    (usize::from(done.total_count) == count).then_some(data)
}

/// Decodes a complete `GetTaskStatsReq` response.
pub fn parse_tasks(frames: &[Frame]) -> Option<Vec<TaskStat>> {
    let (done, stats) = frames.split_last()?;
    let done: DoneBody =
        (done.msg_type == MessageType::GetAllDone as u8).then(|| decode_body(&done.payload))??;
    let tasks = stats
        .iter()
        .map(|frame| {
            let body: TaskStatBody = (frame.msg_type == MessageType::TaskStatFrame as u8)
                .then(|| decode_body(&frame.payload))??;
            Some(TaskStat {
                name: String::from_utf8_lossy(body.name).into_owned(),
                core: body.core,
                cpu_pct: body.cpu_x10 as f32 / 10.0,
                run_count: body.run_count,
                missed_deadlines: body.missed_deadlines,
                max_poll_ticks: body.max_poll_ticks,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    (usize::from(done.total_count) == tasks.len()).then_some(tasks)
}
