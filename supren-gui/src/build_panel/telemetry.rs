/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::io::Write;
use std::time::{Duration, Instant};

use supren_protocol::frame::{CobsDecoder, Frame, MAX_FRAME_SIZE, decode_frame, encode_frame};
use supren_protocol::messages::MessageType;

const MSG_GET_TASK_STATS_REQ: u8 = 0xC0;
const MSG_TASK_STAT_FRAME: u8 = 0xC1;

// Must match protocol_handler.rs constants.
const TELEMETRY_ID_UPTIME_MS: u16 = 0x8001;
const TELEMETRY_ID_FRAME_COUNT: u16 = 0x8002;
const TELEMETRY_ID_CRASH_COUNT: u16 = 0x8003;
const TELEMETRY_ID_CRASH_INFO: u16 = 0x8004;
const TELEMETRY_ID_CPU0_LOAD_X10: u16 = 0x8005;
const TELEMETRY_ID_CPU1_LOAD_X10: u16 = 0x8006;

#[derive(Clone, Debug, Default)]
pub struct TaskStat {
    pub core: u8,
    pub name: String,
    pub cpu_pct: f32,
    pub run_count: u32,
}

#[derive(Clone, Debug, Default)]
pub struct DeviceTelemetry {
    pub uptime_ms: u32,
    pub frame_count: u32,
    pub crash_count: u32,
    pub crash_info: u32,
    pub cpu0_pct: f32,
    pub cpu1_pct: f32,
}

/// Open the port, send one `GetAllTelemetryReq`, read the response, close the
/// port. Returns `None` if the port is unavailable (another session owns it) or
/// the response times out. On timeout we return `None` rather than partial data
/// so the caller can keep the last good snapshot instead of showing zeros.
pub fn poll_telemetry_once(port_name: &str) -> Option<DeviceTelemetry> {
    let mut port = serialport::new(port_name, 115200)
        .timeout(Duration::from_millis(200))
        .open()
        .ok()?;
    request_telemetry(&mut port)
}

/// Send `GetAllTelemetryReq` on an already-open port and wait for the full
/// response. Used by the telemetry panel background thread which keeps the port
/// open between polls.
pub fn request_telemetry(port: &mut Box<dyn serialport::SerialPort>) -> Option<DeviceTelemetry> {
    let mut out = [0u8; MAX_FRAME_SIZE];
    let frame = Frame::new(MessageType::GetAllTelemetryReq as u8, 0, &[]);
    let n = encode_frame(frame, &mut out).ok()?;
    port.write_all(&out[..n]).ok()?;
    read_response(port)
}

fn read_response(port: &mut Box<dyn serialport::SerialPort>) -> Option<DeviceTelemetry> {
    let mut cobs = CobsDecoder::new();
    let mut buf = [0u8; 512];
    let deadline = Instant::now() + Duration::from_millis(800);
    let mut data = DeviceTelemetry::default();

    loop {
        if Instant::now() > deadline {
            return None;
        }
        match port.read(&mut buf) {
            Ok(0) => return None,
            Ok(n) => {
                for &byte in &buf[..n] {
                    if cobs.feed(byte).is_some() {
                        if let Ok(frame) = decode_frame(cobs.buffer_mut()) {
                            let msg_type = frame.msg_type;
                            let payload = frame.payload.to_vec();
                            cobs.clear();
                            if msg_type == MessageType::GetAllDone as u8 {
                                return Some(data);
                            }
                            if msg_type == MessageType::ValueChunk as u8 {
                                parse_value_chunk(&payload, &mut data);
                            }
                        } else {
                            cobs.clear();
                        }
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::TimedOut => return None,
            Err(_) => return None,
        }
    }
}

/// Send `GetTaskStatsReq` on an open port and collect per-task stat frames until `GetAllDone`.
/// Returns an empty Vec on timeout or error (caller keeps last good snapshot).
pub fn request_task_stats(port: &mut Box<dyn serialport::SerialPort>) -> Vec<TaskStat> {
    let mut out = [0u8; MAX_FRAME_SIZE];
    let n = match encode_frame(Frame::new(MSG_GET_TASK_STATS_REQ, 1, &[]), &mut out) {
        Ok(n) => n,
        Err(_) => return vec![],
    };
    if port.write_all(&out[..n]).is_err() {
        return vec![];
    }
    read_task_stats_response(port)
}

fn read_task_stats_response(port: &mut Box<dyn serialport::SerialPort>) -> Vec<TaskStat> {
    let mut cobs = CobsDecoder::new();
    let mut buf = [0u8; 512];
    let deadline = Instant::now() + Duration::from_millis(800);
    let mut tasks = Vec::new();

    loop {
        if Instant::now() > deadline {
            return vec![];
        }
        match port.read(&mut buf) {
            Ok(0) => return vec![],
            Ok(n) => {
                for &byte in &buf[..n] {
                    if cobs.feed(byte).is_some() {
                        if let Ok(frame) = decode_frame(cobs.buffer_mut()) {
                            let msg_type = frame.msg_type;
                            let payload = frame.payload.to_vec();
                            cobs.clear();
                            if msg_type == MessageType::GetAllDone as u8 {
                                return tasks;
                            }
                            if msg_type == MSG_TASK_STAT_FRAME {
                                if let Some(stat) = parse_task_stat_frame(&payload) {
                                    tasks.push(stat);
                                }
                            }
                        } else {
                            cobs.clear();
                        }
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::TimedOut => return vec![],
            Err(_) => return vec![],
        }
    }
}

// TaskStatFrame payload: [index:1][core:1][cpu_x10:4LE][run_count:4LE][name_len:1][name:N]
fn parse_task_stat_frame(payload: &[u8]) -> Option<TaskStat> {
    if payload.len() < 11 {
        return None;
    }
    // payload[0] is the task index; not stored since Vec order is the index.
    let core = payload[1];
    let cpu_x10 = u32::from_le_bytes([payload[2], payload[3], payload[4], payload[5]]);
    let run_count = u32::from_le_bytes([payload[6], payload[7], payload[8], payload[9]]);
    let name_len = payload[10] as usize;
    if payload.len() < 11 + name_len {
        return None;
    }
    let name = String::from_utf8_lossy(&payload[11..11 + name_len]).into_owned();
    Some(TaskStat {
        core,
        cpu_pct: cpu_x10 as f32 / 10.0,
        run_count,
        name,
    })
}

// ValueChunk payload: count:u8, then N×11 bytes [id:u16LE, len:u8, value:8B].
fn parse_value_chunk(payload: &[u8], data: &mut DeviceTelemetry) {
    if payload.is_empty() {
        return;
    }
    let count = payload[0] as usize;
    for i in 0..count {
        let offset = 1 + i * 11;
        if offset + 11 > payload.len() {
            break;
        }
        let id = u16::from_le_bytes([payload[offset], payload[offset + 1]]);
        let len = payload[offset + 2] as usize;
        if len < 4 {
            continue;
        }
        let v = &payload[offset + 3..offset + 3 + len.min(8)];
        let raw = u32::from_le_bytes([v[0], v[1], v[2], v[3]]);
        match id {
            TELEMETRY_ID_UPTIME_MS => data.uptime_ms = raw,
            TELEMETRY_ID_FRAME_COUNT => data.frame_count = raw,
            TELEMETRY_ID_CRASH_COUNT => data.crash_count = raw,
            TELEMETRY_ID_CRASH_INFO => data.crash_info = raw,
            TELEMETRY_ID_CPU0_LOAD_X10 => data.cpu0_pct = raw as f32 / 10.0,
            TELEMETRY_ID_CPU1_LOAD_X10 => data.cpu1_pct = raw as f32 / 10.0,
            _ => {}
        }
    }
}
