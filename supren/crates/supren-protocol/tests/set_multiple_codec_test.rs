/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Test SET_MULTIPLE codec implementation

use supren_protocol::codec::{decode_request, encode_set_multiple_resp, encode_set_resp};
use supren_protocol::messages::Request;

#[test]
fn test_decode_set_multiple_single_item() {
    let payload = [
        1, // count = 1
        // Item 0: id=1, len=2, value=[120, 0]
        1, 0, // id (LE)
        2, // len
        120, 0, 0, 0, 0, 0, 0, 0, // value (8 bytes)
    ];

    let req = decode_request(0x74, &payload).unwrap();

    match req {
        Request::SetMultiple { count, items } => {
            assert_eq!(count, 1);
            assert_eq!(items[0].0, 1); // id
            assert_eq!(items[0].1, 2); // len
            assert_eq!(items[0].2[0], 120);
            assert_eq!(items[0].2[1], 0);
        }
        _ => panic!("Wrong request type"),
    }
}

#[test]
fn test_decode_set_multiple_three_items() {
    let payload = [
        3, // count = 3
        // Item 0: id=1, len=2, value=[120, 0] (u16)
        1, 0, 2, 120, 0, 0, 0, 0, 0, 0, 0, // Item 1: id=2, len=1, value=[75] (u8)
        2, 0, 1, 75, 0, 0, 0, 0, 0, 0, 0, // Item 2: id=5, len=4, value=[f32 2.2]
        5, 0, 4, 0xCD, 0xCC, 0x0C, 0x40, 0, 0, 0, 0,
    ];

    let req = decode_request(0x74, &payload).unwrap();

    match req {
        Request::SetMultiple { count, items } => {
            assert_eq!(count, 3);

            // Item 0
            assert_eq!(items[0].0, 1);
            assert_eq!(items[0].1, 2);
            assert_eq!(items[0].2[0], 120);

            // Item 1
            assert_eq!(items[1].0, 2);
            assert_eq!(items[1].1, 1);
            assert_eq!(items[1].2[0], 75);

            // Item 2
            assert_eq!(items[2].0, 5);
            assert_eq!(items[2].1, 4);
            assert_eq!(&items[2].2[0..4], &[0xCD, 0xCC, 0x0C, 0x40]);
        }
        _ => panic!("Wrong request type"),
    }
}

#[test]
fn test_decode_set_multiple_invalid_count() {
    // count = 0 (invalid)
    let payload = [0];
    assert!(decode_request(0x74, &payload).is_none());

    // count > 16 (invalid)
    let payload = [17];
    assert!(decode_request(0x74, &payload).is_none());
}

#[test]
fn test_decode_set_multiple_truncated() {
    let payload = [
        2, // count = 2
        1, 0, 2, 120, 0, 0, 0, 0, 0, 0, 0, // Item 0 complete
        2, 0, // Item 1 truncated (missing len + value)
    ];

    assert!(decode_request(0x74, &payload).is_none());
}

#[test]
fn test_encode_set_resp_with_id() {
    let mut buf = [0u8; 256];
    let len = encode_set_resp(42, 0, &mut buf);

    assert_eq!(len, 3);
    assert_eq!(u16::from_le_bytes([buf[0], buf[1]]), 42); // id
    assert_eq!(buf[2], 0); // status (success)
}

#[test]
fn test_encode_set_resp_with_error() {
    let mut buf = [0u8; 256];
    let len = encode_set_resp(10, 5, &mut buf); // id=10, status=5 (OutOfRange)

    assert_eq!(len, 3);
    assert_eq!(u16::from_le_bytes([buf[0], buf[1]]), 10);
    assert_eq!(buf[2], 5);
}

#[test]
fn test_encode_set_multiple_resp() {
    let mut buf = [0u8; 256];
    let len = encode_set_multiple_resp(2, 1, 0b0100, &mut buf);

    assert_eq!(len, 4);
    assert_eq!(buf[0], 2); // success_count
    assert_eq!(buf[1], 1); // failed_count
    assert_eq!(u16::from_le_bytes([buf[2], buf[3]]), 0b0100); // failed_mask
}

#[test]
fn test_encode_set_multiple_resp_all_success() {
    let mut buf = [0u8; 256];
    let len = encode_set_multiple_resp(5, 0, 0, &mut buf);

    assert_eq!(len, 4);
    assert_eq!(buf[0], 5); // success_count
    assert_eq!(buf[1], 0); // failed_count
    assert_eq!(u16::from_le_bytes([buf[2], buf[3]]), 0);
}

#[test]
fn test_encode_set_multiple_resp_all_failed() {
    let mut buf = [0u8; 256];
    let len = encode_set_multiple_resp(0, 3, 0b0111, &mut buf);

    assert_eq!(len, 4);
    assert_eq!(buf[0], 0); // success_count
    assert_eq!(buf[1], 3); // failed_count
    assert_eq!(u16::from_le_bytes([buf[2], buf[3]]), 0b0111); // all 3 failed
}

#[test]
fn test_set_multiple_roundtrip() {
    // Encode a SET_MULTIPLE request manually
    let mut payload = vec![3u8]; // count

    // Item 0: id=1, len=2, value=[120, 0]
    payload.extend_from_slice(&1u16.to_le_bytes());
    payload.push(2);
    payload.extend_from_slice(&[120, 0, 0, 0, 0, 0, 0, 0]);

    // Item 1: id=2, len=1, value=[75]
    payload.extend_from_slice(&2u16.to_le_bytes());
    payload.push(1);
    payload.extend_from_slice(&[75, 0, 0, 0, 0, 0, 0, 0]);

    // Item 2: id=3, len=1, value=[200]
    payload.extend_from_slice(&3u16.to_le_bytes());
    payload.push(1);
    payload.extend_from_slice(&[200, 0, 0, 0, 0, 0, 0, 0]);

    // Decode it
    let req = decode_request(0x74, &payload).unwrap();

    match req {
        Request::SetMultiple { count, items } => {
            assert_eq!(count, 3);
            assert_eq!(items[0].0, 1);
            assert_eq!(items[1].0, 2);
            assert_eq!(items[2].0, 3);
        }
        _ => panic!("Wrong request type"),
    }
}
