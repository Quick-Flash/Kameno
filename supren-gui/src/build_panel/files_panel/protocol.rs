/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::mpsc;
use std::time::Duration;

use supren_protocol::body::{
    FileEntryBody, FileListBody, FileListDoneBody, PathBody, RenameBody, decode_body,
};
use supren_protocol::file_ops::FILE_PATH_MAX_LEN;
use supren_protocol::messages::MessageType;

/// `path` as bytes, cut to what the firmware accepts.
fn clamp_path(path: &str) -> &[u8] {
    let bytes = path.as_bytes();
    bytes.get(..FILE_PATH_MAX_LEN).unwrap_or(bytes)
}

use super::super::SERIAL_BAUD_RATE;
use super::super::protocol_io::write_request;
use super::super::settings::protocol::{
    CommandReceiver, FrameReader, OwnedFrame, check_hello, encode_body_vec, error_code,
    read_next_proto_frame, status_ok,
};
use super::{FileEntryUi, FilesCmd, FilesMsg};

fn error_code_name(code: u8) -> &'static str {
    match code {
        1 => "Unknown message",
        2 => "Invalid entity",
        3 => "Read only",
        4 => "Write only",
        5 => "Out of range",
        6 => "Not subscribable",
        7 => "Buffer overflow",
        8 => "Storage failed",
        10 => "Queue full",
        11 => "File not found",
        12 => "Disk full",
        13 => "Path too long",
        14 => "File busy",
        15 => "Offset mismatch",
        16 => "Directory not empty",
        17 => "Already exists",
        _ => "Unknown error",
    }
}

enum ConnectOutcome {
    // FrameReader is boxed purely to keep this enum small (it's a fixed
    // fixed serial buffer, dwarfing the other variants) — unboxed again
    // immediately at every destructuring site below.
    Connected(Box<dyn serialport::SerialPort>, Box<FrameReader>),
    Failed(String),
    /// `cmd_tx` dropped (panel closed) while retrying — caller should exit
    /// quietly, nobody is listening for a message anymore.
    PanelClosed,
}

/// Opens `port_name`, primes DTR, and completes the Hello handshake, with
/// retry/backoff. Used both for the initial connection and to reconnect
/// after a mode-switching request (Enter/ExitMassStorage) causes the device
/// to reboot and re-enumerate — same retry-connect cycle as
/// `run_settings_protocol`, kept in sync deliberately rather than shared,
/// since it's the one piece that's genuinely per-connection-owner state.
fn connect(port_name: &str, seq: &mut u8, rx: &mut CommandReceiver<FilesCmd>) -> ConnectOutcome {
    let mut last_err = "No response from device".to_string();

    for attempt in 0..6u8 {
        if attempt > 0 {
            if rx.is_disconnected() {
                return ConnectOutcome::PanelClosed;
            }
            std::thread::sleep(Duration::from_millis(300));
        }

        if attempt == 0 {
            if let Ok(mut prime) = serialport::new(port_name, SERIAL_BAUD_RATE)
                .timeout(Duration::from_millis(50))
                .open()
            {
                let _ = prime.write_data_terminal_ready(true);
                std::thread::sleep(Duration::from_millis(500));
            }
            std::thread::sleep(Duration::from_millis(200));
        }

        let mut p = match serialport::new(port_name, SERIAL_BAUD_RATE)
            .timeout(Duration::from_millis(50))
            .open()
        {
            Ok(p) => p,
            Err(e) => {
                last_err = format!("Cannot open port: {}", e);
                continue;
            }
        };

        let _ = p.write_data_terminal_ready(true);
        std::thread::sleep(Duration::from_millis(200));
        let _ = p.clear(serialport::ClearBuffer::Input);

        if write_request(&mut p, seq, MessageType::HelloReq, &[]).is_err() {
            last_err = "Write error".to_string();
            continue;
        }

        let mut reader = FrameReader::new();
        match read_next_proto_frame(
            &mut p,
            &mut reader,
            Duration::from_millis(700),
            rx,
            seq.wrapping_sub(1),
        ) {
            Some(f) if f.msg_type == MessageType::HelloResp as u8 => {
                match check_hello(&f.payload) {
                    Ok(()) => return ConnectOutcome::Connected(p, Box::new(reader)),
                    Err(message) => last_err = message,
                }
            }
            None if rx.is_disconnected() => return ConnectOutcome::PanelClosed,
            _ => {}
        }
    }

    ConnectOutcome::Failed(last_err)
}

/// Longer/more patient than the initial connect: the device has to actually
/// reboot and the OS has to re-enumerate a whole new (well, same-looking)
/// USB device, which takes longer than a port just not answering yet.
fn reconnect_after_mode_switch(
    port_name: &str,
    seq: &mut u8,
    rx: &mut CommandReceiver<FilesCmd>,
) -> ConnectOutcome {
    std::thread::sleep(Duration::from_millis(1500));
    for _ in 0..8 {
        match connect(port_name, seq, rx) {
            ConnectOutcome::Failed(_) => {
                if rx.is_disconnected() {
                    return ConnectOutcome::PanelClosed;
                }
                std::thread::sleep(Duration::from_millis(500));
            }
            outcome => return outcome,
        }
    }
    ConnectOutcome::Failed("Device did not come back online".to_string())
}

pub fn run_files_protocol(
    port_name: String,
    tx: mpsc::Sender<FilesMsg>,
    rx: mpsc::Receiver<FilesCmd>,
) {
    let mut rx = CommandReceiver::new(rx);
    let mut seq: u8 = 0;

    let (mut port, mut reader) = match connect(&port_name, &mut seq, &mut rx) {
        ConnectOutcome::Connected(p, c) => (p, *c),
        ConnectOutcome::Failed(err) => {
            let _ = tx.send(FilesMsg::Error(err));
            return;
        }
        ConnectOutcome::PanelClosed => return,
    };

    let _ = tx.send(FilesMsg::Connected);

    let mut current_path = String::new();
    let mut next_start_index: u16 = 0;

    while let Ok(cmd) = rx.recv() {
        match cmd {
            FilesCmd::Refresh => {
                if let Some(next) = list_directory(
                    &mut port,
                    &mut reader,
                    &mut rx,
                    &tx,
                    &mut seq,
                    &current_path,
                    0,
                    false,
                ) {
                    next_start_index = next;
                }
            }
            FilesCmd::Navigate(path) => {
                current_path = path;
                if let Some(next) = list_directory(
                    &mut port,
                    &mut reader,
                    &mut rx,
                    &tx,
                    &mut seq,
                    &current_path,
                    0,
                    false,
                ) {
                    next_start_index = next;
                }
            }
            FilesCmd::LoadMore => {
                if let Some(next) = list_directory(
                    &mut port,
                    &mut reader,
                    &mut rx,
                    &tx,
                    &mut seq,
                    &current_path,
                    next_start_index,
                    true,
                ) {
                    next_start_index = next;
                }
            }
            FilesCmd::Delete(path) => {
                delete_path(&mut port, &mut reader, &mut rx, &tx, &mut seq, &path);
            }
            FilesCmd::Mkdir(path) => {
                mkdir_path(&mut port, &mut reader, &mut rx, &tx, &mut seq, &path);
            }
            FilesCmd::Rename { old_path, new_path } => {
                rename_path(
                    &mut port,
                    &mut reader,
                    &mut rx,
                    &tx,
                    &mut seq,
                    &old_path,
                    &new_path,
                );
            }
            FilesCmd::EnterMassStorage => {
                let sent = send_mass_storage_request(
                    &mut port,
                    &mut reader,
                    &mut rx,
                    &tx,
                    &mut seq,
                    MessageType::EnterMassStorageReq,
                    "enter USB drive mode",
                );
                if !sent {
                    continue;
                }
                match reconnect_after_mode_switch(&port_name, &mut seq, &mut rx) {
                    ConnectOutcome::Connected(p, c) => {
                        port = p;
                        reader = *c;
                        let _ = tx.send(FilesMsg::MassStorageEntered);
                    }
                    ConnectOutcome::Failed(err) => {
                        let _ = tx.send(FilesMsg::MassStorageError(format!(
                            "Device did not come back online after entering USB drive mode: {}",
                            err
                        )));
                        return;
                    }
                    ConnectOutcome::PanelClosed => return,
                }
            }
            FilesCmd::ExitMassStorage => {
                let sent = send_mass_storage_request(
                    &mut port,
                    &mut reader,
                    &mut rx,
                    &tx,
                    &mut seq,
                    MessageType::ExitMassStorageReq,
                    "exit USB drive mode",
                );
                if !sent {
                    continue;
                }
                match reconnect_after_mode_switch(&port_name, &mut seq, &mut rx) {
                    ConnectOutcome::Connected(p, c) => {
                        port = p;
                        reader = *c;
                        let _ = tx.send(FilesMsg::MassStorageExited);
                        let _ = tx.send(FilesMsg::Connected);
                    }
                    ConnectOutcome::Failed(err) => {
                        let _ = tx.send(FilesMsg::MassStorageError(format!(
                            "Device did not come back online after exiting USB drive mode: {}",
                            err
                        )));
                        return;
                    }
                    ConnectOutcome::PanelClosed => return,
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn list_directory(
    port: &mut Box<dyn serialport::SerialPort>,
    reader: &mut FrameReader,
    rx: &mut CommandReceiver<FilesCmd>,
    tx: &mpsc::Sender<FilesMsg>,
    seq: &mut u8,
    path: &str,
    start_index: u16,
    append: bool,
) -> Option<u16> {
    let payload = encode_body_vec!(&FileListBody {
        path: clamp_path(path),
        start_index,
    })?;

    if write_request(port, seq, MessageType::FileListReq, &payload).is_err() {
        let _ = tx.send(FilesMsg::Error("Write error listing directory".to_string()));
        return None;
    }

    let mut entries: Vec<FileEntryUi> = Vec::new();
    loop {
        let Some(f): Option<OwnedFrame> = read_next_proto_frame(
            port,
            reader,
            Duration::from_secs(5),
            rx,
            seq.wrapping_sub(1),
        ) else {
            let _ = tx.send(FilesMsg::Error("No response from device".to_string()));
            return None;
        };
        if f.msg_type == MessageType::FileEntry as u8 {
            let Some(entry) = decode_file_entry(&f.payload) else {
                let _ = tx.send(FilesMsg::Error("Malformed directory entry".to_string()));
                return None;
            };
            entries.push(entry);
        } else if f.msg_type == MessageType::FileListDone as u8 {
            let Some(done) = decode_body::<FileListDoneBody>(&f.payload) else {
                let _ = tx.send(FilesMsg::Error("Malformed list response".to_string()));
                return None;
            };
            if usize::from(done.total_returned) != entries.len() {
                let _ = tx.send(FilesMsg::Error("Incomplete directory listing".to_string()));
                return None;
            }
            let has_more = done.has_more;
            let next_start_index = done.next_start_index;
            let _ = tx.send(FilesMsg::Entries {
                entries,
                has_more,
                append,
            });
            return Some(next_start_index);
        } else if f.msg_type == MessageType::Error as u8 {
            let code = error_code(&f.payload);
            let _ = tx.send(FilesMsg::Error(format!(
                "List failed: {}",
                error_code_name(code)
            )));
            return None;
        } else {
            let _ = tx.send(FilesMsg::Error(
                "Unexpected response while listing".to_string(),
            ));
            return None;
        }
    }
}

fn decode_file_entry(payload: &[u8]) -> Option<FileEntryUi> {
    let body: FileEntryBody = decode_body(payload)?;
    Some(FileEntryUi {
        name: String::from_utf8_lossy(body.name).into_owned(),
        size: body.size,
        is_dir: body.is_dir,
    })
}

#[allow(clippy::too_many_arguments)]
fn delete_path(
    port: &mut Box<dyn serialport::SerialPort>,
    reader: &mut FrameReader,
    rx: &mut CommandReceiver<FilesCmd>,
    tx: &mpsc::Sender<FilesMsg>,
    seq: &mut u8,
    path: &str,
) {
    let Some(payload) = encode_body_vec!(&PathBody {
        path: clamp_path(path),
    }) else {
        return;
    };

    if write_request(port, seq, MessageType::FileDeleteReq, &payload).is_err() {
        let _ = tx.send(FilesMsg::DeleteError("Write error deleting".to_string()));
        return;
    }

    match read_next_proto_frame(
        port,
        reader,
        Duration::from_secs(5),
        rx,
        seq.wrapping_sub(1),
    ) {
        Some(f) if f.msg_type == MessageType::FileDeleteResp as u8 && status_ok(&f.payload) => {
            let _ = tx.send(FilesMsg::DeleteDone(path.to_string()));
        }
        Some(f) if f.msg_type == MessageType::Error as u8 => {
            let code = error_code(&f.payload);
            let _ = tx.send(FilesMsg::DeleteError(format!(
                "Delete failed: {}",
                error_code_name(code)
            )));
        }
        _ => {
            let _ = tx.send(FilesMsg::DeleteError("No response deleting".to_string()));
        }
    }
}

/// Validate an Enter/ExitMassStorage acknowledgement when received. A lost reply
/// may mean the device already rebooted, so reconnect without resending the mutation.
#[allow(clippy::too_many_arguments)]
fn send_mass_storage_request(
    port: &mut Box<dyn serialport::SerialPort>,
    reader: &mut FrameReader,
    rx: &mut CommandReceiver<FilesCmd>,
    tx: &mpsc::Sender<FilesMsg>,
    seq: &mut u8,
    msg_type: MessageType,
    action: &str,
) -> bool {
    if write_request(port, seq, msg_type, &[]).is_err() {
        let _ = tx.send(FilesMsg::MassStorageError(format!(
            "Write error trying to {action}"
        )));
        return false;
    }
    match read_next_proto_frame(
        port,
        reader,
        Duration::from_secs(3),
        rx,
        seq.wrapping_sub(1),
    ) {
        Some(f) if f.msg_type == MessageType::Error as u8 => {
            let code = error_code(&f.payload);
            let _ = tx.send(FilesMsg::MassStorageError(format!(
                "Could not {}: {}",
                action,
                error_code_name(code)
            )));
            false
        }
        Some(f) => {
            let expected = if msg_type == MessageType::EnterMassStorageReq {
                MessageType::EnterMassStorageResp
            } else {
                MessageType::ExitMassStorageResp
            };
            if f.msg_type == expected as u8 && status_ok(&f.payload) {
                true
            } else {
                let _ = tx.send(FilesMsg::MassStorageError(format!(
                    "Invalid response trying to {action}"
                )));
                false
            }
        }
        None => true,
    }
}

#[allow(clippy::too_many_arguments)]
fn mkdir_path(
    port: &mut Box<dyn serialport::SerialPort>,
    reader: &mut FrameReader,
    rx: &mut CommandReceiver<FilesCmd>,
    tx: &mpsc::Sender<FilesMsg>,
    seq: &mut u8,
    path: &str,
) {
    let Some(payload) = encode_body_vec!(&PathBody {
        path: clamp_path(path),
    }) else {
        return;
    };

    if write_request(port, seq, MessageType::FileMkdirReq, &payload).is_err() {
        let _ = tx.send(FilesMsg::MkdirError(
            "Write error creating folder".to_string(),
        ));
        return;
    }

    match read_next_proto_frame(
        port,
        reader,
        Duration::from_secs(5),
        rx,
        seq.wrapping_sub(1),
    ) {
        Some(f) if f.msg_type == MessageType::FileMkdirResp as u8 && status_ok(&f.payload) => {
            let _ = tx.send(FilesMsg::MkdirDone(path.to_string()));
        }
        Some(f) if f.msg_type == MessageType::Error as u8 => {
            let code = error_code(&f.payload);
            let _ = tx.send(FilesMsg::MkdirError(format!(
                "New folder failed: {}",
                error_code_name(code)
            )));
        }
        _ => {
            let _ = tx.send(FilesMsg::MkdirError(
                "No response creating folder".to_string(),
            ));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn rename_path(
    port: &mut Box<dyn serialport::SerialPort>,
    reader: &mut FrameReader,
    rx: &mut CommandReceiver<FilesCmd>,
    tx: &mpsc::Sender<FilesMsg>,
    seq: &mut u8,
    old_path: &str,
    new_path: &str,
) {
    let Some(payload) = encode_body_vec!(&RenameBody {
        old_path: clamp_path(old_path),
        new_path: clamp_path(new_path),
    }) else {
        return;
    };

    if write_request(port, seq, MessageType::FileRenameReq, &payload).is_err() {
        let _ = tx.send(FilesMsg::RenameError("Write error renaming".to_string()));
        return;
    }

    match read_next_proto_frame(
        port,
        reader,
        Duration::from_secs(5),
        rx,
        seq.wrapping_sub(1),
    ) {
        Some(f) if f.msg_type == MessageType::FileRenameResp as u8 && status_ok(&f.payload) => {
            let _ = tx.send(FilesMsg::RenameDone(new_path.to_string()));
        }
        Some(f) if f.msg_type == MessageType::Error as u8 => {
            let code = error_code(&f.payload);
            let _ = tx.send(FilesMsg::RenameError(format!(
                "Rename failed: {}",
                error_code_name(code)
            )));
        }
        _ => {
            let _ = tx.send(FilesMsg::RenameError("No response renaming".to_string()));
        }
    }
}
