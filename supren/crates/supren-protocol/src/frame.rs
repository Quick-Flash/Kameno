/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use heapless::Vec;
use supren_no_panic::no_panic;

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
    #[no_panic]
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
#[no_panic]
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
    let frame_len = 4 + payload_len;
    let (header, body) = temp.split_at_mut(4);
    header.copy_from_slice(&[
        frame.msg_type,
        frame.seq,
        (payload_len & 0xFF) as u8,
        ((payload_len >> 8) & 0xFF) as u8,
    ]);
    body.get_mut(..payload_len)
        .ok_or(FrameError::BufferTooSmall)?
        .copy_from_slice(frame.payload);

    // COBS encode into output (leaves room for delimiter)
    let last = output.len().saturating_sub(1);
    let encoded_len = cobs::try_encode(
        temp.get(..frame_len).ok_or(FrameError::BufferTooSmall)?,
        output.get_mut(..last).ok_or(FrameError::BufferTooSmall)?,
    )
    .map_err(|_| FrameError::BufferTooSmall)?;

    // Add zero delimiter
    *output
        .get_mut(encoded_len)
        .ok_or(FrameError::BufferTooSmall)? = 0;

    Ok(encoded_len + 1)
}

/// Decodes a COBS message in place and returns the decoded length. Same results
/// as `cobs::decode_in_place`, which indexes with plain `[]` and can panic on a
/// short buffer; here every access is checked and a bad one is an error.
#[no_panic]
fn cobs_decode_in_place(buffer: &mut [u8]) -> Result<usize, ()> {
    let end = buffer.iter().position(|&b| b == 0).unwrap_or(buffer.len());
    let mut source = 0;
    let mut dest = 0;
    while source < end {
        let code = *buffer.get(source).ok_or(())?;
        if source + code as usize > end && code != 1 {
            return Err(());
        }
        source += 1;
        for _ in 1..code {
            let byte = *buffer.get(source).ok_or(())?;
            *buffer.get_mut(dest).ok_or(())? = byte;
            source += 1;
            dest += 1;
        }
        if code != 0xFF && source < end {
            *buffer.get_mut(dest).ok_or(())? = 0;
            dest += 1;
        }
    }
    Ok(dest)
}

/// Decode a COBS-encoded frame (in-place)
/// Input buffer must contain a complete COBS frame (terminated by 0)
/// Returns Frame with borrowed payload from the decoded buffer
#[no_panic]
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
    let decoded_len = cobs_decode_in_place(
        buffer
            .get_mut(..encoded_len)
            .ok_or(FrameError::InvalidCobs)?,
    )
    .map_err(|_| FrameError::InvalidCobs)?;

    if decoded_len < 4 {
        return Err(FrameError::InvalidFrame);
    }

    let buffer: &[u8] = buffer;
    let (header, rest) = buffer
        .split_first_chunk::<4>()
        .ok_or(FrameError::InvalidFrame)?;
    let payload_len = header[2] as usize | ((header[3] as usize) << 8);

    if 4 + payload_len > decoded_len {
        return Err(FrameError::InvalidFrame);
    }

    Ok(Frame {
        msg_type: header[0],
        seq: header[1],
        payload: rest.get(..payload_len).ok_or(FrameError::InvalidFrame)?,
    })
}

pub struct CobsDecoder {
    buffer: Vec<u8, MAX_FRAME_SIZE>,
}

impl CobsDecoder {
    #[no_panic]
    pub const fn new() -> Self {
        Self { buffer: Vec::new() }
    }

    /// Feed a byte into the decoder.
    /// Returns Some(frame_len) when a complete frame is received (including delimiter).
    /// Clears the buffer on overflow so the decoder stays live after a bad frame.
    #[no_panic]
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
    #[no_panic]
    pub fn buffer_mut(&mut self) -> &mut [u8] {
        &mut self.buffer
    }

    /// Clear the buffer after processing
    #[no_panic]
    pub fn clear(&mut self) {
        self.buffer.clear();
    }
}

impl Default for CobsDecoder {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_place_decode_matches_the_cobs_crate() {
        let mut seed = 7_u32;
        let mut next = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as u8
        };
        for round in 0..20_000 {
            let len = usize::from(next() % 40);
            let mut original = [0u8; 40];
            for byte in &mut original[..len] {
                // Mostly small codes and zeros: the interesting COBS shapes.
                *byte = match next() % 4 {
                    0 => 0,
                    1 => next() % 6,
                    _ => next(),
                };
            }
            let (mut ours, mut theirs) = (original, original);
            let ours_result = cobs_decode_in_place(&mut ours[..len]);
            let theirs_result = cobs::decode_in_place(&mut theirs[..len]);
            assert_eq!(
                ours_result,
                theirs_result,
                "round {round}: {:?}",
                &original[..len]
            );
            if let Ok(n) = ours_result {
                assert_eq!(ours[..n], theirs[..n], "round {round}");
            }
        }
    }

    #[test]
    fn frames_round_trip_and_reject_short_buffers() {
        let payload = [1u8, 0, 2, 0, 0, 3];
        let mut out = [0u8; MAX_FRAME_SIZE];
        let n = encode_frame(Frame::new(9, 4, &payload), &mut out).unwrap();
        let frame = decode_frame(&mut out[..n]).unwrap();
        assert_eq!(
            (frame.msg_type, frame.seq, frame.payload),
            (9, 4, &payload[..])
        );
        let mut small = [0u8; MAX_FRAME_SIZE - 1];
        assert!(matches!(
            encode_frame(Frame::new(9, 4, &payload), &mut small),
            Err(FrameError::BufferTooSmall)
        ));
        let mut truncated = [5, 1, 2, 0];
        assert!(decode_frame(&mut truncated).is_err());
    }
}
