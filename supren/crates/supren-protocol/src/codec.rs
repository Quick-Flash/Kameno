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
        MessageType::GetAllSettingsReq => Some(Request::GetAllSettings),
        MessageType::GetAllTelemetryReq => Some(Request::GetAllTelemetry),
        MessageType::SetMultipleReq => {
            if payload.is_empty() {
                return None;
            }

            let count = payload[0];
            if count == 0 || count > 16 {
                return None;
            }

            let mut items = [(0u16, 0u8, [0u8; 8]); 16];
            let mut offset = 1;

            for i in 0..count as usize {
                // Need at least 11 bytes per item (2 id + 1 len + 8 value)
                if offset + 11 > payload.len() {
                    return None;
                }

                // Parse ID (u16 LE)
                let id = u16::from_le_bytes([payload[offset], payload[offset + 1]]);

                // Parse length
                let len = payload[offset + 2];
                if len > 8 {
                    return None; // Invalid length
                }

                // Parse value (always 8 bytes in wire format)
                let mut value = [0u8; 8];
                value.copy_from_slice(&payload[offset + 3..offset + 11]);

                items[i] = (id, len, value);
                offset += 11;
            }

            Some(Request::SetMultiple { count, items })
        }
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

/// Encode a SettingDescriptor as an EntityInfo payload.
///
/// Wire format:
///   [id:2][flags:1][entity_group:1][field_offset:2][constraints:16][name_len:1][name:N]
///   followed by variant block if Enum:
///   [variant_count:1]([value:1][name_len:1][name:N])...
///
/// Returns bytes written. Caller must ensure buf is large enough (128+ bytes recommended).
pub fn encode_entity_info(desc: &crate::entity::SettingDescriptor, buf: &mut [u8]) -> usize {
    let mut off = 0;

    buf[off..off + 2].copy_from_slice(&desc.id.to_le_bytes());
    off += 2;
    buf[off] = desc.flags;
    off += 1;
    buf[off] = desc.entity_group;
    off += 1;
    buf[off..off + 2].copy_from_slice(&desc.field_offset.to_le_bytes());
    off += 2;
    buf[off..off + 16].copy_from_slice(&desc.constraints);
    off += 16;

    // Name (length-prefixed)
    let name = desc.name.as_bytes();
    let name_len = name.len().min(63);
    buf[off] = name_len as u8;
    off += 1;
    buf[off..off + name_len].copy_from_slice(&name[..name_len]);
    off += name_len;

    // Enum variant block
    if let Some(variants_fn) = desc.enum_variants {
        let variants = variants_fn();
        let count = variants.len().min(32);
        buf[off] = count as u8;
        off += 1;
        for v in &variants[..count] {
            buf[off] = v.value;
            off += 1;
            let vname = v.name.as_bytes();
            let vname_len = vname.len().min(31);
            buf[off] = vname_len as u8;
            off += 1;
            buf[off..off + vname_len].copy_from_slice(&vname[..vname_len]);
            off += vname_len;
        }
    } else {
        buf[off] = 0;
        off += 1; // 0 variants
    }

    off
}

/// Encode GET_RESP or READ_RESP
pub fn encode_value_resp(id: u16, value: &[u8], buf: &mut [u8]) -> usize {
    buf[0..2].copy_from_slice(&id.to_le_bytes());
    let len = value.len().min(buf.len() - 2);
    buf[2..2 + len].copy_from_slice(&value[..len]);
    2 + len
}

/// Encode SET_RESP
pub fn encode_set_resp(id: u16, status: u8, buf: &mut [u8]) -> usize {
    buf[0..2].copy_from_slice(&id.to_le_bytes());
    buf[2] = status;
    3
}

/// Encode SET_MULTIPLE_RESP
pub fn encode_set_multiple_resp(
    success_count: u8,
    failed_count: u8,
    failed_mask: u16,
    buf: &mut [u8],
) -> usize {
    buf[0] = success_count;
    buf[1] = failed_count;
    buf[2..4].copy_from_slice(&failed_mask.to_le_bytes());
    4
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

/// Encode VALUE_CHUNK (bulk get response)
/// Format: \[count:u8, (id:u16, len:u8, value\[8\]:u8)...\]
pub fn encode_value_chunk(values: &[(u16, &[u8])], buf: &mut [u8]) -> usize {
    if values.is_empty() || values.len() > 16 {
        return 0;
    }

    buf[0] = values.len() as u8;
    let mut offset = 1;

    for (id, value) in values {
        if offset + 11 > buf.len() {
            break;
        }

        buf[offset..offset + 2].copy_from_slice(&id.to_le_bytes());
        let len = value.len().min(8);
        buf[offset + 2] = len as u8;
        buf[offset + 3..offset + 3 + len].copy_from_slice(&value[..len]);

        offset += 11;
    }

    offset
}

/// Encode GET_ALL_DONE
pub fn encode_get_all_done(total_count: u16, buf: &mut [u8]) -> usize {
    buf[0..2].copy_from_slice(&total_count.to_le_bytes());
    2
}
