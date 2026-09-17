/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::io::Write as _;
use std::sync::mpsc;
use std::time::Duration;

use supren_protocol::frame::{CobsDecoder, Frame, MAX_FRAME_SIZE, encode_frame};
use supren_protocol::messages::MessageType;

use super::super::SERIAL_BAUD_RATE;
use super::super::settings::protocol::{OwnedFrame, read_next_proto_frame};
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
        9 => "Duplicate request",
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
    // CobsDecoder is boxed purely to keep this enum small (it's a fixed
    // ~260-byte inline buffer, dwarfing the other variants) — unboxed again
    // immediately at every destructuring site below.
    Connected(Box<dyn serialport::SerialPort>, Box<CobsDecoder>),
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
fn connect(
    port_name: &str,
    seq: &mut u8,
    buf: &mut [u8],
    rx: &mpsc::Receiver<FilesCmd>,
) -> ConnectOutcome {
    let mut last_err = "No response from device".to_string();

    for attempt in 0..6u8 {
        if attempt > 0 {
            if matches!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected)) {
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

        {
            let mut out = [0u8; MAX_FRAME_SIZE];
            let frame = Frame::new(MessageType::HelloReq as u8, *seq, &[]);
            if let Ok(n) = encode_frame(frame, &mut out)
                && p.write_all(&out[..n]).is_err()
            {
                last_err = "Write error".to_string();
                continue;
            }
            *seq = seq.wrapping_add(1);
        }

        let mut cobs = CobsDecoder::new();
        match read_next_proto_frame(&mut p, &mut cobs, buf, Duration::from_millis(700), rx) {
            Some(f) if f.msg_type == MessageType::HelloResp as u8 => {
                return ConnectOutcome::Connected(p, Box::new(cobs));
            }
            None => {
                if matches!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected)) {
                    return ConnectOutcome::PanelClosed;
                }
            }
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
    buf: &mut [u8],
    rx: &mpsc::Receiver<FilesCmd>,
) -> ConnectOutcome {
    std::thread::sleep(Duration::from_millis(1500));
    for _ in 0..8 {
        match connect(port_name, seq, buf, rx) {
            ConnectOutcome::Failed(_) => {
                if matches!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected)) {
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
    let mut buf = [0u8; 1024];
    let mut seq: u8 = 0;

    let (mut port, mut cobs) = match connect(&port_name, &mut seq, &mut buf, &rx) {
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
                    &mut cobs,
                    &mut buf,
                    &rx,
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
                    &mut cobs,
                    &mut buf,
                    &rx,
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
                    &mut cobs,
                    &mut buf,
                    &rx,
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
                delete_path(&mut port, &mut cobs, &mut buf, &rx, &tx, &mut seq, &path);
            }
            FilesCmd::Mkdir(path) => {
                mkdir_path(&mut port, &mut cobs, &mut buf, &rx, &tx, &mut seq, &path);
            }
            FilesCmd::Rename { old_path, new_path } => {
                rename_path(
                    &mut port, &mut cobs, &mut buf, &rx, &tx, &mut seq, &old_path, &new_path,
                );
            }
            FilesCmd::EnterMassStorage => {
                let sent = send_mass_storage_request(
                    &mut port,
                    &mut cobs,
                    &mut buf,
                    &rx,
                    &tx,
                    &mut seq,
                    MessageType::EnterMassStorageReq,
                    "enter USB drive mode",
                );
                if !sent {
                    continue;
                }
                match reconnect_after_mode_switch(&port_name, &mut seq, &mut buf, &rx) {
                    ConnectOutcome::Connected(p, c) => {
                        port = p;
                        cobs = *c;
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
                    &mut cobs,
                    &mut buf,
                    &rx,
                    &tx,
                    &mut seq,
                    MessageType::ExitMassStorageReq,
                    "exit USB drive mode",
                );
                if !sent {
                    continue;
                }
                match reconnect_after_mode_switch(&port_name, &mut seq, &mut buf, &rx) {
                    ConnectOutcome::Connected(p, c) => {
                        port = p;
                        cobs = *c;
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
    cobs: &mut CobsDecoder,
    buf: &mut [u8],
    rx: &mpsc::Receiver<FilesCmd>,
    tx: &mpsc::Sender<FilesMsg>,
    seq: &mut u8,
    path: &str,
    start_index: u16,
    append: bool,
) -> Option<u16> {
    let path_bytes = path.as_bytes();
    let path_len = path_bytes.len().min(u8::MAX as usize);
    let mut payload = Vec::with_capacity(1 + path_len + 2);
    payload.push(path_len as u8);
    payload.extend_from_slice(&path_bytes[..path_len]);
    payload.extend_from_slice(&start_index.to_le_bytes());

    send_frame(port, seq, MessageType::FileListReq, &payload);

    let mut entries: Vec<FileEntryUi> = Vec::new();
    loop {
        let Some(f): Option<OwnedFrame> =
            read_next_proto_frame(port, cobs, buf, Duration::from_secs(5), rx)
        else {
            let _ = tx.send(FilesMsg::Error("No response from device".to_string()));
            return None;
        };
        if f.msg_type == MessageType::FileEntry as u8 {
            if let Some(entry) = decode_file_entry(&f.payload) {
                entries.push(entry);
            }
        } else if f.msg_type == MessageType::FileListDone as u8 {
            if f.payload.len() < 5 {
                let _ = tx.send(FilesMsg::Error("Malformed list response".to_string()));
                return None;
            }
            let has_more = f.payload[2] != 0;
            let next_start_index = u16::from_le_bytes([f.payload[3], f.payload[4]]);
            let _ = tx.send(FilesMsg::Entries {
                entries,
                has_more,
                append,
            });
            return Some(next_start_index);
        } else if f.msg_type == MessageType::Error as u8 {
            let code = f.payload.first().copied().unwrap_or(0);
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
    if payload.len() < 8 {
        return None;
    }
    let is_dir = payload[2] != 0;
    let size = u32::from_le_bytes([payload[3], payload[4], payload[5], payload[6]]);
    let name_len = payload[7] as usize;
    if payload.len() < 8 + name_len {
        return None;
    }
    let name = String::from_utf8_lossy(&payload[8..8 + name_len]).into_owned();
    Some(FileEntryUi { name, size, is_dir })
}

#[allow(clippy::too_many_arguments)]
fn delete_path(
    port: &mut Box<dyn serialport::SerialPort>,
    cobs: &mut CobsDecoder,
    buf: &mut [u8],
    rx: &mpsc::Receiver<FilesCmd>,
    tx: &mpsc::Sender<FilesMsg>,
    seq: &mut u8,
    path: &str,
) {
    let path_bytes = path.as_bytes();
    let path_len = path_bytes.len().min(u8::MAX as usize);
    let mut payload = Vec::with_capacity(1 + path_len);
    payload.push(path_len as u8);
    payload.extend_from_slice(&path_bytes[..path_len]);

    send_frame(port, seq, MessageType::FileDeleteReq, &payload);

    match read_next_proto_frame(port, cobs, buf, Duration::from_secs(5), rx) {
        Some(f)
            if f.msg_type == MessageType::FileDeleteResp as u8 && f.payload.first() == Some(&0) =>
        {
            let _ = tx.send(FilesMsg::DeleteDone(path.to_string()));
        }
        Some(f) if f.msg_type == MessageType::Error as u8 => {
            let code = f.payload.first().copied().unwrap_or(0);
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

/// Sends the request and treats anything but an explicit `Error` response as
/// success — the device self-resets right after acking, so a dropped
/// connection (no response within the timeout) is the expected outcome, not
/// a fault.
/// Sends an Enter/ExitMassStorageReq. The device self-resets right after
/// acking, so "no response within the timeout" is the *expected* outcome,
/// not a fault — returns `true` in that case (and on an ack) to tell the
/// caller to proceed to `reconnect_after_mode_switch`. Only an explicit
/// `Error` response (already reported via `MassStorageError`) returns
/// `false`, meaning the device stayed put and there's nothing to reconnect to.
#[allow(clippy::too_many_arguments)]
fn send_mass_storage_request(
    port: &mut Box<dyn serialport::SerialPort>,
    cobs: &mut CobsDecoder,
    buf: &mut [u8],
    rx: &mpsc::Receiver<FilesCmd>,
    tx: &mpsc::Sender<FilesMsg>,
    seq: &mut u8,
    msg_type: MessageType,
    action: &str,
) -> bool {
    send_frame(port, seq, msg_type, &[]);
    match read_next_proto_frame(port, cobs, buf, Duration::from_secs(3), rx) {
        Some(f) if f.msg_type == MessageType::Error as u8 => {
            let code = f.payload.first().copied().unwrap_or(0);
            let _ = tx.send(FilesMsg::MassStorageError(format!(
                "Could not {}: {}",
                action,
                error_code_name(code)
            )));
            false
        }
        _ => true,
    }
}

#[allow(clippy::too_many_arguments)]
fn mkdir_path(
    port: &mut Box<dyn serialport::SerialPort>,
    cobs: &mut CobsDecoder,
    buf: &mut [u8],
    rx: &mpsc::Receiver<FilesCmd>,
    tx: &mpsc::Sender<FilesMsg>,
    seq: &mut u8,
    path: &str,
) {
    let path_bytes = path.as_bytes();
    let path_len = path_bytes.len().min(u8::MAX as usize);
    let mut payload = Vec::with_capacity(1 + path_len);
    payload.push(path_len as u8);
    payload.extend_from_slice(&path_bytes[..path_len]);

    send_frame(port, seq, MessageType::FileMkdirReq, &payload);

    match read_next_proto_frame(port, cobs, buf, Duration::from_secs(5), rx) {
        Some(f)
            if f.msg_type == MessageType::FileMkdirResp as u8 && f.payload.first() == Some(&0) =>
        {
            let _ = tx.send(FilesMsg::MkdirDone(path.to_string()));
        }
        Some(f) if f.msg_type == MessageType::Error as u8 => {
            let code = f.payload.first().copied().unwrap_or(0);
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
    cobs: &mut CobsDecoder,
    buf: &mut [u8],
    rx: &mpsc::Receiver<FilesCmd>,
    tx: &mpsc::Sender<FilesMsg>,
    seq: &mut u8,
    old_path: &str,
    new_path: &str,
) {
    let old_bytes = old_path.as_bytes();
    let old_len = old_bytes.len().min(u8::MAX as usize);
    let new_bytes = new_path.as_bytes();
    let new_len = new_bytes.len().min(u8::MAX as usize);
    let mut payload = Vec::with_capacity(1 + old_len + 1 + new_len);
    payload.push(old_len as u8);
    payload.extend_from_slice(&old_bytes[..old_len]);
    payload.push(new_len as u8);
    payload.extend_from_slice(&new_bytes[..new_len]);

    send_frame(port, seq, MessageType::FileRenameReq, &payload);

    match read_next_proto_frame(port, cobs, buf, Duration::from_secs(5), rx) {
        Some(f)
            if f.msg_type == MessageType::FileRenameResp as u8 && f.payload.first() == Some(&0) =>
        {
            let _ = tx.send(FilesMsg::RenameDone(new_path.to_string()));
        }
        Some(f) if f.msg_type == MessageType::Error as u8 => {
            let code = f.payload.first().copied().unwrap_or(0);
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

fn send_frame(
    port: &mut Box<dyn serialport::SerialPort>,
    seq: &mut u8,
    msg_type: MessageType,
    payload: &[u8],
) {
    let mut out = [0u8; MAX_FRAME_SIZE];
    let frame = Frame::new(msg_type as u8, *seq, payload);
    if let Ok(n) = encode_frame(frame, &mut out) {
        let _ = port.write_all(&out[..n]);
    }
    *seq = seq.wrapping_add(1);
}
