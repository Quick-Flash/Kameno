/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use cobs::decode_in_place;
use heapless::Vec;

pub const MAX_FRAME_SIZE: usize = 256;
// COBS worst case for N bytes = N + ceil(N/254). Frame = 4 header + payload.
// Need frame + ceil(frame/254) <= MAX_FRAME_SIZE - 1 (1 byte for delimiter).
// At payload=250: frame=254, COBS=255, total=256. Payload=252 would produce COBS=258. Overflow.
pub const MAX_PAYLOAD_SIZE: usize = MAX_FRAME_SIZE - 6;

#[derive(Debug, Clone, Copy)]
pub struct Frame<'a> {
    pub msg_type: u8,
    pub seq: u8,
    pub payload: &'a [u8],
}

impl<'a> Frame<'a> {
    pub fn new(msg_type: u8, seq: u8, payload: &'a [u8]) -> Self {
        Self {
            msg_type,
            seq,
            payload,
        }
    }
}

#[derive(Debug)]
pub enum FrameError {
    BufferTooSmall,
    InvalidCobs,
    InvalidFrame,
}

/// Encode a frame with COBS encoding
/// Returns the length of the encoded data (including delimiter)
pub fn encode_frame(frame: Frame, output: &mut [u8]) -> Result<usize, FrameError> {
    if output.len() < MAX_FRAME_SIZE {
        return Err(FrameError::BufferTooSmall);
    }

    // Build unencoded frame: [msg_type, seq, len_lo, len_hi, payload...]
    let payload_len = frame.payload.len();
    if payload_len > MAX_PAYLOAD_SIZE {
        return Err(FrameError::BufferTooSmall);
    }

    let mut temp = [0u8; MAX_FRAME_SIZE];
    temp[0] = frame.msg_type;
    temp[1] = frame.seq;
    temp[2] = (payload_len & 0xFF) as u8;
    temp[3] = ((payload_len >> 8) & 0xFF) as u8;
    temp[4..4 + payload_len].copy_from_slice(frame.payload);

    let frame_len = 4 + payload_len;

    // COBS encode into output (leaves room for delimiter)
    let output_len = output.len();
    let encoded_len = cobs::encode(&temp[..frame_len], &mut output[..output_len - 1]);

    // Add zero delimiter
    output[encoded_len] = 0;

    Ok(encoded_len + 1)
}

/// Decode a COBS-encoded frame (in-place)
/// Input buffer must contain a complete COBS frame (terminated by 0)
/// Returns Frame with borrowed payload from the decoded buffer
pub fn decode_frame(buffer: &mut [u8]) -> Result<Frame<'_>, FrameError> {
    // Find delimiter
    let encoded_len = buffer
        .iter()
        .position(|&b| b == 0)
        .ok_or(FrameError::InvalidCobs)?;

    if encoded_len == 0 {
        return Err(FrameError::InvalidFrame);
    }

    // Decode in place
    let decoded_len =
        decode_in_place(&mut buffer[..encoded_len]).map_err(|_| FrameError::InvalidCobs)?;

    if decoded_len < 4 {
        return Err(FrameError::InvalidFrame);
    }

    let msg_type = buffer[0];
    let seq = buffer[1];
    let payload_len = buffer[2] as usize | ((buffer[3] as usize) << 8);

    if 4 + payload_len > decoded_len {
        return Err(FrameError::InvalidFrame);
    }

    Ok(Frame {
        msg_type,
        seq,
        payload: &buffer[4..4 + payload_len],
    })
}

pub struct CobsDecoder {
    buffer: Vec<u8, MAX_FRAME_SIZE>,
}

impl CobsDecoder {
    pub const fn new() -> Self {
        Self { buffer: Vec::new() }
    }

    /// Feed a byte into the decoder.
    /// Returns Some(frame_len) when a complete frame is received (including delimiter).
    /// Clears the buffer on overflow so the decoder stays live after a bad frame.
    pub fn feed(&mut self, byte: u8) -> Option<usize> {
        if byte == 0 {
            if self.buffer.is_empty() {
                return None;
            }
            let len = self.buffer.len();
            if self.buffer.push(0).is_err() {
                // Overlong frame hit the delimiter — discard and reset.
                self.buffer.clear();
                return None;
            }
            Some(len + 1)
        } else {
            if self.buffer.push(byte).is_err() {
                // Frame exceeded MAX_FRAME_SIZE without a delimiter — discard and reset.
                self.buffer.clear();
            }
            None
        }
    }

    /// Get mutable access to the internal buffer for decoding
    pub fn buffer_mut(&mut self) -> &mut [u8] {
        &mut self.buffer
    }

    /// Clear the buffer after processing
    pub fn clear(&mut self) {
        self.buffer.clear();
    }
}

impl Default for CobsDecoder {
    fn default() -> Self {
        Self::new()
    }
}
