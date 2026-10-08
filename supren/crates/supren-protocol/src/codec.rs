/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::messages::{CalibrationTarget, MessageType, Request};
use supren_no_panic::no_panic;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{Frame, MAX_FRAME_SIZE, MAX_PAYLOAD_SIZE, decode_frame, encode_frame};

    #[test]
    fn test_encode_value_chunk_count_correct() {
        let values: &[(u16, &[u8])] = &[(1, &[10u8]), (2, &[20u8, 21u8]), (3, &[30u8])];
        let mut buf = [0u8; VALUE_CHUNK_MAX_SIZE];
        encode_value_chunk(values, &mut buf);
        assert_eq!(buf[0], 3);
    }

    #[test]
    fn test_encode_value_chunk_trailing_slot_bytes_zeroed() {
        let values: &[(u16, &[u8])] = &[(42, &[1u8, 2u8, 3u8])];
        let mut buf = [0xFFu8; VALUE_CHUNK_MAX_SIZE];
        encode_value_chunk(values, &mut buf);
        // slot at offset=1: id(2)+len(1)+value(3)+padding(5) = 11 bytes
        assert_eq!(&buf[7..12], &[0u8; 5]);
    }

    #[test]
    fn test_encode_value_chunk_empty_returns_zero() {
        let mut buf = [0u8; VALUE_CHUNK_MAX_SIZE];
        assert_eq!(encode_value_chunk(&[], &mut buf), 0);
    }

    #[test]
    fn test_encode_value_chunk_max_items() {
        let data = [0u8; 8];
        let pairs: [(u16, &[u8]); VALUE_CHUNK_MAX_ITEMS] =
            core::array::from_fn(|i| (i as u16 + 1, data.as_slice()));
        let mut buf = [0u8; VALUE_CHUNK_MAX_SIZE];
        let len = encode_value_chunk(&pairs, &mut buf);
        assert_eq!(buf[0], VALUE_CHUNK_MAX_ITEMS as u8);
        assert_eq!(len, 1 + VALUE_CHUNK_MAX_ITEMS * 11);
    }

    #[test]
    fn test_encode_event_max_value() {
        let value = [1u8; 8];
        let mut buf = [0u8; EVENT_MAX_SIZE];
        let len = encode_event(42, &value, &mut buf);
        assert_eq!(len, 11);
        assert_eq!(buf[2], 8);
        assert_eq!(&buf[3..11], &[1u8; 8]);
    }

    #[test]
    fn test_encode_event_partial_value() {
        let value = [5u8, 6u8, 7u8];
        let mut buf = [0u8; EVENT_MAX_SIZE];
        let len = encode_event(99, &value, &mut buf);
        assert_eq!(len, 6);
        assert_eq!(buf[2], 3);
        assert_eq!(&buf[3..6], &[5u8, 6u8, 7u8]);
    }

    #[test]
    fn test_frame_roundtrip() {
        let payload = [1u8, 2u8, 3u8, 4u8, 5u8];
        let frame = Frame::new(0x42, 0x07, &payload);
        let mut out = [0u8; MAX_FRAME_SIZE];
        let len = encode_frame(frame, &mut out).unwrap();
        let decoded = decode_frame(&mut out[..len]).unwrap();
        assert_eq!(decoded.msg_type, 0x42);
        assert_eq!(decoded.seq, 0x07);
        assert_eq!(decoded.payload, &payload);
    }

    #[test]
    fn test_frame_max_payload_fits() {
        let payload = [0xABu8; MAX_PAYLOAD_SIZE];
        let frame = Frame::new(0x01, 0x00, &payload);
        let mut out = [0u8; MAX_FRAME_SIZE];
        let len = encode_frame(frame, &mut out).expect("max payload must encode without overflow");
        assert!(len <= MAX_FRAME_SIZE);
    }

    #[test]
    fn test_encode_file_entry() {
        let mut buf = [0u8; FILE_ENTRY_MAX_SIZE];
        let len = encode_file_entry(7, true, 4096, "ROCK", &mut buf);
        assert_eq!(len, 12);
        assert_eq!(u16::from_le_bytes([buf[0], buf[1]]), 7);
        assert_eq!(buf[2], 1); // is_dir
        assert_eq!(u32::from_le_bytes([buf[3], buf[4], buf[5], buf[6]]), 4096);
        assert_eq!(buf[7], 4); // name_len
        assert_eq!(&buf[8..12], b"ROCK");
    }

    #[test]
    fn test_encode_file_list_done() {
        let mut buf = [0u8; 5];
        let len = encode_file_list_done(32, true, 32, &mut buf);
        assert_eq!(len, 5);
        assert_eq!(u16::from_le_bytes([buf[0], buf[1]]), 32);
        assert_eq!(buf[2], 1);
        assert_eq!(u16::from_le_bytes([buf[3], buf[4]]), 32);
    }

    #[test]
    fn test_decode_file_list_req_roundtrip() {
        let mut payload = alloc::vec::Vec::new();
        let path = b"MUSIC/ROCK";
        payload.push(path.len() as u8);
        payload.extend_from_slice(path);
        payload.extend_from_slice(&7u16.to_le_bytes());

        let req = decode_request(MessageType::FileListReq as u8, &payload).unwrap();
        match req {
            Request::FileList {
                path: got_path,
                path_len,
                start_index,
            } => {
                assert_eq!(path_len, path.len());
                assert_eq!(&got_path[..path_len], path);
                assert_eq!(start_index, 7);
            }
            _ => panic!("wrong variant"),
        }
    }

    #[test]
    fn test_decode_file_delete_req_rejects_oversized_path() {
        let mut payload = alloc::vec::Vec::new();
        payload.push(255u8); // claims a path longer than FILE_PATH_MAX_LEN
        assert!(decode_request(MessageType::FileDeleteReq as u8, &payload).is_none());
    }

    #[test]
    fn test_decode_file_mkdir_req_roundtrip() {
        let mut payload = alloc::vec::Vec::new();
        let path = b"MUSIC/Rock";
        payload.push(path.len() as u8);
        payload.extend_from_slice(path);

        let req = decode_request(MessageType::FileMkdirReq as u8, &payload).unwrap();
        match req {
            Request::FileMkdir {
                path: got_path,
                path_len,
            } => {
                assert_eq!(path_len, path.len());
                assert_eq!(&got_path[..path_len], path);
            }
            _ => panic!("wrong variant"),
        }
    }

    #[test]
    fn test_decode_file_rename_req_roundtrip() {
        let mut payload = alloc::vec::Vec::new();
        let old_path = b"MUSIC/song.wav";
        let new_path = b"MUSIC/favorite.wav";
        payload.push(old_path.len() as u8);
        payload.extend_from_slice(old_path);
        payload.push(new_path.len() as u8);
        payload.extend_from_slice(new_path);

        let req = decode_request(MessageType::FileRenameReq as u8, &payload).unwrap();
        match req {
            Request::FileRename {
                old_path: got_old,
                old_path_len,
                new_path: got_new,
                new_path_len,
            } => {
                assert_eq!(old_path_len, old_path.len());
                assert_eq!(&got_old[..old_path_len], old_path);
                assert_eq!(new_path_len, new_path.len());
                assert_eq!(&got_new[..new_path_len], new_path);
            }
            _ => panic!("wrong variant"),
        }
    }

    #[test]
    fn test_decode_file_rename_req_rejects_truncated_new_path() {
        let mut payload = alloc::vec::Vec::new();
        let old_path = b"a.wav";
        payload.push(old_path.len() as u8);
        payload.extend_from_slice(old_path);
        payload.push(10u8); // claims a 10-byte new_path that isn't there
        assert!(decode_request(MessageType::FileRenameReq as u8, &payload).is_none());
    }

    #[test]
    fn test_decode_start_calibration_req() {
        assert!(matches!(
            decode_request(MessageType::StartCalibrationReq as u8, &[0]),
            Some(Request::StartCalibration {
                target: CalibrationTarget::Buttons
            })
        ));
        assert!(matches!(
            decode_request(MessageType::StartCalibrationReq as u8, &[1]),
            Some(Request::StartCalibration {
                target: CalibrationTarget::Sticks
            })
        ));
        assert!(decode_request(MessageType::StartCalibrationReq as u8, &[]).is_none());
        assert!(decode_request(MessageType::StartCalibrationReq as u8, &[2]).is_none());
    }
}

/// Exact buffer size required by `encode_event`: id(2) + len(1) + value(8).
pub const EVENT_MAX_SIZE: usize = 11;

/// Upper bound for `encode_entity_info`:
///   base(22) + name_len(1) + name(63) + variant_count(1) + variants(32 × (value:1 + name_len:1 + name:31))
pub const ENTITY_INFO_MAX_SIZE: usize = 22 + 1 + 63 + 1 + 32 * (1 + 1 + 31);

/// Maximum items per `encode_value_chunk` call.
pub const VALUE_CHUNK_MAX_ITEMS: usize = 16;
/// Exact buffer size required by `encode_value_chunk`: count(1) + items(N × 11).
pub const VALUE_CHUNK_MAX_SIZE: usize = 1 + VALUE_CHUNK_MAX_ITEMS * 11;

/// Decode request from frame payload
#[no_panic]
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
            if value_len > crate::entity::MAX_BYTES_LEN {
                return None;
            }
            let mut value = [0u8; crate::entity::MAX_BYTES_LEN];
            value[..value_len].copy_from_slice(&payload[2..]);
            Some(Request::Set {
                id,
                value,
                len: value_len,
            })
        }
        MessageType::SetInstanceReq => {
            // [instance_idx: u8][setting_id: u16LE][value_len: u8][value...]
            if payload.len() < 4 {
                return None;
            }
            let instance_idx = payload[0];
            let id = u16::from_le_bytes([payload[1], payload[2]]);
            let value_len = payload[3] as usize;
            if payload.len() < 4 + value_len || value_len > crate::entity::MAX_BYTES_LEN {
                return None;
            }
            let mut value = [0u8; crate::entity::MAX_BYTES_LEN];
            value[..value_len].copy_from_slice(&payload[4..4 + value_len]);
            Some(Request::SetInstance {
                instance_idx,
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
        MessageType::GetAllInstancesReq => Some(Request::GetAllInstances),
        MessageType::ResetReq => {
            if payload.len() < 2 {
                return None;
            }
            let id = u16::from_le_bytes([payload[0], payload[1]]);
            Some(Request::Reset { id })
        }
        MessageType::SyncReq => Some(Request::Sync),
        MessageType::ResetAllReq => Some(Request::ResetAll),
        MessageType::GetTaskStatsReq => Some(Request::GetTaskStats),
        MessageType::SetMultipleReq => {
            let (&count, rest) = payload.split_first()?;
            if count == 0 || count > 16 {
                return None;
            }

            // Each item is 11 bytes: 2 id + 1 len + 8 value (always 8 on the wire).
            let (chunks, _) = rest.as_chunks::<11>();
            let wanted = chunks.get(..count as usize)?;
            let mut items = [(0u16, 0u8, [0u8; 8]); 16];
            for (slot, item) in items.iter_mut().zip(wanted) {
                let len = item[2];
                if len > 8 {
                    return None; // Invalid length
                }
                let mut value = [0u8; 8];
                value.copy_from_slice(&item[3..11]);
                *slot = (u16::from_le_bytes([item[0], item[1]]), len, value);
            }

            Some(Request::SetMultiple { count, items })
        }
        MessageType::FileListReq => {
            // [path_len:u8][path:N][start_index:u16LE]
            if payload.is_empty() {
                return None;
            }
            let path_len = payload[0] as usize;
            if path_len > crate::file_ops::FILE_PATH_MAX_LEN || payload.len() < 1 + path_len + 2 {
                return None;
            }
            let mut path = [0u8; crate::file_ops::FILE_PATH_MAX_LEN];
            path[..path_len].copy_from_slice(&payload[1..1 + path_len]);
            let start_index = u16::from_le_bytes([payload[1 + path_len], payload[2 + path_len]]);
            Some(Request::FileList {
                path,
                path_len,
                start_index,
            })
        }
        MessageType::FileDeleteReq => {
            // [path_len:u8][path:N]
            if payload.is_empty() {
                return None;
            }
            let path_len = payload[0] as usize;
            if path_len > crate::file_ops::FILE_PATH_MAX_LEN || payload.len() < 1 + path_len {
                return None;
            }
            let mut path = [0u8; crate::file_ops::FILE_PATH_MAX_LEN];
            path[..path_len].copy_from_slice(&payload[1..1 + path_len]);
            Some(Request::FileDelete { path, path_len })
        }
        MessageType::FileMkdirReq => {
            // [path_len:u8][path:N]
            if payload.is_empty() {
                return None;
            }
            let path_len = payload[0] as usize;
            if path_len > crate::file_ops::FILE_PATH_MAX_LEN || payload.len() < 1 + path_len {
                return None;
            }
            let mut path = [0u8; crate::file_ops::FILE_PATH_MAX_LEN];
            path[..path_len].copy_from_slice(&payload[1..1 + path_len]);
            Some(Request::FileMkdir { path, path_len })
        }
        MessageType::FileRenameReq => {
            // [old_path_len:u8][old_path:N][new_path_len:u8][new_path:M]
            if payload.is_empty() {
                return None;
            }
            let old_path_len = payload[0] as usize;
            if old_path_len > crate::file_ops::FILE_PATH_MAX_LEN
                || payload.len() < 1 + old_path_len + 1
            {
                return None;
            }
            let mut old_path = [0u8; crate::file_ops::FILE_PATH_MAX_LEN];
            old_path[..old_path_len].copy_from_slice(&payload[1..1 + old_path_len]);

            let new_len_off = 1 + old_path_len;
            let new_path_len = payload[new_len_off] as usize;
            if new_path_len > crate::file_ops::FILE_PATH_MAX_LEN
                || payload.len() < new_len_off + 1 + new_path_len
            {
                return None;
            }
            let mut new_path = [0u8; crate::file_ops::FILE_PATH_MAX_LEN];
            new_path[..new_path_len]
                .copy_from_slice(&payload[new_len_off + 1..new_len_off + 1 + new_path_len]);

            Some(Request::FileRename {
                old_path,
                old_path_len,
                new_path,
                new_path_len,
            })
        }
        MessageType::EnterMassStorageReq => Some(Request::EnterMassStorage),
        MessageType::ExitMassStorageReq => Some(Request::ExitMassStorage),
        MessageType::StartCalibrationReq => Some(Request::StartCalibration {
            target: CalibrationTarget::from_u8(*payload.first()?)?,
        }),
        _ => None,
    }
}

/// Encode HELLO_RESP
#[no_panic]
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

/// Encode a group name as a GroupInfo payload.
///
/// Wire format: [entity_group: u8, name_len: u8, name: N bytes]
#[no_panic]
pub fn encode_group_info(entity_group: u8, name: &str, buf: &mut [u8]) -> usize {
    let name_bytes = name.as_bytes();
    let name_len = name_bytes.len().min(63);
    buf[0] = entity_group;
    buf[1] = name_len as u8;
    buf[2..2 + name_len].copy_from_slice(&name_bytes[..name_len]);
    2 + name_len
}

/// Appends bytes to a buffer, failing instead of panicking when it is full.
struct Out<'a> {
    buf: &'a mut [u8],
    len: usize,
}

impl Out<'_> {
    #[no_panic]
    fn put(&mut self, bytes: &[u8]) -> Option<()> {
        let end = self.len + bytes.len();
        self.buf.get_mut(self.len..end)?.copy_from_slice(bytes);
        self.len = end;
        Some(())
    }
}

/// At most `max` leading bytes of `bytes`.
#[no_panic]
fn prefix(bytes: &[u8], max: usize) -> &[u8] {
    bytes.get(..max).unwrap_or(bytes)
}

/// Encode a SettingDescriptor as an EntityInfo payload.
///
/// Wire format:
///   [id:2][flags:1][entity_group:1][field_offset:2][constraints:16][name_len:1][name:N]
///   followed by variant block if Enum:
///   [variant_count:1]([value:1][name_len:1][name:N])...
///
/// Returns bytes written, or 0 if `buf` is too small (`ENTITY_INFO_MAX_SIZE` always fits).
#[no_panic]
pub fn encode_entity_info(desc: &crate::entity::SettingDescriptor, buf: &mut [u8]) -> usize {
    let mut out = Out { buf, len: 0 };
    write_entity_info(desc, &mut out).map_or(0, |()| out.len)
}

#[no_panic]
fn write_entity_info(desc: &crate::entity::SettingDescriptor, out: &mut Out) -> Option<()> {
    out.put(&desc.id.to_le_bytes())?;
    out.put(&[desc.flags, desc.entity_group])?;
    out.put(&desc.field_offset.to_le_bytes())?;
    out.put(&desc.constraints)?;

    // Name (length-prefixed)
    let name = prefix(desc.name.as_bytes(), 63);
    out.put(&[name.len() as u8])?;
    out.put(name)?;

    // Enum variant block
    if let Some(variants) = desc.enum_variants {
        let variants = variants.get(..32).unwrap_or(variants);
        out.put(&[variants.len() as u8])?;
        for v in variants {
            let vname = prefix(v.name.as_bytes(), 31);
            out.put(&[v.value, vname.len() as u8])?;
            out.put(vname)?;
        }
    } else {
        out.put(&[0])?; // 0 variants
    }
    Some(())
}

/// Encode GET_RESP or READ_RESP
#[no_panic]
pub fn encode_value_resp(id: u16, value: &[u8], buf: &mut [u8]) -> usize {
    buf[0..2].copy_from_slice(&id.to_le_bytes());
    let len = value.len().min(buf.len() - 2);
    buf[2..2 + len].copy_from_slice(&value[..len]);
    2 + len
}

/// Encode SET_RESP — status byte is always 0 (errors are sent as Error frames instead).
#[no_panic]
pub fn encode_set_resp(id: u16, buf: &mut [u8]) -> usize {
    buf[0..2].copy_from_slice(&id.to_le_bytes());
    buf[2] = 0;
    3
}

/// Encode SET_MULTIPLE_RESP
#[no_panic]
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

/// Size of an ERROR payload: code, then an optional `u16` id.
pub const ERROR_MAX_SIZE: usize = 3;

/// Encode ERROR
#[no_panic]
pub fn encode_error(code: u8, id: Option<u16>, buf: &mut [u8; ERROR_MAX_SIZE]) -> usize {
    let [code_byte, id_lo, id_hi] = buf;
    *code_byte = code;
    if let Some(id) = id {
        [*id_lo, *id_hi] = id.to_le_bytes();
        3
    } else {
        1
    }
}

/// Encode VALUE_CHUNK (bulk get response).
/// Format: [count:u8, (id:u16, len:u8, value[8]:u8)...]
/// The typed buffer guarantees it can always hold up to `VALUE_CHUNK_MAX_ITEMS` items.
#[no_panic]
pub fn encode_value_chunk(values: &[(u16, &[u8])], buf: &mut [u8; VALUE_CHUNK_MAX_SIZE]) -> usize {
    if values.is_empty() {
        return 0;
    }
    let count = values.len().min(VALUE_CHUNK_MAX_ITEMS);
    buf[0] = count as u8;
    let mut offset = 1;
    for (id, value) in &values[..count] {
        buf[offset..offset + 2].copy_from_slice(&id.to_le_bytes());
        let len = value.len().min(8);
        buf[offset + 2] = len as u8;
        buf[offset + 3..offset + 3 + len].copy_from_slice(&value[..len]);
        buf[offset + 3 + len..offset + 11].fill(0);
        offset += 11;
    }
    offset
}

/// Encode RESET_ALL_RESP: [status:1]  (0 = ok)
#[no_panic]
pub fn encode_reset_all_resp(status: u8, buf: &mut [u8]) -> usize {
    buf[0] = status;
    1
}

#[no_panic]
pub fn encode_enter_mass_storage_resp(status: u8, buf: &mut [u8]) -> usize {
    buf[0] = status;
    1
}

#[no_panic]
pub fn encode_exit_mass_storage_resp(status: u8, buf: &mut [u8]) -> usize {
    buf[0] = status;
    1
}

/// Encode SYNC_RESP: [queue_len:1]
#[no_panic]
pub fn encode_sync_resp(queue_len: u8, buf: &mut [u8]) -> usize {
    buf[0] = queue_len;
    1
}

/// Encode GET_ALL_DONE
#[no_panic]
pub fn encode_get_all_done(total_count: u16, buf: &mut [u8]) -> usize {
    buf[0..2].copy_from_slice(&total_count.to_le_bytes());
    2
}

/// Encode SUB_RESP: [id:2][status:1]
#[no_panic]
pub fn encode_sub_resp(id: u16, status: u8, buf: &mut [u8]) -> usize {
    buf[0..2].copy_from_slice(&id.to_le_bytes());
    buf[2] = status;
    3
}

/// Encode LIST_SUBS_RESP: [count:1, (id:u16, rate_hz:u16)...]
#[no_panic]
pub fn encode_list_subs_resp(subs: &[(u16, u16)], buf: &mut [u8]) -> usize {
    let count = subs.len().min(16);
    buf[0] = count as u8;
    let mut off = 1;
    for (id, rate_hz) in &subs[..count] {
        buf[off..off + 2].copy_from_slice(&id.to_le_bytes());
        buf[off + 2..off + 4].copy_from_slice(&rate_hz.to_le_bytes());
        off += 4;
    }
    off
}

/// Encode EVENT: [id:2][len:1][value:N]
/// The typed buffer guarantees the 11-byte capacity needed for a full event.
#[no_panic]
pub fn encode_event(id: u16, value: &[u8], buf: &mut [u8; EVENT_MAX_SIZE]) -> usize {
    buf[0..2].copy_from_slice(&id.to_le_bytes());
    let len = value.len().min(8);
    buf[2] = len as u8;
    buf[3..3 + len].copy_from_slice(&value[..len]);
    3 + len
}

/// Max payload for a single `TaskStatFrame` (23-byte header + up to 64-byte name).
pub const TASK_STAT_FRAME_MAX_SIZE: usize = 87;

/// Encode TASK_STAT_FRAME:
/// [index:1][core:1][cpu_x10:4LE][run_count:4LE][missed:4LE][max_late:4LE]
/// [max_poll:4LE][name_len:1][name:N]
#[no_panic]
pub fn encode_task_stat_frame(
    index: u8,
    core: u8,
    cpu_x10: u32,
    run_count: u32,
    missed_deadlines: u32,
    max_lateness_ticks: u32,
    max_poll_ticks: u32,
    name: &str,
    buf: &mut [u8],
) -> usize {
    buf[0] = index;
    buf[1] = core;
    buf[2..6].copy_from_slice(&cpu_x10.to_le_bytes());
    buf[6..10].copy_from_slice(&run_count.to_le_bytes());
    buf[10..14].copy_from_slice(&missed_deadlines.to_le_bytes());
    buf[14..18].copy_from_slice(&max_lateness_ticks.to_le_bytes());
    buf[18..22].copy_from_slice(&max_poll_ticks.to_le_bytes());
    let name_bytes = name.as_bytes();
    let name_len = name_bytes.len().min(64) as u8;
    buf[22] = name_len;
    buf[23..23 + name_len as usize].copy_from_slice(&name_bytes[..name_len as usize]);
    23 + name_len as usize
}

/// Max payload for a single `FileEntry` frame: index(2)+is_dir(1)+size(4)+name_len(1)+name(N).
pub const FILE_ENTRY_MAX_SIZE: usize = 2 + 1 + 4 + 1 + crate::file_ops::FILE_NAME_MAX_LEN;

/// Encode FILE_ENTRY: [index:u16LE][is_dir:u8][size:u32LE][name_len:u8][name:N]
#[no_panic]
pub fn encode_file_entry(index: u16, is_dir: bool, size: u32, name: &str, buf: &mut [u8]) -> usize {
    buf[0..2].copy_from_slice(&index.to_le_bytes());
    buf[2] = is_dir as u8;
    buf[3..7].copy_from_slice(&size.to_le_bytes());
    let name_bytes = name.as_bytes();
    let name_len = name_bytes.len().min(crate::file_ops::FILE_NAME_MAX_LEN);
    buf[7] = name_len as u8;
    buf[8..8 + name_len].copy_from_slice(&name_bytes[..name_len]);
    8 + name_len
}

/// Encode FILE_LIST_DONE: [total_returned:u16LE][has_more:u8][next_start_index:u16LE]
#[no_panic]
pub fn encode_file_list_done(
    total_returned: u16,
    has_more: bool,
    next_start_index: u16,
    buf: &mut [u8],
) -> usize {
    buf[0..2].copy_from_slice(&total_returned.to_le_bytes());
    buf[2] = has_more as u8;
    buf[3..5].copy_from_slice(&next_start_index.to_le_bytes());
    5
}

/// Encode FILE_DELETE_RESP/FILE_MKDIR_RESP/FILE_RENAME_RESP, all just [status:u8].
#[no_panic]
pub fn encode_file_status_resp(status: u8, buf: &mut [u8]) -> usize {
    buf[0] = status;
    1
}
