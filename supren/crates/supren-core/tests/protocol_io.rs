/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Exercise GUI serial transport without linking the GUI framework.
#[path = "../../../../supren-gui/src/build_panel/protocol_io.rs"]
mod protocol_io;

use protocol_io::{CommandReceiver, FrameReader, decode_value_chunk, write_request};
use std::io::{self, Cursor, Read, Write};
use std::sync::mpsc;
use std::time::Duration;
use supren_protocol::body::{ValueBody, push_item};
use supren_protocol::frame::{Frame, MAX_FRAME_SIZE, encode_frame};
use supren_protocol::messages::MessageType;

fn frame(kind: MessageType, seq: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = [0; MAX_FRAME_SIZE];
    let n = encode_frame(Frame::new(kind as u8, seq, payload), &mut out).unwrap();
    out[..n].to_vec()
}

#[test]
fn coalesced_frames_remain_available_without_another_serial_read() {
    let mut bytes = frame(MessageType::GroupInfo, 9, &[1]);
    bytes.extend(frame(MessageType::EntityInfo, 9, &[2]));
    bytes.extend(frame(MessageType::SchemaDone, 9, &[]));
    let mut port = Cursor::new(bytes);
    let mut reader = FrameReader::new();
    for (kind, payload) in [
        (MessageType::GroupInfo, vec![1]),
        (MessageType::EntityInfo, vec![2]),
        (MessageType::SchemaDone, vec![]),
    ] {
        let result = reader
            .read_matching(&mut port, 9, Duration::from_secs(1), || false)
            .unwrap();
        assert_eq!(result.msg_type, kind as u8);
        assert_eq!(result.payload, payload);
    }
}

struct Fragmented {
    bytes: Cursor<Vec<u8>>,
    first_timeout: bool,
}

impl Read for Fragmented {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.first_timeout {
            self.first_timeout = false;
            return Err(io::ErrorKind::TimedOut.into());
        }
        self.bytes.read(&mut buf[..1])
    }
}

#[test]
fn fragmented_frames_survive_serial_read_timeout() {
    let mut port = Fragmented {
        bytes: Cursor::new(frame(MessageType::GetResp, 7, &[1, 2, 3])),
        first_timeout: true,
    };
    let result = FrameReader::new()
        .read_matching(&mut port, 7, Duration::from_secs(1), || false)
        .unwrap();
    assert_eq!(result.payload, [1, 2, 3]);
}

#[test]
fn stale_replies_logs_and_corrupt_frames_cannot_ack_current_request() {
    let mut bytes = frame(MessageType::SetResp, 4, &[99]);
    bytes.extend(frame(MessageType::LogMessage, 5, &[88]));
    let mut corrupt = frame(MessageType::SetResp, 5, &[77]);
    corrupt[2] ^= 1;
    bytes.extend(corrupt);
    bytes.extend(frame(MessageType::SetResp, 5, &[1]));
    let result = FrameReader::new()
        .read_matching(&mut Cursor::new(bytes), 5, Duration::from_secs(1), || false)
        .unwrap();
    assert_eq!(result.msg_type, MessageType::SetResp as u8);
    assert_eq!(result.payload, [1]);
}

#[test]
fn overlong_frame_recovers_at_delimiter() {
    let mut bytes = vec![1; MAX_FRAME_SIZE + 20];
    bytes.push(0);
    bytes.extend(frame(MessageType::HelloResp, 0, &[7]));
    let result = FrameReader::new()
        .read_matching(&mut Cursor::new(bytes), 0, Duration::from_secs(1), || false)
        .unwrap();
    assert_eq!(result.payload, [7]);
}

#[test]
fn cancellation_checks_preserve_command_order() {
    let (tx, rx) = mpsc::channel();
    let mut commands = CommandReceiver::new(rx);
    tx.send(1).unwrap();
    tx.send(2).unwrap();
    for _ in 0..10 {
        assert!(!commands.is_disconnected());
    }
    assert_eq!(commands.try_recv().unwrap(), 1);
    assert!(!commands.is_disconnected());
    assert_eq!(commands.recv().unwrap(), 2);
    drop(tx);
    assert!(commands.is_disconnected());
}

#[test]
fn closing_panel_interrupts_read_without_consuming_buffered_response() {
    let mut port = Cursor::new(frame(MessageType::SetResp, 1, &[7]));
    let mut reader = FrameReader::new();
    assert!(
        reader
            .read_matching(&mut port, 1, Duration::from_secs(1), || true)
            .is_none()
    );
    assert_eq!(port.position(), 0);
    assert_eq!(
        reader
            .read_matching(&mut port, 1, Duration::from_secs(1), || false)
            .unwrap()
            .payload,
        [7]
    );
}

struct FailedWrite(usize);
impl Write for FailedWrite {
    fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
        self.0 += 1;
        if self.0 == 1 {
            Ok(1)
        } else {
            Err(io::ErrorKind::BrokenPipe.into())
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn partial_write_failure_consumes_sequence_without_resending_mutation() {
    let mut seq = 255;
    let mut port = FailedWrite(0);
    assert!(write_request(&mut port, &mut seq, MessageType::SetReq, &[1]).is_err());
    assert_eq!(port.0, 2);
    assert_eq!(seq, 0);
    let mut output = Vec::new();
    assert_eq!(
        write_request(&mut output, &mut seq, MessageType::GetReq, &[1]).unwrap(),
        0
    );
    assert_eq!(seq, 1);
    assert_eq!(output, frame(MessageType::GetReq, 0, &[1]));
}

#[test]
fn value_chunks_reject_torn_prefix_and_size_limit_violations() {
    let mut buf = [0; 248];
    let first = push_item(&ValueBody { id: 1, value: &[7] }, &mut buf, 0).unwrap();
    let n = push_item(
        &ValueBody {
            id: 300,
            value: &[8, 9],
        },
        &mut buf,
        first,
    )
    .unwrap();
    assert_eq!(
        decode_value_chunk(&buf[..n]).unwrap(),
        [(1, vec![7]), (300, vec![8, 9])]
    );
    assert!(decode_value_chunk(&buf[..n - 1]).is_none());
    let n = push_item(
        &ValueBody {
            id: 1,
            value: &[0; 9],
        },
        &mut buf,
        0,
    )
    .unwrap();
    assert!(decode_value_chunk(&buf[..n]).is_none());
    let mut n = 0;
    for _ in 0..17 {
        n = push_item(&ValueBody { id: 1, value: &[0] }, &mut buf, n).unwrap();
    }
    assert!(decode_value_chunk(&buf[..n]).is_none());
}
