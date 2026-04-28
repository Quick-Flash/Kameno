/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::messages::{MessageType, Request};

/// Decode request from frame payload
pub fn decode_request(msg_type: u8, payload: &[u8]) -> Option<Request> {
    let msg_type = MessageType::from_u8(msg_type)?;

    match msg_type {
        MessageType::HelloReq => Some(Request::Hello),
        MessageType::GetSchemaReq => Some(Request::GetSchema),
        MessageType::DescribeReq => {
            if payload.len() < 2 {
                return None;
            }
            let id = u16::from_le_bytes([payload[0], payload[1]]);
            Some(Request::Describe { id })
        }
        MessageType::GetReq => {
            if payload.len() < 2 {
                return None;
            }
            let id = u16::from_le_bytes([payload[0], payload[1]]);
            Some(Request::Get { id })
        }
        MessageType::SetReq => {
            if payload.len() < 2 {
                return None;
            }
            let id = u16::from_le_bytes([payload[0], payload[1]]);
            let value_len = payload.len() - 2;
            let mut value = [0u8; 64];
            value[..value_len].copy_from_slice(&payload[2..]);
            Some(Request::Set {
                id,
                value,
                len: value_len,
            })
        }
        MessageType::ReadReq => {
            if payload.len() < 2 {
                return None;
            }
            let id = u16::from_le_bytes([payload[0], payload[1]]);
            Some(Request::Read { id })
        }
        MessageType::SubReq => {
            if payload.len() < 4 {
                return None;
            }
            let id = u16::from_le_bytes([payload[0], payload[1]]);
            let rate_hz = u16::from_le_bytes([payload[2], payload[3]]);
            Some(Request::Subscribe { id, rate_hz })
        }
        MessageType::UnsubReq => {
            if payload.len() < 2 {
                return None;
            }
            let id = u16::from_le_bytes([payload[0], payload[1]]);
            Some(Request::Unsubscribe { id })
        }
        MessageType::ListSubsReq => Some(Request::ListSubscriptions),
        _ => None,
    }
}

/// Encode HELLO_RESP
pub fn encode_hello_resp(
    device_id: u32,
    fw_version: u32,
    schema_hash: u32,
    buf: &mut [u8],
) -> usize {
    buf[0..4].copy_from_slice(&device_id.to_le_bytes());
    buf[4..8].copy_from_slice(&fw_version.to_le_bytes());
    buf[8..12].copy_from_slice(&schema_hash.to_le_bytes());
    12
}

// TODO: encode_entity_info needs to be redesigned for new descriptor types
// For now, schema encoding will need to be handled separately for
// SettingDescriptor, TelemetryDescriptor, and CommandDescriptor

/// Encode GET_RESP or READ_RESP
pub fn encode_value_resp(id: u16, value: &[u8], buf: &mut [u8]) -> usize {
    buf[0..2].copy_from_slice(&id.to_le_bytes());
    let len = value.len().min(buf.len() - 2);
    buf[2..2 + len].copy_from_slice(&value[..len]);
    2 + len
}

/// Encode SET_RESP
pub fn encode_set_resp(status: u8, buf: &mut [u8]) -> usize {
    buf[0] = status;
    1
}

/// Encode ERROR
pub fn encode_error(code: u8, id: Option<u16>, buf: &mut [u8]) -> usize {
    buf[0] = code;
    if let Some(id) = id {
        buf[1..3].copy_from_slice(&id.to_le_bytes());
        3
    } else {
        1
    }
}
