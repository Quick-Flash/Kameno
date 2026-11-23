/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A pseudo-terminal transport that also hands every output chunk to a tap.

use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

use zgui_terminal::portable_pty::{
    Child, ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system,
};
use zgui_terminal::transport::{ExitStatus, OutputSink, TerminalSize, Transport, TransportError};

type Tap = Box<dyn Fn(Vec<u8>) + Send>;
type Exit = Box<dyn FnOnce(Option<i32>) + Send>;

pub struct JobPty {
    master: Arc<Mutex<Box<dyn MasterPty + Send>>>,
    writer: Box<dyn Write + Send>,
    child: Option<Box<dyn Child + Send + Sync>>,
    reader: Option<Box<dyn Read + Send>>,
    tap: Option<Tap>,
    exit: Option<Exit>,
}

impl JobPty {
    /// Runs `command` behind a pseudo terminal. `tap` sees every output chunk,
    /// `exit` the exit code. Also returns a handle that kills the process.
    pub fn spawn(
        command: CommandBuilder,
        tap: impl Fn(Vec<u8>) + Send + 'static,
        exit: impl FnOnce(Option<i32>) + Send + 'static,
    ) -> Result<(Self, Box<dyn ChildKiller + Send + Sync>), String> {
        let pair = native_pty_system()
            .openpty(PtySize {
                rows: 32,
                cols: 120,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| e.to_string())?;
        let child = pair
            .slave
            .spawn_command(command)
            .map_err(|e| format!("Cannot start cargo: {e}"))?;
        drop(pair.slave);
        let killer = child.clone_killer();
        let reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
        let writer = pair.master.take_writer().map_err(|e| e.to_string())?;
        Ok((
            Self {
                master: Arc::new(Mutex::new(pair.master)),
                writer,
                child: Some(child),
                reader: Some(reader),
                tap: Some(Box::new(tap)),
                exit: Some(Box::new(exit)),
            },
            killer,
        ))
    }
}

impl Transport for JobPty {
    fn start(&mut self, size: TerminalSize, output: OutputSink) -> Result<(), TransportError> {
        let started = || TransportError::new("the transport was already started");
        let mut reader = self.reader.take().ok_or_else(started)?;
        let mut child = self.child.take().ok_or_else(started)?;
        let tap = self.tap.take().ok_or_else(started)?;
        let exit = self.exit.take().ok_or_else(started)?;
        self.resize(size)?;

        let reap = output.clone();
        let read = std::thread::Builder::new()
            .name("supren-job-read".into())
            .spawn(move || {
                let mut buffer = vec![0_u8; 65536];
                loop {
                    match reader.read(&mut buffer) {
                        Ok(0) => break,
                        Ok(n) => {
                            let chunk = buffer[..n].to_vec();
                            tap(chunk.clone());
                            if !output.is_closed() {
                                output.bytes(chunk);
                            }
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                        // EIO when the child closes its side of the pty.
                        Err(_) => break,
                    }
                }
            })
            .map_err(TransportError::from)?;

        std::thread::Builder::new()
            .name("supren-job-wait".into())
            .spawn(move || {
                let code = child
                    .wait()
                    .ok()
                    .and_then(|status| i32::try_from(status.exit_code()).ok());
                // Report the exit after the last output, so stages see every line first.
                let _ = read.join();
                exit(code);
                reap.exited(ExitStatus { code, signal: None });
            })
            .map_err(TransportError::from)?;
        Ok(())
    }

    fn send(&mut self, bytes: &[u8]) -> Result<(), TransportError> {
        self.writer.write_all(bytes)?;
        self.writer.flush()?;
        Ok(())
    }

    fn resize(&mut self, size: TerminalSize) -> Result<(), TransportError> {
        let master = self
            .master
            .lock()
            .map_err(|_| TransportError::new("pty lock poisoned"))?;
        master
            .resize(PtySize {
                rows: size.lines.max(1),
                cols: size.columns.max(1),
                pixel_width: size.cell_width.saturating_mul(size.columns),
                pixel_height: size.cell_height.saturating_mul(size.lines),
            })
            .map_err(|e| TransportError::new(e.to_string()))
    }
}
