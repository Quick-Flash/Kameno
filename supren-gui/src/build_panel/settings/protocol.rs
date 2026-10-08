/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::HashMap;
use std::io::Write;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::super::SERIAL_BAUD_RATE;
use super::{SchemaEntry, SettingsCmd, SettingsMsg};
use supren_protocol::body::{
    CalibrationBody, ErrorBody, IdBody, InstanceContextBody, Items, SetInstanceBody, StatusBody,
    ValueBody, decode_body,
};
use supren_protocol::codec::decode_hello_resp;
use supren_protocol::entity::MAX_BYTES_LEN;
use supren_protocol::messages::PROTOCOL_VERSION;

// ── Settings protocol helpers ─────────────────────────────────────────────────

pub struct OwnedFrame {
    pub msg_type: u8,
    pub payload: Vec<u8>,
}

/// Encodes a message body (see `supren_protocol::body`) into a new `Vec`, or `None` if it
/// does not fit in a frame payload. A macro so the caller does not need to name serde's
/// `Serialize` bound.
macro_rules! encode_body_vec {
    ($body:expr) => {{
        let mut buf = [0u8; supren_protocol::frame::MAX_PAYLOAD_SIZE];
        supren_protocol::body::encode_body($body, &mut buf)
            .and_then(|n| buf.get(..n).map(<[u8]>::to_vec))
    }};
}
pub(crate) use encode_body_vec;

/// Accepts a `HelloResp` only from a device speaking this app's protocol version.
pub fn check_hello(payload: &[u8]) -> Result<(), String> {
    match decode_hello_resp(payload) {
        Some(info) if info.protocol_version == PROTOCOL_VERSION => Ok(()),
        Some(info) => Err(format!(
            "Firmware speaks protocol {}, this app speaks {}. Update one of them.",
            info.protocol_version, PROTOCOL_VERSION
        )),
        None => Err("Malformed hello response".to_string()),
    }
}

/// `cancel` only needs `.try_recv()` to notice the sender side dropped
/// (panel closed) — generic over the command type so this one COBS-read
/// loop is shared by every panel's protocol thread (settings, files, ...)
/// instead of being duplicated per command enum.
pub fn read_next_proto_frame<T>(
    port: &mut Box<dyn serialport::SerialPort>,
    cobs: &mut supren_protocol::frame::CobsDecoder,
    buf: &mut [u8],
    timeout: Duration,
    cancel: &mpsc::Receiver<T>,
) -> Option<OwnedFrame> {
    use supren_protocol::frame::decode_frame;
    use supren_protocol::messages::MessageType;
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        // Exit immediately if the settings panel was closed (cmd_tx dropped).
        if matches!(cancel.try_recv(), Err(mpsc::TryRecvError::Disconnected)) {
            return None;
        }
        match port.read(buf) {
            Ok(n) => {
                for &byte in &buf[..n] {
                    if cobs.feed(byte).is_some() {
                        if let Ok(f) = decode_frame(cobs.buffer_mut()) {
                            let msg_type = f.msg_type;
                            let payload = f.payload.to_vec();
                            cobs.clear();
                            if msg_type == MessageType::LogMessage as u8 {
                                continue;
                            }
                            return Some(OwnedFrame { msg_type, payload });
                        }
                        cobs.clear();
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::TimedOut => continue,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
        }
    }
    None
}

pub fn decode_entity_info(payload: &[u8]) -> Option<SchemaEntry> {
    if payload.len() < 23 {
        return None;
    }
    let id = u16::from_le_bytes([payload[0], payload[1]]);
    let flags = payload[2];
    let entity_group = payload[3];
    // payload[4..6] = field_offset (unused in UI)
    let mut constraints = [0u8; 16];
    constraints.copy_from_slice(&payload[6..22]);
    let name_len = payload[22] as usize;
    if payload.len() < 23 + name_len {
        return None;
    }
    let name = String::from_utf8_lossy(&payload[23..23 + name_len]).into_owned();
    let mut offset = 23 + name_len;
    let mut variants = Vec::new();
    if offset < payload.len() {
        let count = payload[offset] as usize;
        offset += 1;
        for _ in 0..count {
            if offset + 2 > payload.len() {
                break;
            }
            let v = payload[offset];
            let vname_len = payload[offset + 1] as usize;
            offset += 2;
            if offset + vname_len > payload.len() {
                break;
            }
            let vname = String::from_utf8_lossy(&payload[offset..offset + vname_len]).into_owned();
            variants.push((v, vname));
            offset += vname_len;
        }
    }
    Some(SchemaEntry {
        id,
        name,
        entity_group,
        flags,
        constraints,
        variants,
    })
}

/// The `(id, value bytes)` pairs of a `ValueChunk`, up to the first torn item.
pub fn decode_value_chunk(payload: &[u8]) -> Vec<(u16, Vec<u8>)> {
    Items::<ValueBody>::new(payload)
        .map(|item| (item.id, item.value.to_vec()))
        .collect()
}

/// The error code of an `Error` response, or 0 if the payload is malformed.
pub fn error_code(payload: &[u8]) -> u8 {
    decode_body::<ErrorBody>(payload).map_or(0, |error| error.code)
}

/// True for a status response (`ResetAllResp`, `FileDeleteResp`, ...) that reports success.
pub fn status_ok(payload: &[u8]) -> bool {
    decode_body::<StatusBody>(payload).is_some_and(|status| status.status == 0)
}

/// Compute a new value by stepping dir (+1 or -1) from cur_bytes, respecting min/max constraints.
pub fn run_settings_protocol(
    port_name: String,
    tx: mpsc::Sender<SettingsMsg>,
    rx: mpsc::Receiver<SettingsCmd>,
) {
    use supren_protocol::frame::{CobsDecoder, Frame, MAX_FRAME_SIZE, encode_frame};
    use supren_protocol::messages::MessageType;

    let mut buf = [0u8; 1024];
    let mut seq: u8 = 0;

    // Retry the full connection cycle (port open + DTR + Hello) up to 6 times.
    // Each retry closes and reopens the port, triggering the firmware's
    // wait_connection() and giving it a clean decoder state — equivalent to
    // the manual close+reopen that reliably works.
    let (mut port, mut cobs) = 'connected: {
        let mut last_err = "No response from device".to_string();

        for attempt in 0..6u8 {
            if attempt > 0 {
                // Between retries: check cancel, then wait for port to be free.
                if matches!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected)) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(300));
            }

            // On the first attempt only, prime the connection: open the port,
            // let firmware run its first protocol_loop iteration (sending any
            // queued startup defmt logs and warming the USB write path), then
            // close. This ensures the real open below lands on a clean state.
            // Prime must be opened and fully closed before `p` opens — if both
            // were open simultaneously, Linux would OR their DTR signals and
            // firmware would never see the drop.
            if attempt == 0 {
                if let Ok(mut prime) = serialport::new(&port_name, SERIAL_BAUD_RATE)
                    .timeout(Duration::from_millis(50))
                    .open()
                {
                    let _ = prime.write_data_terminal_ready(true);
                    std::thread::sleep(Duration::from_millis(500));
                    // prime drops → sole fd gone → DTR falls → firmware cycles wait_connection
                }
                std::thread::sleep(Duration::from_millis(200));
            }

            let mut p = match serialport::new(&port_name, SERIAL_BAUD_RATE)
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
                let frame = Frame::new(MessageType::HelloReq as u8, seq, &[]);
                if let Ok(n) = encode_frame(frame, &mut out)
                    && p.write_all(&out[..n]).is_err()
                {
                    last_err = "Write error".to_string();
                    continue; // skip 700ms wait, retry now
                }
                seq = seq.wrapping_add(1);
            }

            let mut cobs = CobsDecoder::new();
            match read_next_proto_frame(
                &mut p,
                &mut cobs,
                &mut buf,
                Duration::from_millis(700),
                &rx,
            ) {
                Some(f) if f.msg_type == MessageType::HelloResp as u8 => {
                    match check_hello(&f.payload) {
                        Ok(()) => break 'connected (p, cobs),
                        Err(message) => last_err = message,
                    }
                }
                // None = timeout OR port error OR cancel.
                // Only exit if actually cancelled; otherwise retry.
                None => {
                    if matches!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected)) {
                        return;
                    }
                }
                _ => {} // unexpected frame — retry
            }
        }

        let _ = tx.send(SettingsMsg::Error(last_err));
        let _ = tx.send(SettingsMsg::Done);
        return;
    };

    let _ = tx.send(SettingsMsg::Connected);

    let timeout = Duration::from_secs(5);

    macro_rules! send_frame {
        ($msg_type:expr, $payload:expr) => {{
            let mut out = [0u8; MAX_FRAME_SIZE];
            let frame = Frame::new($msg_type as u8, seq, $payload);
            if let Ok(n) = encode_frame(frame, &mut out) {
                let _ = port.write_all(&out[..n]);
            }
            seq = seq.wrapping_add(1);
        }};
    }

    // GetSchema
    send_frame!(MessageType::GetSchemaReq, &[]);
    let mut schema: Vec<SchemaEntry> = Vec::new();
    let mut group_names: HashMap<u8, String> = HashMap::new();
    loop {
        let Some(f) = read_next_proto_frame(&mut port, &mut cobs, &mut buf, timeout, &rx) else {
            let _ = tx.send(SettingsMsg::Done);
            return;
        };
        if f.msg_type == MessageType::GroupInfo as u8 {
            if f.payload.len() >= 2 {
                let group_id = f.payload[0];
                let name_len = f.payload[1] as usize;
                if f.payload.len() >= 2 + name_len
                    && let Ok(name) = std::str::from_utf8(&f.payload[2..2 + name_len])
                {
                    group_names.insert(group_id, name.to_string());
                }
            }
        } else if f.msg_type == MessageType::EntityInfo as u8 {
            if let Some(entry) = decode_entity_info(&f.payload) {
                schema.push(entry);
            }
        } else if f.msg_type == MessageType::SchemaDone as u8 {
            let _ = tx.send(SettingsMsg::Schema(schema.clone(), group_names));
            break;
        }
    }

    // GetAllSettings — values are truncated to 8 bytes per the ValueChunk wire format
    send_frame!(MessageType::GetAllSettingsReq, &[]);
    loop {
        let Some(f) = read_next_proto_frame(&mut port, &mut cobs, &mut buf, timeout, &rx) else {
            let _ = tx.send(SettingsMsg::Done);
            return;
        };
        if f.msg_type == MessageType::ValueChunk as u8 {
            let vals = decode_value_chunk(&f.payload);
            if !vals.is_empty() {
                let _ = tx.send(SettingsMsg::Values(vals));
            }
        } else if f.msg_type == MessageType::GetAllDone as u8 {
            let _ = tx.send(SettingsMsg::ValuesDone);
            break;
        }
    }

    // Re-fetch full values for string/bytes settings — GetAllSettings is capped at 8 bytes.
    // GetReq returns the full value via GetResp: [id_lo, id_hi, byte0..byteN].
    let string_ids: Vec<u16> = schema
        .iter()
        .filter(|e| e.data_type() == 12)
        .map(|e| e.id)
        .collect();
    for sid in string_ids {
        if matches!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected)) {
            return;
        }
        let Some(payload) = encode_body_vec!(&IdBody { id: sid }) else {
            continue;
        };
        send_frame!(MessageType::GetReq, &payload);
        if let Some(f) =
            read_next_proto_frame(&mut port, &mut cobs, &mut buf, Duration::from_secs(2), &rx)
            && f.msg_type == MessageType::GetResp as u8
            && let Some(value) = decode_body::<ValueBody>(&f.payload)
            && value.id == sid
        {
            let _ = tx.send(SettingsMsg::Values(vec![(sid, value.value.to_vec())]));
        }
    }

    // Load all instances of every entity group so the GUI can browse without touching
    // the device's active profile.
    {
        let mut frame_buf = [0u8; MAX_FRAME_SIZE];
        let req = Frame::new(MessageType::GetAllInstancesReq as u8, seq, &[]);
        if let Ok(n) = encode_frame(req, &mut frame_buf) {
            let _ = port.write_all(&frame_buf[..n]);
        }
        seq = seq.wrapping_add(1);

        // InstanceContext payload: [entity_group: u8, instance_idx: u8]
        let mut current_group: u8 = 0;
        let mut current_instance: u8 = 0;
        let mut pending: Vec<(u16, Vec<u8>)> = Vec::new();

        loop {
            let Some(f) = read_next_proto_frame(&mut port, &mut cobs, &mut buf, timeout, &rx)
            else {
                // Matches the GetSchema/GetAllSettings loops above: a
                // timeout/disconnect mid-load must still tell the UI loading
                // ended, or it's stuck on an infinite spinner forever.
                let _ = tx.send(SettingsMsg::Done);
                return;
            };
            if f.msg_type == MessageType::InstanceContext as u8 {
                if !pending.is_empty() {
                    let _ = tx.send(SettingsMsg::InstanceBatch(
                        current_group,
                        current_instance,
                        pending.clone(),
                    ));
                    pending.clear();
                }
                if let Some(context) = decode_body::<InstanceContextBody>(&f.payload) {
                    current_group = context.entity_group;
                    current_instance = context.instance_idx;
                }
            } else if f.msg_type == MessageType::ValueChunk as u8 {
                pending.extend(decode_value_chunk(&f.payload));
            } else if f.msg_type == MessageType::GetAllDone as u8 {
                if !pending.is_empty() {
                    let _ = tx.send(SettingsMsg::InstanceBatch(
                        current_group,
                        current_instance,
                        pending,
                    ));
                }
                let _ = tx.send(SettingsMsg::AllInstancesDone);
                break;
            }
        }
    }

    // Ready — process Set commands
    loop {
        match rx.try_recv() {
            Ok(SettingsCmd::Set(id, bytes)) => {
                let len = bytes.len().min(MAX_BYTES_LEN);
                let Some(payload) = encode_body_vec!(&ValueBody {
                    id,
                    value: &bytes[..len],
                }) else {
                    continue;
                };
                send_frame!(MessageType::SetReq, &payload);

                match read_next_proto_frame(
                    &mut port,
                    &mut cobs,
                    &mut buf,
                    Duration::from_secs(2),
                    &rx,
                ) {
                    Some(f) if f.msg_type == MessageType::SetResp as u8 => {
                        let _ = tx.send(SettingsMsg::SetOk(id));
                    }
                    Some(f) if f.msg_type == MessageType::Error as u8 => {
                        let code = error_code(&f.payload);
                        let _ = tx.send(SettingsMsg::SetErr(id, format!("Error code {}", code)));
                    }
                    _ => {
                        let _ = tx.send(SettingsMsg::SetErr(id, "No response".to_string()));
                    }
                }
            }
            Ok(SettingsCmd::SetInstance(instance_idx, id, bytes)) => {
                let len = bytes.len().min(MAX_BYTES_LEN);
                let Some(payload) = encode_body_vec!(&SetInstanceBody {
                    instance_idx,
                    id,
                    value: &bytes[..len],
                }) else {
                    continue;
                };
                send_frame!(MessageType::SetInstanceReq, &payload);

                match read_next_proto_frame(
                    &mut port,
                    &mut cobs,
                    &mut buf,
                    Duration::from_secs(2),
                    &rx,
                ) {
                    Some(f) if f.msg_type == MessageType::SetResp as u8 => {
                        let _ = tx.send(SettingsMsg::SetInstanceOk(instance_idx, id));
                    }
                    Some(f) if f.msg_type == MessageType::Error as u8 => {
                        let code = error_code(&f.payload);
                        let _ = tx.send(SettingsMsg::SetInstanceErr(
                            instance_idx,
                            id,
                            format!("Error code {}", code),
                        ));
                    }
                    _ => {
                        let _ = tx.send(SettingsMsg::SetInstanceErr(
                            instance_idx,
                            id,
                            "No response".to_string(),
                        ));
                    }
                }
            }
            Ok(SettingsCmd::StartCalibration(target)) => {
                let Some(payload) = encode_body_vec!(&CalibrationBody {
                    target: target as u8,
                }) else {
                    continue;
                };
                send_frame!(MessageType::StartCalibrationReq, &payload);
                match read_next_proto_frame(
                    &mut port,
                    &mut cobs,
                    &mut buf,
                    Duration::from_secs(2),
                    &rx,
                ) {
                    Some(f) if f.msg_type == MessageType::StartCalibrationResp as u8 => {
                        let _ = tx.send(SettingsMsg::CalibrationStarted);
                    }
                    Some(f) if f.msg_type == MessageType::Error as u8 => {
                        let code = error_code(&f.payload);
                        let _ = tx.send(SettingsMsg::Error(format!("Error code {code}")));
                    }
                    _ => {
                        let _ = tx.send(SettingsMsg::Error(
                            "Calibration command received no response".to_string(),
                        ));
                    }
                }
            }
            Err(mpsc::TryRecvError::Empty) => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(mpsc::TryRecvError::Disconnected) => break,
        }
    }

    let _ = tx.send(SettingsMsg::Done);
}
