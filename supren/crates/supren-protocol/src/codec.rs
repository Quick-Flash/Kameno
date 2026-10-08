/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::body::{
    CalibrationBody, DoneBody, ErrorBody, FileListBody, IdBody, InstanceContextBody, Items,
    PathBody, RenameBody, SET_ITEM_MAX_VALUE, SET_MULTIPLE_MAX_ITEMS, SetInstanceBody, SetItem,
    SetMultipleRespBody, StatusBody, SubRespBody, SubscribeBody, SyncBody, ValueBody, decode_body,
    encode_body, push_item,
};
use crate::messages::{CalibrationTarget, HelloInfo, MessageType, Request};
use serde::Serialize;
use supren_no_panic::no_panic;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{Frame, MAX_FRAME_SIZE, MAX_PAYLOAD_SIZE, decode_frame, encode_frame};

    #[test]
    fn hello_round_trips_with_the_protocol_version_first() {
        let info = HelloInfo {
            protocol_version: crate::messages::PROTOCOL_VERSION,
            device_id: u32::MAX,
            fw_version: 0x0102_0304,
            schema_hash: 0xDEAD_BEEF,
        };
        let mut buf = [0u8; HELLO_MAX_SIZE];
        let n = encode_hello_resp(&info, &mut buf);
        assert!(n > 0 && n <= HELLO_MAX_SIZE);
        assert_eq!(decode_hello_resp(&buf[..n]), Some(info));
        // The version is the first field, so it reads on its own.
        assert_eq!(buf[0], crate::messages::PROTOCOL_VERSION as u8);
        assert_eq!(decode_hello_resp(&buf[..n - 1]), None);
        assert_eq!(encode_hello_resp(&info, &mut buf[..3]), 0);
    }

    fn chunk_items(payload: &[u8]) -> (alloc::vec::Vec<(u16, alloc::vec::Vec<u8>)>, bool) {
        let mut list = Items::<ValueBody>::new(payload);
        let items = (&mut list).map(|v| (v.id, v.value.to_vec())).collect();
        (items, list.is_malformed())
    }

    #[test]
    fn value_chunk_round_trips_and_cuts_values_to_eight_bytes() {
        let long = [7u8; 20];
        let values: &[(u16, &[u8])] = &[(1, &[10u8]), (300, &[20u8, 21u8]), (3, &long)];
        let mut buf = [0u8; VALUE_CHUNK_MAX_SIZE];
        let len = encode_value_chunk(values, &mut buf);
        let (items, malformed) = chunk_items(&buf[..len]);
        assert!(!malformed);
        assert_eq!(items.len(), 3);
        assert_eq!(items[1], (300, alloc::vec![20, 21]));
        assert_eq!(items[2], (3, alloc::vec![7; 8]));
    }

    #[test]
    fn value_chunk_empty_returns_zero() {
        let mut buf = [0u8; VALUE_CHUNK_MAX_SIZE];
        assert_eq!(encode_value_chunk(&[], &mut buf), 0);
    }

    #[test]
    fn value_chunk_holds_the_maximum_items_in_its_buffer() {
        // Largest ids (3-byte varint) with full 8-byte values: the worst case.
        let data = [0xFFu8; 8];
        let pairs: [(u16, &[u8]); VALUE_CHUNK_MAX_ITEMS + 4] =
            core::array::from_fn(|i| (u16::MAX - i as u16, data.as_slice()));
        let mut buf = [0u8; VALUE_CHUNK_MAX_SIZE];
        let len = encode_value_chunk(&pairs, &mut buf);
        assert_eq!(len, VALUE_CHUNK_MAX_SIZE);
        assert_eq!(chunk_items(&buf[..len]).0.len(), VALUE_CHUNK_MAX_ITEMS);
    }

    #[test]
    fn a_torn_chunk_is_reported_malformed() {
        let mut buf = [0u8; VALUE_CHUNK_MAX_SIZE];
        let len = encode_value_chunk(&[(1, &[1, 2, 3]), (2, &[4])], &mut buf);
        let (items, malformed) = chunk_items(&buf[..len - 1]);
        assert_eq!(items.len(), 1);
        assert!(malformed);
    }

    #[test]
    fn event_round_trips() {
        let mut buf = [0u8; EVENT_MAX_SIZE];
        let len = encode_event(65_000, &[1u8; 12], &mut buf);
        assert_eq!(len, EVENT_MAX_SIZE);
        let event: ValueBody = decode_body(&buf[..len]).unwrap();
        assert_eq!((event.id, event.value), (65_000, &[1u8; 8][..]));
        let len = encode_event(99, &[5, 6, 7], &mut buf);
        let event: ValueBody = decode_body(&buf[..len]).unwrap();
        assert_eq!((event.id, event.value), (99, &[5u8, 6, 7][..]));
    }

    #[test]
    fn small_responses_round_trip() {
        let mut buf = [0u8; 16];
        let n = encode_set_resp(513, &mut buf);
        assert_eq!(decode_body::<IdBody>(&buf[..n]), Some(IdBody { id: 513 }));
        let n = encode_set_multiple_resp(3, 1, 0b100, &mut buf);
        assert_eq!(
            decode_body(&buf[..n]),
            Some(SetMultipleRespBody {
                success_count: 3,
                failed_count: 1,
                failed_mask: 0b100
            })
        );
        let n = encode_get_all_done(1234, &mut buf);
        assert_eq!(decode_body(&buf[..n]), Some(DoneBody { total_count: 1234 }));
        let n = encode_sub_resp(7, 2, &mut buf);
        assert_eq!(
            decode_body(&buf[..n]),
            Some(SubRespBody { id: 7, status: 2 })
        );
        let n = encode_sync_resp(4, &mut buf);
        assert_eq!(decode_body(&buf[..n]), Some(SyncBody { queue_len: 4 }));
        let n = encode_reset_all_resp(0, &mut buf);
        assert_eq!(decode_body(&buf[..n]), Some(StatusBody { status: 0 }));
        let n = encode_instance_context(2, 5, &mut buf);
        assert_eq!(
            decode_body(&buf[..n]),
            Some(InstanceContextBody {
                entity_group: 2,
                instance_idx: 5
            })
        );
        // Too small a buffer gives 0 rather than a panic.
        assert_eq!(encode_set_resp(513, &mut buf[..1]), 0);
    }

    #[test]
    fn error_with_and_without_an_entity_round_trips_inside_its_buffer() {
        let mut buf = [0u8; ERROR_MAX_SIZE];
        let n = encode_error(5, None, &mut buf);
        assert_eq!(
            decode_body(&buf[..n]),
            Some(ErrorBody { code: 5, id: None })
        );
        let n = encode_error(9, Some(u16::MAX), &mut buf);
        assert_eq!(n, ERROR_MAX_SIZE);
        assert_eq!(
            decode_body(&buf[..n]),
            Some(ErrorBody {
                code: 9,
                id: Some(u16::MAX)
            })
        );
    }

    #[test]
    fn list_subscriptions_response_round_trips() {
        let mut buf = [0u8; 100];
        let n = encode_list_subs_resp(&[(1, 10), (400, 60)], &mut buf);
        let mut list = Items::<SubscribeBody>::new(&buf[..n]);
        let subs: alloc::vec::Vec<_> = (&mut list).collect();
        assert!(!list.is_malformed());
        assert_eq!(subs.len(), 2);
        assert_eq!((subs[1].id, subs[1].rate_hz), (400, 60));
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

    fn body<T: serde::Serialize>(value: &T) -> ([u8; 256], usize) {
        let mut buf = [0u8; 256];
        let n = crate::body::encode_body(value, &mut buf).unwrap();
        (buf, n)
    }

    #[test]
    fn test_decode_file_list_req_roundtrip() {
        let path = b"MUSIC/ROCK";
        let (buf, n) = body(&FileListBody {
            path,
            start_index: 7,
        });
        match decode_request(MessageType::FileListReq as u8, &buf[..n]).unwrap() {
            Request::FileList {
                path: got_path,
                path_len,
                start_index,
            } => {
                assert_eq!(&got_path[..path_len], path);
                assert_eq!(start_index, 7);
            }
            _ => panic!("wrong variant"),
        }
    }

    #[test]
    fn test_decode_file_delete_req_rejects_oversized_path() {
        let long = [b'a'; crate::file_ops::FILE_PATH_MAX_LEN + 1];
        let (buf, n) = body(&PathBody { path: &long });
        assert!(decode_request(MessageType::FileDeleteReq as u8, &buf[..n]).is_none());
        // Claims a path that is not there.
        assert!(decode_request(MessageType::FileDeleteReq as u8, &[200]).is_none());
    }

    #[test]
    fn test_decode_file_mkdir_req_roundtrip() {
        let path = b"MUSIC/Rock";
        let (buf, n) = body(&PathBody { path });
        match decode_request(MessageType::FileMkdirReq as u8, &buf[..n]).unwrap() {
            Request::FileMkdir {
                path: got_path,
                path_len,
            } => assert_eq!(&got_path[..path_len], path),
            _ => panic!("wrong variant"),
        }
    }

    #[test]
    fn test_decode_file_rename_req_roundtrip() {
        let (old_path, new_path) = (b"MUSIC/song.wav", b"MUSIC/favorite.wav");
        let (buf, n) = body(&RenameBody { old_path, new_path });
        match decode_request(MessageType::FileRenameReq as u8, &buf[..n]).unwrap() {
            Request::FileRename {
                old_path: got_old,
                old_path_len,
                new_path: got_new,
                new_path_len,
            } => {
                assert_eq!(&got_old[..old_path_len], old_path);
                assert_eq!(&got_new[..new_path_len], new_path);
            }
            _ => panic!("wrong variant"),
        }
    }

    #[test]
    fn test_decode_file_rename_req_rejects_truncated_new_path() {
        let (buf, n) = body(&RenameBody {
            old_path: b"a.wav",
            new_path: b"b.wav",
        });
        assert!(decode_request(MessageType::FileRenameReq as u8, &buf[..n - 2]).is_none());
        // Trailing bytes are rejected too.
        let mut extra = buf;
        extra[n] = 9;
        assert!(decode_request(MessageType::FileRenameReq as u8, &extra[..n + 1]).is_none());
    }

    #[test]
    fn test_decode_start_calibration_req() {
        let target = |t: u8| body(&CalibrationBody { target: t });
        let (buf, n) = target(0);
        assert!(matches!(
            decode_request(MessageType::StartCalibrationReq as u8, &buf[..n]),
            Some(Request::StartCalibration {
                target: CalibrationTarget::Buttons
            })
        ));
        let (buf, n) = target(1);
        assert!(matches!(
            decode_request(MessageType::StartCalibrationReq as u8, &buf[..n]),
            Some(Request::StartCalibration {
                target: CalibrationTarget::Sticks
            })
        ));
        assert!(decode_request(MessageType::StartCalibrationReq as u8, &[]).is_none());
        let (buf, n) = target(2);
        assert!(decode_request(MessageType::StartCalibrationReq as u8, &buf[..n]).is_none());
    }

    #[test]
    fn settings_requests_round_trip() {
        let (buf, n) = body(&ValueBody {
            id: 300,
            value: &[1, 2, 3],
        });
        match decode_request(MessageType::SetReq as u8, &buf[..n]).unwrap() {
            Request::Set { id, value, len } => {
                assert_eq!((id, &value[..len]), (300, &[1u8, 2, 3][..]))
            }
            _ => panic!("wrong variant"),
        }
        let too_long = [0u8; crate::entity::MAX_BYTES_LEN + 1];
        let (buf, n) = body(&ValueBody {
            id: 1,
            value: &too_long,
        });
        assert!(decode_request(MessageType::SetReq as u8, &buf[..n]).is_none());

        let (buf, n) = body(&SetInstanceBody {
            instance_idx: 3,
            id: 70,
            value: &[9],
        });
        assert!(matches!(
            decode_request(MessageType::SetInstanceReq as u8, &buf[..n]),
            Some(Request::SetInstance {
                instance_idx: 3,
                id: 70,
                len: 1,
                ..
            })
        ));
        let (buf, n) = body(&SubscribeBody { id: 5, rate_hz: 20 });
        assert!(matches!(
            decode_request(MessageType::SubReq as u8, &buf[..n]),
            Some(Request::Subscribe { id: 5, rate_hz: 20 })
        ));
        let (buf, n) = body(&IdBody { id: 65_000 });
        assert!(matches!(
            decode_request(MessageType::GetReq as u8, &buf[..n]),
            Some(Request::Get { id: 65_000 })
        ));
        assert!(decode_request(MessageType::GetReq as u8, &[]).is_none());
    }

    #[test]
    fn set_multiple_round_trips_and_enforces_its_limits() {
        let mut buf = [0u8; 200];
        let mut len = 0;
        for id in 0..3u16 {
            len = push_item(
                &SetItem {
                    id: id + 100,
                    value: &[id as u8; 4],
                },
                &mut buf,
                len,
            )
            .unwrap();
        }
        match decode_request(MessageType::SetMultipleReq as u8, &buf[..len]).unwrap() {
            Request::SetMultiple { count, items } => {
                assert_eq!(count, 3);
                assert_eq!(items[2], (102, 4, [2, 2, 2, 2, 0, 0, 0, 0]));
            }
            _ => panic!("wrong variant"),
        }
        assert!(decode_request(MessageType::SetMultipleReq as u8, &[]).is_none());
        // A ninth value byte does not fit an item.
        let mut long = [0u8; 40];
        let n = push_item(
            &SetItem {
                id: 1,
                value: &[0; 9],
            },
            &mut long,
            0,
        )
        .unwrap();
        assert!(decode_request(MessageType::SetMultipleReq as u8, &long[..n]).is_none());
        // Seventeen items are too many.
        let mut many = [0u8; 200];
        let mut n = 0;
        for _ in 0..17 {
            n = push_item(&SetItem { id: 1, value: &[1] }, &mut many, n).unwrap();
        }
        assert!(decode_request(MessageType::SetMultipleReq as u8, &many[..n]).is_none());
    }
}

/// Exact buffer size required by `encode_event`: id(3) + len(1) + value(8).
pub const EVENT_MAX_SIZE: usize = VALUE_ITEM_MAX_SIZE;

/// Upper bound for `encode_entity_info`:
///   base(22) + name_len(1) + name(63) + variant_count(1) + variants(32 × (value:1 + name_len:1 + name:31))
pub const ENTITY_INFO_MAX_SIZE: usize = 22 + 1 + 63 + 1 + 32 * (1 + 1 + 31);

/// Maximum items per `encode_value_chunk` call.
pub const VALUE_CHUNK_MAX_ITEMS: usize = 16;
/// Exact buffer size required by `encode_value_chunk`: count(1) + items(N × 11).
pub const VALUE_CHUNK_MAX_SIZE: usize = VALUE_CHUNK_MAX_ITEMS * VALUE_ITEM_MAX_SIZE;

/// One list item: a 3-byte varint id, a 1-byte length and up to 8 value bytes.
const VALUE_ITEM_MAX_SIZE: usize = 3 + 1 + SET_ITEM_MAX_VALUE;

/// Copies `bytes` into a fixed array, `None` if it is longer than `N`.
#[no_panic]
fn to_array<const N: usize>(bytes: &[u8]) -> Option<[u8; N]> {
    let mut array = [0u8; N];
    array.get_mut(..bytes.len())?.copy_from_slice(bytes);
    Some(array)
}

/// Decode request from frame payload
#[no_panic]
pub fn decode_request(msg_type: u8, payload: &[u8]) -> Option<Request> {
    const PATH: usize = crate::file_ops::FILE_PATH_MAX_LEN;
    let msg_type = MessageType::from_u8(msg_type)?;

    match msg_type {
        MessageType::HelloReq => Some(Request::Hello),
        MessageType::GetSchemaReq => Some(Request::GetSchema),
        MessageType::DescribeReq => Some(Request::Describe {
            id: decode_body::<IdBody>(payload)?.id,
        }),
        MessageType::GetReq => Some(Request::Get {
            id: decode_body::<IdBody>(payload)?.id,
        }),
        MessageType::SetReq => {
            let ValueBody { id, value } = decode_body(payload)?;
            Some(Request::Set {
                id,
                value: to_array(value)?,
                len: value.len(),
            })
        }
        MessageType::SetInstanceReq => {
            let SetInstanceBody {
                instance_idx,
                id,
                value,
            } = decode_body(payload)?;
            Some(Request::SetInstance {
                instance_idx,
                id,
                value: to_array(value)?,
                len: value.len(),
            })
        }
        MessageType::ReadReq => Some(Request::Read {
            id: decode_body::<IdBody>(payload)?.id,
        }),
        MessageType::SubReq => {
            let SubscribeBody { id, rate_hz } = decode_body(payload)?;
            Some(Request::Subscribe { id, rate_hz })
        }
        MessageType::UnsubReq => Some(Request::Unsubscribe {
            id: decode_body::<IdBody>(payload)?.id,
        }),
        MessageType::ListSubsReq => Some(Request::ListSubscriptions),
        MessageType::GetAllSettingsReq => Some(Request::GetAllSettings),
        MessageType::GetAllTelemetryReq => Some(Request::GetAllTelemetry),
        MessageType::GetAllInstancesReq => Some(Request::GetAllInstances),
        MessageType::ResetReq => Some(Request::Reset {
            id: decode_body::<IdBody>(payload)?.id,
        }),
        MessageType::SyncReq => Some(Request::Sync),
        MessageType::ResetAllReq => Some(Request::ResetAll),
        MessageType::GetTaskStatsReq => Some(Request::GetTaskStats),
        MessageType::SetMultipleReq => {
            // One or more `SetItem`s back to back.
            let mut items = [(0u16, 0u8, [0u8; SET_ITEM_MAX_VALUE]); SET_MULTIPLE_MAX_ITEMS];
            let mut count = 0;
            let mut list = Items::<SetItem>::new(payload);
            for item in &mut list {
                *items.get_mut(count)? = (item.id, item.value.len() as u8, to_array(item.value)?);
                count += 1;
            }
            (count > 0 && !list.is_malformed()).then_some(Request::SetMultiple {
                count: count as u8,
                items,
            })
        }
        MessageType::FileListReq => {
            let FileListBody { path, start_index } = decode_body(payload)?;
            Some(Request::FileList {
                path: to_array::<PATH>(path)?,
                path_len: path.len(),
                start_index,
            })
        }
        MessageType::FileDeleteReq => {
            let PathBody { path } = decode_body(payload)?;
            Some(Request::FileDelete {
                path: to_array::<PATH>(path)?,
                path_len: path.len(),
            })
        }
        MessageType::FileMkdirReq => {
            let PathBody { path } = decode_body(payload)?;
            Some(Request::FileMkdir {
                path: to_array::<PATH>(path)?,
                path_len: path.len(),
            })
        }
        MessageType::FileRenameReq => {
            let RenameBody { old_path, new_path } = decode_body(payload)?;
            Some(Request::FileRename {
                old_path: to_array::<PATH>(old_path)?,
                old_path_len: old_path.len(),
                new_path: to_array::<PATH>(new_path)?,
                new_path_len: new_path.len(),
            })
        }
        MessageType::EnterMassStorageReq => Some(Request::EnterMassStorage),
        MessageType::ExitMassStorageReq => Some(Request::ExitMassStorage),
        MessageType::StartCalibrationReq => Some(Request::StartCalibration {
            target: CalibrationTarget::from_u8(decode_body::<CalibrationBody>(payload)?.target)?,
        }),
        _ => None,
    }
}

/// Encode HELLO_RESP. Returns 0 if `buf` is too small (a `HELLO_MAX_SIZE` buffer always fits).
#[no_panic]
pub fn encode_hello_resp(info: &HelloInfo, buf: &mut [u8]) -> usize {
    postcard::to_slice(info, buf).map_or(0, |written| written.len())
}

/// Largest `HelloInfo` encoding: a 3-byte varint `u16` and three 5-byte varint `u32`s.
pub const HELLO_MAX_SIZE: usize = 3 + 3 * 5;

/// Decode a HELLO_RESP payload.
#[no_panic]
pub fn decode_hello_resp(payload: &[u8]) -> Option<HelloInfo> {
    postcard::from_bytes(payload).ok()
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

/// Encodes `body` into `buf`, 0 if it does not fit. Every `encode_*` below is this with a
/// body type, so the layouts live in `body.rs`.
#[no_panic]
fn put<T: Serialize>(body: &T, buf: &mut [u8]) -> usize {
    encode_body(body, buf).unwrap_or(0)
}

/// At most the first `SET_ITEM_MAX_VALUE` bytes of `value`.
#[no_panic]
fn short_value(value: &[u8]) -> &[u8] {
    value.get(..SET_ITEM_MAX_VALUE).unwrap_or(value)
}

/// Largest GET_RESP / READ_RESP payload: a 3-byte varint id, a 1-byte length and the value.
pub const VALUE_RESP_MAX_SIZE: usize = 3 + 1 + crate::entity::MAX_BYTES_LEN;

/// Encode GET_RESP or READ_RESP
#[no_panic]
pub fn encode_value_resp(id: u16, value: &[u8], buf: &mut [u8]) -> usize {
    put(&ValueBody { id, value }, buf)
}

/// Encode SET_RESP (errors are sent as Error frames instead).
#[no_panic]
pub fn encode_set_resp(id: u16, buf: &mut [u8]) -> usize {
    put(&IdBody { id }, buf)
}

/// Encode SET_MULTIPLE_RESP
#[no_panic]
pub fn encode_set_multiple_resp(
    success_count: u8,
    failed_count: u8,
    failed_mask: u16,
    buf: &mut [u8],
) -> usize {
    put(
        &SetMultipleRespBody {
            success_count,
            failed_count,
            failed_mask,
        },
        buf,
    )
}

/// Size of an ERROR payload: code, then an optional 3-byte varint id and its tag.
pub const ERROR_MAX_SIZE: usize = 1 + 1 + 3;

/// Encode ERROR
#[no_panic]
pub fn encode_error(code: u8, id: Option<u16>, buf: &mut [u8; ERROR_MAX_SIZE]) -> usize {
    put(&ErrorBody { code, id }, buf)
}

/// Encode VALUE_CHUNK (bulk get response): up to `VALUE_CHUNK_MAX_ITEMS` `ValueBody`s back
/// to back, each value cut to 8 bytes. Returns 0 for no values.
#[no_panic]
pub fn encode_value_chunk(values: &[(u16, &[u8])], buf: &mut [u8; VALUE_CHUNK_MAX_SIZE]) -> usize {
    let mut len = 0;
    for &(id, value) in values.iter().take(VALUE_CHUNK_MAX_ITEMS) {
        let item = ValueBody {
            id,
            value: short_value(value),
        };
        match push_item(&item, buf, len) {
            Some(end) => len = end,
            None => break,
        }
    }
    len
}

/// Encode RESET_ALL_RESP (0 = ok)
#[no_panic]
pub fn encode_reset_all_resp(status: u8, buf: &mut [u8]) -> usize {
    put(&StatusBody { status }, buf)
}

#[no_panic]
pub fn encode_enter_mass_storage_resp(status: u8, buf: &mut [u8]) -> usize {
    put(&StatusBody { status }, buf)
}

#[no_panic]
pub fn encode_exit_mass_storage_resp(status: u8, buf: &mut [u8]) -> usize {
    put(&StatusBody { status }, buf)
}

/// Encode SYNC_RESP
#[no_panic]
pub fn encode_sync_resp(queue_len: u8, buf: &mut [u8]) -> usize {
    put(&SyncBody { queue_len }, buf)
}

/// Encode GET_ALL_DONE
#[no_panic]
pub fn encode_get_all_done(total_count: u16, buf: &mut [u8]) -> usize {
    put(&DoneBody { total_count }, buf)
}

/// Encode SUB_RESP
#[no_panic]
pub fn encode_sub_resp(id: u16, status: u8, buf: &mut [u8]) -> usize {
    put(&SubRespBody { id, status }, buf)
}

/// Encode LIST_SUBS_RESP: up to 16 `SubscribeBody`s back to back.
#[no_panic]
pub fn encode_list_subs_resp(subs: &[(u16, u16)], buf: &mut [u8]) -> usize {
    let mut len = 0;
    for &(id, rate_hz) in subs.iter().take(SET_MULTIPLE_MAX_ITEMS) {
        match push_item(&SubscribeBody { id, rate_hz }, buf, len) {
            Some(end) => len = end,
            None => break,
        }
    }
    len
}

/// Encode INSTANCE_CONTEXT
#[no_panic]
pub fn encode_instance_context(entity_group: u8, instance_idx: u8, buf: &mut [u8]) -> usize {
    put(
        &InstanceContextBody {
            entity_group,
            instance_idx,
        },
        buf,
    )
}

/// Encode EVENT: a `ValueBody` with the value cut to 8 bytes.
#[no_panic]
pub fn encode_event(id: u16, value: &[u8], buf: &mut [u8; EVENT_MAX_SIZE]) -> usize {
    put(
        &ValueBody {
            id,
            value: short_value(value),
        },
        buf,
    )
}

/// Max payload for a single `TaskStatFrame` (23-byte header + up to 64-byte name).
pub const TASK_STAT_FRAME_MAX_SIZE: usize = 87;

/// Encode TASK_STAT_FRAME:
/// [index:1][core:1][cpu_x10:4LE][run_count:4LE][missed:4LE][max_late:4LE]
/// [max_poll:4LE][name_len:1][name:N]
#[no_panic]
#[allow(clippy::too_many_arguments)]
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
    put(&StatusBody { status }, buf)
}
