/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::body::{
    CalibrationBody, DoneBody, EntityInfoBody, ErrorBody, FileEntryBody, FileListBody,
    FileListDoneBody, GroupInfoBody, IdBody, InstanceContextBody, Items, PathBody, RenameBody,
    SET_ITEM_MAX_VALUE, SET_MULTIPLE_MAX_ITEMS, SetInstanceBody, SetItem, SetMultipleRespBody,
    StartGameBody, StatusBody, SubRespBody, SubscribeBody, SyncBody, TaskStatBody, ValueBody,
    decode_body, encode_body, push_item,
};
use crate::messages::{
    CalibrationTarget, GAME_ARG_MAX_LEN, GAME_NAME_MAX_LEN, HelloInfo, MessageType, Request,
};
use serde::Serialize;
use kameno_no_panic::no_panic;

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
        let mut trailing = [0u8; HELLO_MAX_SIZE + 1];
        trailing[..n].copy_from_slice(&buf[..n]);
        assert_eq!(decode_hello_resp(&trailing[..n + 1]), None);
    }

    #[test]
    fn empty_requests_reject_unexpected_payload_bytes() {
        for kind in [
            MessageType::HelloReq,
            MessageType::GetSchemaReq,
            MessageType::ListSubsReq,
            MessageType::GetAllSettingsReq,
            MessageType::GetAllTelemetryReq,
            MessageType::GetAllInstancesReq,
            MessageType::ResetAllReq,
            MessageType::SyncReq,
            MessageType::GetTaskStatsReq,
            MessageType::EnterMassStorageReq,
            MessageType::ExitMassStorageReq,
        ] {
            assert!(decode_request(kind as u8, &[]).is_some());
            assert!(decode_request(kind as u8, &[0]).is_none());
        }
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
        assert_eq!(
            decode_body::<FileEntryBody>(&buf[..len]),
            Some(FileEntryBody {
                index: 7,
                is_dir: true,
                size: 4096,
                name: b"ROCK"
            })
        );
        assert_eq!(encode_file_entry(7, true, 4096, "ROCK", &mut buf[..1]), 0);
    }

    #[test]
    fn test_encode_file_list_done() {
        let mut buf = [0u8; FILE_LIST_DONE_MAX_SIZE];
        let len = encode_file_list_done(u16::MAX, true, u16::MAX, &mut buf);
        assert_eq!(len, FILE_LIST_DONE_MAX_SIZE);
        assert_eq!(
            decode_body::<FileListDoneBody>(&buf[..len]),
            Some(FileListDoneBody {
                total_returned: u16::MAX,
                has_more: true,
                next_start_index: u16::MAX,
            })
        );
        assert_eq!(
            encode_file_list_done(u16::MAX, true, u16::MAX, &mut buf[..1]),
            0
        );
    }

    #[test]
    fn schema_bodies_round_trip_with_borrowed_names_and_variants() {
        use crate::body::EnumVariantBody;
        use crate::entity::{EnumVariant, SettingDescriptor};
        let mut buf = [0u8; ENTITY_INFO_MAX_SIZE];
        let n = encode_group_info(255, "Radio", &mut buf);
        assert_eq!(
            decode_body::<GroupInfoBody>(&buf[..n]),
            Some(GroupInfoBody {
                entity_group: 255,
                name: b"Radio",
            })
        );
        static VARIANTS: [EnumVariant; 2] = [
            EnumVariant {
                value: 0,
                name: "Off",
            },
            EnumVariant {
                value: 255,
                name: "On",
            },
        ];
        let mut desc = SettingDescriptor {
            id: u16::MAX,
            flags: 255,
            entity_group: 255,
            field_offset: u16::MAX,
            constraints: [255; 16],
            name: "Mode",
            enum_variants: Some(&VARIANTS),
        };
        let n = encode_entity_info(&desc, &mut buf);
        type HostBody<'a> = EntityInfoBody<'a, alloc::vec::Vec<EnumVariantBody<'a>>>;
        let decoded: HostBody = decode_body(&buf[..n]).unwrap();
        assert_eq!(
            (
                decoded.id,
                decoded.flags,
                decoded.entity_group,
                decoded.field_offset
            ),
            (u16::MAX, 255, 255, u16::MAX)
        );
        assert_eq!(decoded.constraints, desc.constraints);
        assert_eq!(decoded.name, b"Mode");
        assert_eq!(
            decoded.variants,
            [
                EnumVariantBody {
                    value: 0,
                    name: b"Off"
                },
                EnumVariantBody {
                    value: 255,
                    name: b"On"
                },
            ]
        );
        for end in 0..n {
            assert!(decode_body::<HostBody>(&buf[..end]).is_none());
        }
        buf[n] = 0;
        assert!(decode_body::<HostBody>(&buf[..n + 1]).is_none());
        assert_eq!(encode_entity_info(&desc, &mut buf[..n - 1]), 0);
        desc.enum_variants = None;
        let n = encode_entity_info(&desc, &mut buf);
        assert!(
            decode_body::<HostBody>(&buf[..n])
                .unwrap()
                .variants
                .is_empty()
        );
    }

    #[test]
    fn schema_display_limits_fit_the_declared_buffer() {
        use crate::body::EnumVariantBody;
        use crate::entity::{EnumVariant, SettingDescriptor};
        const LONG: &str = "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";
        static VARIANTS: [EnumVariant; 33] = [EnumVariant {
            value: 255,
            name: LONG,
        }; 33];
        let desc = SettingDescriptor {
            id: u16::MAX,
            flags: 255,
            entity_group: 255,
            field_offset: u16::MAX,
            constraints: [255; 16],
            name: LONG,
            enum_variants: Some(&VARIANTS),
        };
        let mut buf = [0u8; ENTITY_INFO_MAX_SIZE];
        let n = encode_entity_info(&desc, &mut buf);
        assert_eq!(n, ENTITY_INFO_MAX_SIZE);
        let body: EntityInfoBody<alloc::vec::Vec<EnumVariantBody>> =
            decode_body(&buf[..n]).unwrap();
        assert_eq!(body.name.len(), 63);
        assert_eq!(body.variants.len(), 32);
        assert!(body.variants.iter().all(|v| v.name.len() == 31));
        let n = encode_group_info(0, LONG, &mut buf);
        assert_eq!(
            decode_body::<GroupInfoBody>(&buf[..n]).unwrap().name.len(),
            63
        );
        assert_eq!(encode_group_info(0, LONG, &mut buf[..1]), 0);
    }

    #[test]
    fn task_stats_and_file_entries_fit_worst_case_varints_and_reject_torn_bodies() {
        let name = "x".repeat(100);
        let mut buf = [0u8; TASK_STAT_FRAME_MAX_SIZE + 1];
        let n = encode_task_stat_frame(
            255,
            255,
            u32::MAX,
            u32::MAX,
            u32::MAX,
            u32::MAX,
            u32::MAX,
            &name,
            &mut buf,
        );
        assert_eq!(n, TASK_STAT_FRAME_MAX_SIZE);
        let body: TaskStatBody = decode_body(&buf[..n]).unwrap();
        assert_eq!(
            (body.index, body.core, body.cpu_x10, body.run_count),
            (255, 255, u32::MAX, u32::MAX)
        );
        assert_eq!(
            (
                body.missed_deadlines,
                body.max_lateness_ticks,
                body.max_poll_ticks
            ),
            (u32::MAX, u32::MAX, u32::MAX)
        );
        assert_eq!(body.name.len(), 64);
        for end in 0..n {
            assert!(decode_body::<TaskStatBody>(&buf[..end]).is_none());
        }
        buf[n] = 0;
        assert!(decode_body::<TaskStatBody>(&buf[..n + 1]).is_none());
        assert_eq!(encode_task_stat_frame(0, 0, 0, 0, 0, 0, 0, "x", &mut []), 0);

        let mut buf = [0u8; FILE_ENTRY_MAX_SIZE + 1];
        let n = encode_file_entry(u16::MAX, true, u32::MAX, &name, &mut buf);
        assert_eq!(n, FILE_ENTRY_MAX_SIZE);
        let body: FileEntryBody = decode_body(&buf[..n]).unwrap();
        assert_eq!(
            (body.index, body.is_dir, body.size),
            (u16::MAX, true, u32::MAX)
        );
        assert_eq!(body.name.len(), crate::file_ops::FILE_NAME_MAX_LEN);
        for end in 0..n {
            assert!(decode_body::<FileEntryBody>(&buf[..end]).is_none());
        }
        buf[n] = 0;
        assert!(decode_body::<FileEntryBody>(&buf[..n + 1]).is_none());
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
    fn test_decode_start_game_req() {
        let (buf, n) = body(&StartGameBody {
            name: b"Game Boy",
            arg: b"tetris.gb",
        });
        let Some(Request::StartGame {
            name,
            name_len,
            arg,
            arg_len,
        }) = decode_request(MessageType::StartGameReq as u8, &buf[..n])
        else {
            panic!("StartGame not decoded");
        };
        assert_eq!(&name[..name_len], b"Game Boy");
        assert_eq!(&arg[..arg_len], b"tetris.gb");
        for (name, arg) in [
            (&[b'x'; GAME_NAME_MAX_LEN + 1][..], &b""[..]),
            (&b"Game Boy"[..], &[b'x'; GAME_ARG_MAX_LEN + 1][..]),
        ] {
            let (buf, n) = body(&StartGameBody { name, arg });
            assert!(decode_request(MessageType::StartGameReq as u8, &buf[..n]).is_none());
        }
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
///   id(3) + flags/group(2) + offset(3) + constraints(16) + name(1+63)
///   + variant_count(1) + variants(32 × (value:1 + name_len:1 + name:31))
pub const ENTITY_INFO_MAX_SIZE: usize = 3 + 2 + 3 + 16 + 1 + 63 + 1 + 32 * (1 + 1 + 31);

/// Maximum items per `encode_value_chunk` call.
pub const VALUE_CHUNK_MAX_ITEMS: usize = 16;
/// Exact worst-case buffer size for `encode_value_chunk`: N × 12 bytes.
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
        MessageType::HelloReq => payload.is_empty().then_some(Request::Hello),
        MessageType::GetSchemaReq => payload.is_empty().then_some(Request::GetSchema),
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
        MessageType::ListSubsReq => payload.is_empty().then_some(Request::ListSubscriptions),
        MessageType::GetAllSettingsReq => payload.is_empty().then_some(Request::GetAllSettings),
        MessageType::GetAllTelemetryReq => payload.is_empty().then_some(Request::GetAllTelemetry),
        MessageType::GetAllInstancesReq => payload.is_empty().then_some(Request::GetAllInstances),
        MessageType::ResetReq => Some(Request::Reset {
            id: decode_body::<IdBody>(payload)?.id,
        }),
        MessageType::SyncReq => payload.is_empty().then_some(Request::Sync),
        MessageType::ResetAllReq => payload.is_empty().then_some(Request::ResetAll),
        MessageType::GetTaskStatsReq => payload.is_empty().then_some(Request::GetTaskStats),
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
        MessageType::EnterMassStorageReq => payload.is_empty().then_some(Request::EnterMassStorage),
        MessageType::ExitMassStorageReq => payload.is_empty().then_some(Request::ExitMassStorage),
        MessageType::StartCalibrationReq => Some(Request::StartCalibration {
            target: CalibrationTarget::from_u8(decode_body::<CalibrationBody>(payload)?.target)?,
        }),
        MessageType::StartGameReq => {
            let StartGameBody { name, arg } = decode_body::<StartGameBody>(payload)?;
            Some(Request::StartGame {
                name: to_array::<GAME_NAME_MAX_LEN>(name)?,
                name_len: name.len(),
                arg: to_array::<GAME_ARG_MAX_LEN>(arg)?,
                arg_len: arg.len(),
            })
        }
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
    decode_body(payload)
}

/// Encode a group name, capped at 63 bytes. Returns 0 if buffer is too small.
#[no_panic]
pub fn encode_group_info(entity_group: u8, name: &str, buf: &mut [u8]) -> usize {
    put(
        &GroupInfoBody {
            entity_group,
            name: prefix(name.as_bytes(), 63),
        },
        buf,
    )
}

/// At most `max` leading bytes of `bytes`.
#[no_panic]
fn prefix(bytes: &[u8], max: usize) -> &[u8] {
    bytes.get(..max).unwrap_or(bytes)
}

/// Encode a descriptor with at most 32 variants and bounded display names.
/// Returns 0 if buffer is too small.
#[no_panic]
pub fn encode_entity_info(desc: &crate::entity::SettingDescriptor, buf: &mut [u8]) -> usize {
    let variants = desc.enum_variants.unwrap_or(&[]);
    put(
        &EntityInfoBody {
            id: desc.id,
            flags: desc.flags,
            entity_group: desc.entity_group,
            field_offset: desc.field_offset,
            constraints: desc.constraints,
            name: prefix(desc.name.as_bytes(), 63),
            variants: variants.get(..32).unwrap_or(variants),
        },
        buf,
    )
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

/// Two u8 fields, five u32 varints, length prefix and up to 64 name bytes.
pub const TASK_STAT_FRAME_MAX_SIZE: usize = 2 + 5 * 5 + 1 + 64;

/// Encode TASK_STAT_FRAME as a shared postcard body.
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
    put(
        &TaskStatBody {
            index,
            core,
            cpu_x10,
            run_count,
            missed_deadlines,
            max_lateness_ticks,
            max_poll_ticks,
            name: prefix(name.as_bytes(), 64),
        },
        buf,
    )
}

/// Largest entry: index(3), bool(1), size(5), name length(1), name bytes.
pub const FILE_ENTRY_MAX_SIZE: usize = 3 + 1 + 5 + 1 + crate::file_ops::FILE_NAME_MAX_LEN;
/// Two u16 varints and one bool.
pub const FILE_LIST_DONE_MAX_SIZE: usize = 3 + 1 + 3;

#[no_panic]
pub fn encode_file_entry(index: u16, is_dir: bool, size: u32, name: &str, buf: &mut [u8]) -> usize {
    put(
        &FileEntryBody {
            index,
            is_dir,
            size,
            name: prefix(name.as_bytes(), crate::file_ops::FILE_NAME_MAX_LEN),
        },
        buf,
    )
}

#[no_panic]
pub fn encode_file_list_done(
    total_returned: u16,
    has_more: bool,
    next_start_index: u16,
    buf: &mut [u8],
) -> usize {
    put(
        &FileListDoneBody {
            total_returned,
            has_more,
            next_start_index,
        },
        buf,
    )
}

/// Encode FILE_DELETE_RESP/FILE_MKDIR_RESP/FILE_RENAME_RESP, all just [status:u8].
#[no_panic]
pub fn encode_file_status_resp(status: u8, buf: &mut [u8]) -> usize {
    put(&StatusBody { status }, buf)
}
