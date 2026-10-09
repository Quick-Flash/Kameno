/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::io::{self, Read, Write};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use supren_protocol::frame::{CobsDecoder, Frame, MAX_FRAME_SIZE, decode_frame, encode_frame};
use supren_protocol::messages::MessageType;

pub struct OwnedFrame {
    pub msg_type: u8,
    pub payload: Vec<u8>,
}

/// Keeps unread serial bytes when one read contains several responses.
pub struct FrameReader {
    cobs: CobsDecoder,
    buf: [u8; 1024],
    pos: usize,
    end: usize,
}

impl FrameReader {
    pub fn new() -> Self {
        Self {
            cobs: CobsDecoder::new(),
            buf: [0; 1024],
            pos: 0,
            end: 0,
        }
    }

    pub fn read_matching(
        &mut self,
        port: &mut impl Read,
        seq: u8,
        timeout: Duration,
        mut cancelled: impl FnMut() -> bool,
    ) -> Option<OwnedFrame> {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if cancelled() {
                return None;
            }
            while self.pos < self.end {
                let byte = self.buf[self.pos];
                self.pos += 1;
                if self.cobs.feed(byte).is_some() {
                    let result = decode_frame(self.cobs.buffer_mut()).ok().and_then(|frame| {
                        (frame.seq == seq && frame.msg_type != MessageType::LogMessage as u8).then(
                            || OwnedFrame {
                                msg_type: frame.msg_type,
                                payload: frame.payload.to_vec(),
                            },
                        )
                    });
                    self.cobs.clear();
                    if result.is_some() {
                        return result;
                    }
                }
            }
            match port.read(&mut self.buf) {
                Ok(0) => return None,
                Ok(n) => {
                    self.pos = 0;
                    self.end = n;
                }
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::TimedOut | io::ErrorKind::Interrupted
                    ) => {}
                Err(_) => return None,
            }
        }
        None
    }
}

/// Checking cancellation must not discard a queued panel command.
pub struct CommandReceiver<T> {
    inner: mpsc::Receiver<T>,
    pending: Option<T>,
}

impl<T> CommandReceiver<T> {
    pub fn new(inner: mpsc::Receiver<T>) -> Self {
        Self {
            inner,
            pending: None,
        }
    }

    pub fn is_disconnected(&mut self) -> bool {
        if self.pending.is_some() {
            return false;
        }
        match self.inner.try_recv() {
            Ok(command) => {
                self.pending = Some(command);
                false
            }
            Err(mpsc::TryRecvError::Disconnected) => true,
            Err(mpsc::TryRecvError::Empty) => false,
        }
    }

    pub fn try_recv(&mut self) -> Result<T, mpsc::TryRecvError> {
        self.pending
            .take()
            .map_or_else(|| self.inner.try_recv(), Ok)
    }

    pub fn recv(&mut self) -> Result<T, mpsc::RecvError> {
        self.pending.take().map_or_else(|| self.inner.recv(), Ok)
    }
}

/// A sequence is consumed even if a partial write fails. Mutations are never retried.
pub fn write_request(
    port: &mut impl Write,
    seq: &mut u8,
    msg_type: MessageType,
    payload: &[u8],
) -> io::Result<u8> {
    let request_seq = *seq;
    *seq = seq.wrapping_add(1);
    let mut out = [0; MAX_FRAME_SIZE];
    let n =
        encode_frame(Frame::new(msg_type as u8, request_seq, payload), &mut out).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "Protocol payload exceeds frame capacity",
            )
        })?;
    port.write_all(&out[..n])?;
    Ok(request_seq)
}

/// A torn or over-limit chunk must not publish its decoded prefix as complete data.
pub fn decode_value_chunk(payload: &[u8]) -> Option<Vec<(u16, Vec<u8>)>> {
    use supren_protocol::body::{Items, SET_ITEM_MAX_VALUE, SET_MULTIPLE_MAX_ITEMS, ValueBody};
    let mut items = Items::<ValueBody>::new(payload);
    let mut values = Vec::new();
    for item in items.by_ref() {
        if item.value.len() > SET_ITEM_MAX_VALUE || values.len() == SET_MULTIPLE_MAX_ITEMS {
            return None;
        }
        values.push((item.id, item.value.to_vec()));
    }
    (!items.is_malformed()).then_some(values)
}
