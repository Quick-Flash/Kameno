/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::HashMap;
use std::sync::mpsc;
use std::time::Duration;

use super::super::SERIAL_BAUD_RATE;
use super::{SchemaEntry, SettingsCmd, SettingsMsg};
use supren_protocol::body::{
    CalibrationBody, DoneBody, EntityInfoBody, EnumVariantBody, ErrorBody, GroupInfoBody, IdBody,
    InstanceContextBody, SetInstanceBody, StatusBody, ValueBody, decode_body,
};
use supren_protocol::codec::decode_hello_resp;
use supren_protocol::entity::MAX_BYTES_LEN;
use supren_protocol::messages::PROTOCOL_VERSION;

// ── Settings protocol helpers ─────────────────────────────────────────────────

pub use super::super::protocol_io::{CommandReceiver, FrameReader, OwnedFrame};
use super::super::protocol_io::{decode_value_chunk, write_request};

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

pub fn read_next_proto_frame<T>(
    port: &mut Box<dyn serialport::SerialPort>,
    reader: &mut FrameReader,
    timeout: Duration,
    cancel: &mut CommandReceiver<T>,
    seq: u8,
) -> Option<OwnedFrame> {
    reader.read_matching(port, seq, timeout, || cancel.is_disconnected())
}

pub fn decode_entity_info(payload: &[u8]) -> Option<SchemaEntry> {
    let body: EntityInfoBody<Vec<EnumVariantBody>> = decode_body(payload)?;
    Some(SchemaEntry {
        id: body.id,
        name: String::from_utf8_lossy(body.name).into_owned(),
        entity_group: body.entity_group,
        flags: body.flags,
        constraints: body.constraints,
        variants: body
            .variants
            .into_iter()
            .map(|variant| {
                (
                    variant.value,
                    String::from_utf8_lossy(variant.name).into_owned(),
                )
            })
            .collect(),
    })
}

/// The error code of an `Error` response, or 0 if the payload is malformed.
pub fn error_code(payload: &[u8]) -> u8 {
    decode_body::<ErrorBody>(payload).map_or(0, |error| error.code)
}

/// True for a status response (`ResetAllResp`, `FileDeleteResp`, ...) that reports success.
pub fn status_ok(payload: &[u8]) -> bool {
    decode_body::<StatusBody>(payload).is_some_and(|status| status.status == 0)
}

/// Connect, load settings, and process each queued command once.
pub fn run_settings_protocol(
    port_name: String,
    tx: mpsc::Sender<SettingsMsg>,
    rx: mpsc::Receiver<SettingsCmd>,
) {
    use supren_protocol::messages::MessageType;

    let mut rx = CommandReceiver::new(rx);
    let mut seq: u8 = 0;

    // Retry the full connection cycle (port open + DTR + Hello) up to 6 times.
    // Each retry closes and reopens the port, triggering the firmware's
    // wait_connection() and giving it a clean decoder state — equivalent to
    // the manual close+reopen that reliably works.
    let (mut port, mut reader) = 'connected: {
        let mut last_err = "No response from device".to_string();

        for attempt in 0..6u8 {
            if attempt > 0 {
                // Between retries: check cancel, then wait for port to be free.
                if rx.is_disconnected() {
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

            if write_request(&mut p, &mut seq, MessageType::HelloReq, &[]).is_err() {
                last_err = "Write error".to_string();
                continue;
            }

            let mut reader = FrameReader::new();
            match read_next_proto_frame(
                &mut p,
                &mut reader,
                Duration::from_millis(700),
                &mut rx,
                seq.wrapping_sub(1),
            ) {
                Some(f) if f.msg_type == MessageType::HelloResp as u8 => {
                    match check_hello(&f.payload) {
                        Ok(()) => break 'connected (p, reader),
                        Err(message) => last_err = message,
                    }
                }
                // None = timeout OR port error OR cancel.
                // Only exit if actually cancelled; otherwise retry.
                None if rx.is_disconnected() => return,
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
            if write_request(&mut port, &mut seq, $msg_type, $payload).is_err() {
                let _ = tx.send(SettingsMsg::Error("Write error".to_string()));
                let _ = tx.send(SettingsMsg::Done);
                return;
            }
        }};
    }

    macro_rules! require_body {
        ($body:expr) => {
            match $body {
                Some(body) => body,
                None => {
                    let _ = tx.send(SettingsMsg::Error(
                        "Malformed settings response".to_string(),
                    ));
                    let _ = tx.send(SettingsMsg::Done);
                    return;
                }
            }
        };
    }

    // GetSchema
    send_frame!(MessageType::GetSchemaReq, &[]);
    let mut schema: Vec<SchemaEntry> = Vec::new();
    let mut group_names: HashMap<u8, String> = HashMap::new();
    loop {
        let Some(f) = read_next_proto_frame(
            &mut port,
            &mut reader,
            timeout,
            &mut rx,
            seq.wrapping_sub(1),
        ) else {
            let _ = tx.send(SettingsMsg::Done);
            return;
        };
        if f.msg_type == MessageType::GroupInfo as u8 {
            let body = require_body!(decode_body::<GroupInfoBody>(&f.payload));
            group_names.insert(
                body.entity_group,
                String::from_utf8_lossy(body.name).into_owned(),
            );
        } else if f.msg_type == MessageType::EntityInfo as u8 {
            schema.push(require_body!(decode_entity_info(&f.payload)));
        } else if f.msg_type == MessageType::Error as u8 {
            let _ = tx.send(SettingsMsg::Error(format!(
                "Schema failed: error code {}",
                error_code(&f.payload)
            )));
            let _ = tx.send(SettingsMsg::Done);
            return;
        } else if f.msg_type == MessageType::SchemaDone as u8 {
            require_body!(f.payload.is_empty().then_some(()));
            let _ = tx.send(SettingsMsg::Schema(schema.clone(), group_names));
            break;
        }
    }

    // Scalars arrive in ValueChunk; Bytes arrive individually in full GetResp bodies.
    send_frame!(MessageType::GetAllSettingsReq, &[]);
    loop {
        let Some(f) = read_next_proto_frame(
            &mut port,
            &mut reader,
            timeout,
            &mut rx,
            seq.wrapping_sub(1),
        ) else {
            let _ = tx.send(SettingsMsg::Done);
            return;
        };
        if f.msg_type == MessageType::ValueChunk as u8 {
            let vals = require_body!(decode_value_chunk(&f.payload));
            if !vals.is_empty() {
                let _ = tx.send(SettingsMsg::Values(vals));
            }
        } else if f.msg_type == MessageType::GetResp as u8 {
            let value = require_body!(decode_body::<ValueBody>(&f.payload));
            let _ = tx.send(SettingsMsg::Values(vec![(value.id, value.value.to_vec())]));
        } else if f.msg_type == MessageType::GetAllDone as u8 {
            require_body!(decode_body::<DoneBody>(&f.payload));
            let _ = tx.send(SettingsMsg::ValuesDone);
            break;
        } else if f.msg_type == MessageType::Error as u8 {
            let _ = tx.send(SettingsMsg::Error(format!(
                "Settings failed: error code {}",
                error_code(&f.payload)
            )));
            let _ = tx.send(SettingsMsg::Done);
            return;
        }
    }

    // Load all instances of every entity group so the GUI can browse without touching
    // the device's active profile.
    {
        send_frame!(MessageType::GetAllInstancesReq, &[]);

        // InstanceContext identifies following ValueChunk frames.
        let mut current_group: u8 = 0;
        let mut current_instance: u8 = 0;
        let mut pending: Vec<(u16, Vec<u8>)> = Vec::new();

        loop {
            let Some(f) = read_next_proto_frame(
                &mut port,
                &mut reader,
                timeout,
                &mut rx,
                seq.wrapping_sub(1),
            ) else {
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
                let context = require_body!(decode_body::<InstanceContextBody>(&f.payload));
                current_group = context.entity_group;
                current_instance = context.instance_idx;
            } else if f.msg_type == MessageType::ValueChunk as u8 {
                pending.extend(require_body!(decode_value_chunk(&f.payload)));
            } else if f.msg_type == MessageType::GetResp as u8 {
                let value = require_body!(decode_body::<ValueBody>(&f.payload));
                pending.push((value.id, value.value.to_vec()));
            } else if f.msg_type == MessageType::GetAllDone as u8 {
                require_body!(decode_body::<DoneBody>(&f.payload));
                if !pending.is_empty() {
                    let _ = tx.send(SettingsMsg::InstanceBatch(
                        current_group,
                        current_instance,
                        pending,
                    ));
                }
                let _ = tx.send(SettingsMsg::AllInstancesDone);
                break;
            } else if f.msg_type == MessageType::Error as u8 {
                let _ = tx.send(SettingsMsg::Error(format!(
                    "Instances failed: error code {}",
                    error_code(&f.payload)
                )));
                let _ = tx.send(SettingsMsg::Done);
                return;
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
                    &mut reader,
                    Duration::from_secs(2),
                    &mut rx,
                    seq.wrapping_sub(1),
                ) {
                    Some(f)
                        if f.msg_type == MessageType::SetResp as u8
                            && decode_body::<IdBody>(&f.payload)
                                .is_some_and(|body| body.id == id) =>
                    {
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
                    &mut reader,
                    Duration::from_secs(2),
                    &mut rx,
                    seq.wrapping_sub(1),
                ) {
                    Some(f)
                        if f.msg_type == MessageType::SetResp as u8
                            && decode_body::<IdBody>(&f.payload)
                                .is_some_and(|body| body.id == id) =>
                    {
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
                    &mut reader,
                    Duration::from_secs(2),
                    &mut rx,
                    seq.wrapping_sub(1),
                ) {
                    Some(f)
                        if f.msg_type == MessageType::StartCalibrationResp as u8
                            && status_ok(&f.payload) =>
                    {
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
