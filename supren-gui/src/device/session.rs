/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The service thread: discovery, the handshake, and the connected loop.

use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::mpsc::{self, TryRecvError};
use std::time::{Duration, Instant};

use serialport::SerialPort;
use supren_build::device::{find_supren_p4_port, find_supren_port, is_bootsel_mode};
use supren_protocol::codec::decode_hello_resp;
use supren_protocol::frame::{CobsDecoder, MAX_FRAME_SIZE, decode_frame, encode_frame};
use supren_protocol::messages::{HelloInfo, MessageType, PROTOCOL_VERSION};

use super::defmt_log::{self, Defmt};
use super::telemetry::{self, parse_tasks, parse_telemetry};
use super::{Command, Event, Frame, SERIAL_BAUD_RATE, Status, Until};

const DISCOVERY_PERIOD: Duration = Duration::from_millis(500);
const TELEMETRY_PERIOD: Duration = Duration::from_millis(500);
const TASKS_PERIOD: Duration = Duration::from_millis(1000);
const POLL_TIMEOUT: Duration = Duration::from_millis(800);
/// Consecutive unanswered polls before the connection counts as lost.
const POLL_FAILURES: u8 = 3;

type Reply = mpsc::Sender<Result<Vec<Frame>, String>>;

enum Job {
    External {
        msg_type: MessageType,
        payload: Vec<u8>,
        until: Until,
        timeout: Duration,
        reply: Reply,
    },
    Telemetry,
    Tasks,
}

impl Job {
    fn fail(self, message: &str) {
        if let Job::External { reply, .. } = self {
            let _ = reply.send(Err(message.to_string()));
        }
    }
}

struct Pending {
    seq: u8,
    job: Job,
    frames: Vec<Frame>,
    deadline: Instant,
}

/// How a connected session ended.
enum End {
    /// The port went away or stopped answering.
    Lost,
    /// The UI dropped its handle.
    Quit,
}

pub(super) fn run(commands: mpsc::Receiver<Command>, events: impl Fn(Event)) {
    let root = crate::project_root();
    let mut last = None;
    let status = |last: &mut Option<Status>, status: Status| {
        if last.as_ref() != Some(&status) {
            *last = Some(status.clone());
            events(Event::Status(status));
        }
    };
    let mut log_ids = 0_u64;
    loop {
        // Not connected: answer requests at once rather than letting them wait.
        loop {
            match commands.try_recv() {
                Ok(Command::Request { reply, .. }) => {
                    let _ = reply.send(Err("The radio is not connected".into()));
                }
                Ok(Command::Bootsel) => {}
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        if let Some(port_name) = find_supren_port().or_else(find_supren_p4_port) {
            status(&mut last, Status::Connecting(port_name.clone()));
            match connect(&port_name) {
                Ok((port, info)) => {
                    status(
                        &mut last,
                        Status::Connected {
                            port: port_name.clone(),
                            info,
                        },
                    );
                    let end = connected(port, &commands, &events, &root, &mut log_ids);
                    if matches!(end, End::Quit) {
                        return;
                    }
                    // Show "Not found" or "BOOTSEL" next, never a stale "Connected".
                    last = None;
                    continue;
                }
                Err(message) => status(
                    &mut last,
                    Status::Error {
                        port: port_name,
                        message,
                    },
                ),
            }
        } else if is_bootsel_mode() {
            status(&mut last, Status::Bootsel);
        } else {
            status(&mut last, Status::NotFound);
        }
        std::thread::sleep(DISCOVERY_PERIOD);
    }
}

/// Opens the port and completes `Hello`.
///
/// The first attempt opens and closes the port once so the firmware sees DTR
/// fall and restarts its connection state; a lone open sometimes lands on a
/// half-initialised USB write path.
fn connect(port_name: &str) -> Result<(Box<dyn SerialPort>, HelloInfo), String> {
    let mut last_error = String::from("No answer from the radio");
    for attempt in 0..6 {
        if attempt == 0 {
            if let Ok(mut prime) = serialport::new(port_name, SERIAL_BAUD_RATE)
                .timeout(Duration::from_millis(50))
                .open()
            {
                let _ = prime.write_data_terminal_ready(true);
                std::thread::sleep(Duration::from_millis(500));
            }
            std::thread::sleep(Duration::from_millis(200));
        } else {
            std::thread::sleep(Duration::from_millis(300));
        }
        let mut port = match serialport::new(port_name, SERIAL_BAUD_RATE)
            .timeout(Duration::from_millis(10))
            .open()
        {
            Ok(port) => port,
            Err(error) => {
                last_error = format!("Cannot open {port_name}: {error}");
                continue;
            }
        };
        let _ = port.write_data_terminal_ready(true);
        std::thread::sleep(Duration::from_millis(200));
        let _ = port.clear(serialport::ClearBuffer::Input);
        let mut seq = 0;
        let Ok(hello_seq) = write_request(&mut port, &mut seq, MessageType::HelloReq, &[]) else {
            last_error = "Cannot write to the radio".into();
            continue;
        };
        match read_reply(&mut port, hello_seq, Duration::from_millis(700)) {
            Some(frame) if frame.msg_type == MessageType::HelloResp as u8 => {
                match decode_hello_resp(&frame.payload) {
                    Some(info) if info.protocol_version == PROTOCOL_VERSION => {
                        return Ok((port, info));
                    }
                    Some(info) => {
                        // A version mismatch will not fix itself on retry.
                        return Err(format!(
                            "The firmware speaks protocol {}, this app speaks {}. Update one of them.",
                            info.protocol_version, PROTOCOL_VERSION
                        ));
                    }
                    None => last_error = "Malformed hello response".into(),
                }
            }
            _ => {}
        }
    }
    Err(last_error)
}

/// Reads until the frame answering `seq`, skipping logs. Handshake only.
fn read_reply(port: &mut Box<dyn SerialPort>, seq: u8, timeout: Duration) -> Option<Frame> {
    let deadline = Instant::now() + timeout;
    let mut cobs = CobsDecoder::new();
    let mut buf = [0; 1024];
    while Instant::now() < deadline {
        let n = match port.read(&mut buf) {
            Ok(0) => return None,
            Ok(n) => n,
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::TimedOut | io::ErrorKind::Interrupted
                ) =>
            {
                continue;
            }
            Err(_) => return None,
        };
        for &byte in &buf[..n] {
            if cobs.feed(byte).is_some() {
                let found = decode_frame(cobs.buffer_mut()).ok().and_then(|frame| {
                    (frame.seq == seq && frame.msg_type != MessageType::LogMessage as u8).then(
                        || Frame {
                            msg_type: frame.msg_type,
                            payload: frame.payload.to_vec(),
                        },
                    )
                });
                cobs.clear();
                if found.is_some() {
                    return found;
                }
            }
        }
    }
    None
}

/// The sequence advances even when a write fails part way; requests are never retried.
fn write_request(
    port: &mut Box<dyn SerialPort>,
    seq: &mut u8,
    msg_type: MessageType,
    payload: &[u8],
) -> io::Result<u8> {
    let request_seq = *seq;
    *seq = seq.wrapping_add(1);
    let mut out = [0; MAX_FRAME_SIZE];
    let n = encode_frame(
        supren_protocol::frame::Frame::new(msg_type as u8, request_seq, payload),
        &mut out,
    )
    .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Payload exceeds frame size"))?;
    port.write_all(&out[..n])?;
    Ok(request_seq)
}

fn connected(
    mut port: Box<dyn SerialPort>,
    commands: &mpsc::Receiver<Command>,
    events: &impl Fn(Event),
    root: &Path,
    log_ids: &mut u64,
) -> End {
    let (defmt, source) = defmt_log::load(root);
    events(Event::LogSource(source));
    let mut decoder = defmt.as_ref().map(|d| d.table.new_stream_decoder());

    let mut seq = 1_u8;
    let mut cobs = CobsDecoder::new();
    let mut buf = [0_u8; 4096];
    let mut queue = VecDeque::<Job>::new();
    let mut pending: Option<Pending> = None;
    let mut next_telemetry = Instant::now();
    let mut next_tasks = Instant::now();
    let mut poll_failures = 0_u8;

    let end = 'session: loop {
        loop {
            match commands.try_recv() {
                Ok(Command::Request {
                    msg_type,
                    payload,
                    until,
                    timeout,
                    reply,
                }) => queue.push_back(Job::External {
                    msg_type,
                    payload,
                    until,
                    timeout,
                    reply,
                }),
                // The firmware reboots into the boot ROM when it sees 1200 baud.
                Ok(Command::Bootsel) => {
                    let _ = port.set_baud_rate(1200);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break 'session End::Quit,
            }
        }

        // A poll is queued only when none of its kind is waiting or running, so
        // a slow request never leaves a pile of polls in front of the next one.
        let now = Instant::now();
        let waiting = |kind: fn(&Job) -> bool| {
            queue.iter().any(kind) || pending.as_ref().is_some_and(|p| kind(&p.job))
        };
        let telemetry_waiting = waiting(|j| matches!(j, Job::Telemetry));
        let tasks_waiting = waiting(|j| matches!(j, Job::Tasks));
        if now >= next_telemetry {
            next_telemetry = now + TELEMETRY_PERIOD;
            if !telemetry_waiting {
                queue.push_back(Job::Telemetry);
            }
        }
        if now >= next_tasks {
            next_tasks = now + TASKS_PERIOD;
            if !tasks_waiting {
                queue.push_back(Job::Tasks);
            }
        }

        if pending.is_none()
            && let Some(job) = queue.pop_front()
        {
            let (msg_type, payload, timeout): (_, &[u8], _) = match &job {
                Job::External {
                    msg_type,
                    payload,
                    timeout,
                    ..
                } => (*msg_type, payload, *timeout),
                Job::Telemetry => (MessageType::GetAllTelemetryReq, &[], POLL_TIMEOUT),
                Job::Tasks => (MessageType::GetTaskStatsReq, &[], POLL_TIMEOUT),
            };
            match write_request(&mut port, &mut seq, msg_type, payload) {
                Ok(request_seq) => {
                    pending = Some(Pending {
                        seq: request_seq,
                        job,
                        frames: Vec::new(),
                        deadline: Instant::now() + timeout,
                    });
                }
                Err(_) => {
                    job.fail("Cannot write to the radio");
                    break 'session End::Lost;
                }
            }
        }

        let n = match port.read(&mut buf) {
            Ok(0) => break 'session End::Lost,
            Ok(n) => n,
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::TimedOut | io::ErrorKind::Interrupted
                ) =>
            {
                0
            }
            Err(_) => break 'session End::Lost,
        };

        let mut lines = Vec::new();
        for &byte in &buf[..n] {
            if cobs.feed(byte).is_none() {
                continue;
            }
            if let Ok(frame) = decode_frame(cobs.buffer_mut()) {
                if frame.msg_type == MessageType::LogMessage as u8 {
                    if let (Some(defmt), Some(decoder)) = (&defmt, decoder.as_mut()) {
                        decode_logs(defmt, decoder.as_mut(), frame.payload, log_ids, &mut lines);
                    }
                } else if let Some(p) = pending.as_mut()
                    && frame.seq == p.seq
                {
                    p.frames.push(Frame {
                        msg_type: frame.msg_type,
                        payload: frame.payload.to_vec(),
                    });
                }
            }
            cobs.clear();
        }
        if !lines.is_empty() {
            events(Event::Logs(lines));
        }

        if let Some(p) = pending.take() {
            let complete = p.frames.last().is_some_and(|last| match &p.job {
                Job::External { until, .. } => until(last),
                Job::Telemetry | Job::Tasks => telemetry::is_done(last),
            });
            if complete {
                poll_failures = 0;
                finish(p.job, p.frames, events);
            } else if Instant::now() >= p.deadline {
                if matches!(p.job, Job::Telemetry | Job::Tasks) {
                    poll_failures += 1;
                    if poll_failures >= POLL_FAILURES {
                        break 'session End::Lost;
                    }
                }
                p.job.fail("The radio did not answer in time");
            } else {
                pending = Some(p);
            }
        }
    };

    if let Some(p) = pending {
        p.job.fail("Connection to the radio lost");
    }
    for job in queue {
        job.fail("Connection to the radio lost");
    }
    end
}

fn finish(job: Job, frames: Vec<Frame>, events: &impl Fn(Event)) {
    match job {
        Job::External { reply, .. } => {
            let _ = reply.send(Ok(frames));
        }
        Job::Telemetry => {
            if let Some(data) = parse_telemetry(&frames) {
                events(Event::Telemetry(data));
            }
        }
        Job::Tasks => {
            if let Some(tasks) = parse_tasks(&frames) {
                events(Event::Tasks(tasks));
            }
        }
    }
}

fn decode_logs(
    defmt: &Defmt,
    decoder: &mut dyn defmt_decoder::StreamDecoder,
    payload: &[u8],
    log_ids: &mut u64,
    lines: &mut Vec<super::LogLine>,
) {
    decoder.received(payload);
    while let Ok(frame) = decoder.decode() {
        lines.push(defmt_log::line(defmt, &frame, *log_ids));
        *log_ids += 1;
    }
}
