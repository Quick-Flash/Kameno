/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::time::{Duration, Instant};
use supren_protocol::body::{DoneBody, Items, TaskStatBody, ValueBody, decode_body};

use super::protocol_io::{FrameReader, write_request};
use super::settings::protocol::check_hello;
use supren_protocol::messages::MessageType;

use super::SERIAL_BAUD_RATE;

// Must match protocol_handler.rs constants.
const TELEMETRY_ID_UPTIME_MS: u16 = 0x8001;
const TELEMETRY_ID_FRAME_COUNT: u16 = 0x8002;
const TELEMETRY_ID_CPU0_LOAD_X10: u16 = 0x8005;
const TELEMETRY_ID_CPU1_LOAD_X10: u16 = 0x8006;
const TELEMETRY_ID_SCHEDULER0_OVERHEAD_X10: u16 = 0x8007;
const TELEMETRY_ID_SCHEDULER1_OVERHEAD_X10: u16 = 0x8008;

#[derive(Clone, Debug, Default)]
pub struct TaskStat {
    pub name: String,
    pub cpu_pct: f32,
    pub run_count: u32,
    pub missed_deadlines: u32,
    pub max_lateness_ticks: u32,
    pub max_poll_ticks: u32,
}

#[derive(Clone, Debug, Default)]
pub struct DeviceTelemetry {
    pub uptime_ms: u32,
    pub frame_count: u32,
    pub cpu0_pct: f32,
    pub cpu1_pct: f32,
    /// Share of reporting period spent in core 0's scheduler dispatch.
    pub scheduler0_overhead_pct: f32,
    /// Share of reporting period spent in core 1's scheduler dispatch.
    pub scheduler1_overhead_pct: f32,
}

/// Open the port, send one `GetAllTelemetryReq`, read the response, close the
/// port. Returns `None` if the port is unavailable (another session owns it) or
/// the response times out. On timeout we return `None` rather than partial data
/// so the caller can keep the last good snapshot instead of showing zeros.
pub fn poll_telemetry_once(port_name: &str) -> Option<DeviceTelemetry> {
    let mut port = serialport::new(port_name, SERIAL_BAUD_RATE)
        .timeout(Duration::from_millis(200))
        .open()
        .ok()?;
    let mut reader = FrameReader::new();
    let mut seq = 0;
    check_connection(&mut port, &mut reader, &mut seq)?;
    request_telemetry(&mut port, &mut reader, &mut seq)
}

/// Enable the serial connection and validate Hello before polling telemetry.
pub fn check_connection(
    port: &mut Box<dyn serialport::SerialPort>,
    reader: &mut FrameReader,
    seq: &mut u8,
) -> Option<()> {
    port.write_data_terminal_ready(true).ok()?;
    let request_seq = write_request(port, seq, MessageType::HelloReq, &[]).ok()?;
    let frame = reader.read_matching(port, request_seq, Duration::from_millis(800), || false)?;
    if frame.msg_type != MessageType::HelloResp as u8 {
        return None;
    }
    check_hello(&frame.payload).ok()
}

/// Poll one complete telemetry snapshot on an already-open, validated connection.
pub fn request_telemetry(
    port: &mut Box<dyn serialport::SerialPort>,
    reader: &mut FrameReader,
    seq: &mut u8,
) -> Option<DeviceTelemetry> {
    let request_seq = write_request(port, seq, MessageType::GetAllTelemetryReq, &[]).ok()?;
    let deadline = Instant::now() + Duration::from_millis(800);
    let mut data = DeviceTelemetry::default();
    let mut count = 0;
    loop {
        let frame = reader.read_matching(
            port,
            request_seq,
            deadline.saturating_duration_since(Instant::now()),
            || false,
        )?;
        match MessageType::from_u8(frame.msg_type)? {
            MessageType::ValueChunk => count += parse_value_chunk(&frame.payload, &mut data)?,
            MessageType::GetAllDone => {
                let done: DoneBody = decode_body(&frame.payload)?;
                return (usize::from(done.total_count) == count).then_some(data);
            }
            _ => return None,
        }
    }
}

/// Collect complete task statistics; an invalid or incomplete stream keeps the previous snapshot.
pub fn request_task_stats(
    port: &mut Box<dyn serialport::SerialPort>,
    reader: &mut FrameReader,
    seq: &mut u8,
) -> Vec<TaskStat> {
    read_task_stats(port, reader, seq).unwrap_or_default()
}

fn read_task_stats(
    port: &mut Box<dyn serialport::SerialPort>,
    reader: &mut FrameReader,
    seq: &mut u8,
) -> Option<Vec<TaskStat>> {
    let request_seq = write_request(port, seq, MessageType::GetTaskStatsReq, &[]).ok()?;
    let deadline = Instant::now() + Duration::from_millis(800);
    let mut tasks = Vec::new();
    loop {
        let frame = reader.read_matching(
            port,
            request_seq,
            deadline.saturating_duration_since(Instant::now()),
            || false,
        )?;
        match MessageType::from_u8(frame.msg_type)? {
            MessageType::TaskStatFrame => tasks.push(parse_task_stat_frame(&frame.payload)?),
            MessageType::GetAllDone => {
                let done: DoneBody = decode_body(&frame.payload)?;
                return (usize::from(done.total_count) == tasks.len()).then_some(tasks);
            }
            _ => return None,
        }
    }
}

// Task CPU aggregates span cores; `core` is only the last-polled core.
fn parse_task_stat_frame(payload: &[u8]) -> Option<TaskStat> {
    let body: TaskStatBody = decode_body(payload)?;
    Some(TaskStat {
        cpu_pct: body.cpu_x10 as f32 / 10.0,
        run_count: body.run_count,
        missed_deadlines: body.missed_deadlines,
        max_lateness_ticks: body.max_lateness_ticks,
        max_poll_ticks: body.max_poll_ticks,
        name: String::from_utf8_lossy(body.name).into_owned(),
    })
}

// ValueChunk payload: `ValueBody` items back to back (see `supren_protocol::body`).
fn parse_value_chunk(payload: &[u8], data: &mut DeviceTelemetry) -> Option<usize> {
    let mut items = Items::<ValueBody>::new(payload);
    let mut count = 0;
    for item in items.by_ref() {
        count += 1;
        let id = item.id;
        let &[a, b, c, d] = item.value else {
            return None;
        };
        let raw = u32::from_le_bytes([a, b, c, d]);
        match id {
            TELEMETRY_ID_UPTIME_MS => data.uptime_ms = raw,
            TELEMETRY_ID_FRAME_COUNT => data.frame_count = raw,
            TELEMETRY_ID_CPU0_LOAD_X10 => data.cpu0_pct = raw as f32 / 10.0,
            TELEMETRY_ID_CPU1_LOAD_X10 => data.cpu1_pct = raw as f32 / 10.0,
            TELEMETRY_ID_SCHEDULER0_OVERHEAD_X10 => {
                data.scheduler0_overhead_pct = raw as f32 / 10.0
            }
            TELEMETRY_ID_SCHEDULER1_OVERHEAD_X10 => {
                data.scheduler1_overhead_pct = raw as f32 / 10.0
            }
            _ => {}
        }
    }
    (!items.is_malformed()).then_some(count)
}
