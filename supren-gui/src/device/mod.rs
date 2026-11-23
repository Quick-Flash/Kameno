/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The device service: one thread owns the radio's serial port.
//!
//! It finds the radio, connects, streams defmt logs, polls telemetry and runs
//! requests from the pages one at a time over that single connection. Pages
//! never open the port themselves.

mod defmt_log;
mod session;
pub mod telemetry;

use std::sync::mpsc;
use std::time::Duration;

use supren_protocol::messages::{HelloInfo, MessageType};

pub use defmt_log::{Level, LogLine, LogSource};
pub use telemetry::{TaskStat, Telemetry};

/// Baud rate is ignored by USB CDC; 1200 is reserved for the BOOTSEL trigger.
pub const SERIAL_BAUD_RATE: u32 = 2_000_000;

/// Where the radio is.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    /// No radio on USB.
    NotFound,
    /// The RP2350 boot ROM is mounted as a drive, ready for a UF2.
    Bootsel,
    /// A Supren serial port exists; the handshake runs.
    Connecting(String),
    /// Handshake done; logs and telemetry stream.
    Connected { port: String, info: HelloInfo },
    /// The port answers but the handshake failed.
    Error { port: String, message: String },
}

/// What the service reports to the UI.
pub enum Event {
    Status(Status),
    Telemetry(Telemetry),
    Tasks(Vec<TaskStat>),
    Logs(Vec<LogLine>),
    LogSource(LogSource),
}

/// One frame of a response.
#[derive(Clone, Debug)]
pub struct Frame {
    pub msg_type: u8,
    pub payload: Vec<u8>,
}

/// Decides when a response is complete: called for each frame with the
/// request's sequence number.
pub type Until = Box<dyn Fn(&Frame) -> bool + Send>;

enum Command {
    Request {
        msg_type: MessageType,
        payload: Vec<u8>,
        until: Until,
        timeout: Duration,
        reply: mpsc::Sender<Result<Vec<Frame>, String>>,
    },
    Bootsel,
}

/// A handle the pages use to talk to the radio. Cheap to clone.
#[derive(Clone)]
pub struct Device {
    commands: mpsc::Sender<Command>,
}

impl Device {
    /// Starts the service thread. `events` runs on that thread for every event.
    pub fn spawn(events: impl Fn(Event) + Send + 'static) -> Self {
        let (commands, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("supren-device".into())
            .spawn(move || session::run(rx, events))
            .expect("device thread starts");
        Self { commands }
    }

    /// A handle answered by `answer` instead of a radio, for sample data.
    pub fn from_fn(
        answer: impl Fn(MessageType, &[u8]) -> Result<Vec<Frame>, String> + Send + 'static,
    ) -> Self {
        let (commands, rx) = mpsc::channel();
        std::thread::spawn(move || {
            while let Ok(command) = rx.recv() {
                if let Command::Request {
                    msg_type,
                    payload,
                    reply,
                    ..
                } = command
                {
                    let _ = reply.send(answer(msg_type, &payload));
                }
            }
        });
        Self { commands }
    }

    /// Sends one request and blocks until its response completes. Run it
    /// off the UI thread (`blocking`).
    pub fn request(
        &self,
        msg_type: MessageType,
        payload: Vec<u8>,
        until: Until,
        timeout: Duration,
    ) -> Result<Vec<Frame>, String> {
        let (reply, rx) = mpsc::channel();
        self.commands
            .send(Command::Request {
                msg_type,
                payload,
                until,
                timeout,
                reply,
            })
            .map_err(|_| "Device service stopped".to_string())?;
        rx.recv()
            .unwrap_or_else(|_| Err("Device disconnected".to_string()))
    }

    /// Reboots a connected radio into the BOOTSEL boot ROM.
    pub fn reboot_to_bootsel(&self) {
        let _ = self.commands.send(Command::Bootsel);
    }
}
