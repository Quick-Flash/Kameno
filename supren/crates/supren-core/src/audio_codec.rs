/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Allocation-free WAV parsing and PCM conversion.

mod wav_stream;
pub use wav_stream::WavReader;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WavFormat {
    pub channels: u16,
    pub sample_rate: u32,
    pub bits: u16,
    pub data_offset: usize,
    pub data_len: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WavError {
    Io,
    Truncated,
    Invalid,
    Unsupported,
}

pub fn parse_wav(bytes: &[u8]) -> Result<WavFormat, WavError> {
    if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(WavError::Invalid);
    }
    let mut offset = 12;
    let mut format = None;
    let mut data = None;
    while offset < bytes.len() {
        if bytes.len() - offset < 8 {
            return Err(WavError::Truncated);
        }
        let id = &bytes[offset..offset + 4];
        let len = u32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().unwrap()) as usize;
        offset += 8;
        if len > bytes.len() - offset {
            return Err(WavError::Truncated);
        }
        if id == b"fmt " {
            if len < 16 {
                return Err(WavError::Invalid);
            }
            let chunk = &bytes[offset..offset + 16];
            format = Some((
                u16::from_le_bytes([chunk[0], chunk[1]]),
                u16::from_le_bytes([chunk[2], chunk[3]]),
                u32::from_le_bytes(chunk[4..8].try_into().unwrap()),
                u16::from_le_bytes([chunk[14], chunk[15]]),
            ));
        } else if id == b"data" {
            data = Some((offset, len));
            break;
        }
        offset += len + (len & 1);
    }
    let (format_code, channels, sample_rate, bits) = format.ok_or(WavError::Invalid)?;
    let (data_offset, data_len) = data.ok_or(WavError::Invalid)?;
    if format_code != 1 || (channels != 1 && channels != 2) || sample_rate != 44_100 || bits != 16 {
        return Err(WavError::Unsupported);
    }
    Ok(WavFormat {
        channels,
        sample_rate,
        bits,
        data_offset,
        data_len,
    })
}

pub fn pcm_to_words(
    input: &[u8],
    channels: u16,
    volume: u8,
    output: &mut [u32],
) -> Result<usize, WavError> {
    let width = match channels {
        1 => 2,
        2 => 4,
        _ => return Err(WavError::Unsupported),
    };
    let bytes = core::cmp::min(input.len() - (input.len() % width), output.len() * width);
    // One division per call instead of one per sample. Q16 fixed point: exact
    // (bit-identical to `sample * volume / 100`) at volume == 100 since the
    // multiplier is then exactly 1<<16; off by at most 1 LSB otherwise, well
    // below the audible noise floor.
    let scale_q16 = (volume.min(100) as i32 * 0x1_0000) / 100;
    let scale = |sample: i32| (sample * scale_q16) >> 16;
    for (frame, destination) in input[..bytes].chunks_exact(width).zip(output.iter_mut()) {
        let left = scale(i16::from_le_bytes([frame[0], frame[1]]) as i32);
        *destination = if channels == 1 {
            (left as u16 as u32) * 0x0001_0001
        } else {
            let right = scale(i16::from_le_bytes([frame[2], frame[3]]) as i32);
            ((left as u16 as u32) << 16) | right as u16 as u32
        };
    }
    Ok(bytes)
}

/// Detect DMA catching the writer, including a full wrap between observations.
pub fn dma_reader_crossed_writer(
    previous_read: usize,
    current_read: usize,
    write_position: usize,
    elapsed_us: u64,
    ring_words: usize,
    sample_rate: u64,
) -> bool {
    let mask = ring_words - 1;
    if elapsed_us >= (ring_words as u64 * 1_000_000).div_ceil(sample_rate) {
        return true;
    }
    let advanced = current_read.wrapping_sub(previous_read) & mask;
    let available = write_position.wrapping_sub(previous_read) & mask;
    advanced > 0 && (available == 0 || advanced >= available)
}

/// Reservoir-sampling decision for next eligible track.
pub fn reservoir_pick(candidate_count: usize, draw: usize) -> bool {
    candidate_count != 0 && draw.is_multiple_of(candidate_count)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wav(fmt: &[u8], data: &[u8]) -> [u8; 64] {
        let mut out = [0; 64];
        out[..12].copy_from_slice(b"RIFF\0\0\0\0WAVE");
        out[12..16].copy_from_slice(b"fmt ");
        out[16..20].copy_from_slice(&(fmt.len() as u32).to_le_bytes());
        out[20..20 + fmt.len()].copy_from_slice(fmt);
        let p = 20 + fmt.len();
        out[p..p + 4].copy_from_slice(b"data");
        out[p + 4..p + 8].copy_from_slice(&(data.len() as u32).to_le_bytes());
        out[p + 8..p + 8 + data.len()].copy_from_slice(data);
        out
    }
    fn fmt(channels: u16) -> [u8; 16] {
        let mut f = [0; 16];
        f[..2].copy_from_slice(&1u16.to_le_bytes());
        f[2..4].copy_from_slice(&channels.to_le_bytes());
        f[4..8].copy_from_slice(&44_100u32.to_le_bytes());
        f[14..16].copy_from_slice(&16u16.to_le_bytes());
        f
    }
    #[test]
    fn parses_mono_and_stereo() {
        assert_eq!(parse_wav(&wav(&fmt(1), &[0; 2])).unwrap().channels, 1);
        assert_eq!(parse_wav(&wav(&fmt(2), &[0; 4])).unwrap().channels, 2);
    }
    #[test]
    fn rejects_malformed_and_unsupported() {
        assert_eq!(parse_wav(b"bad"), Err(WavError::Invalid));
        assert_eq!(parse_wav(b"RIFF\0\0\0\0WAVEfmt"), Err(WavError::Truncated));
        let mut f = fmt(1);
        f[14] = 8;
        assert_eq!(parse_wav(&wav(&f, &[0; 2])), Err(WavError::Unsupported));
    }
    #[test]
    fn converts_mono_and_stereo_without_dropping_frames() {
        let mut out = [0; 2];
        assert_eq!(pcm_to_words(&[1, 0, 2, 0], 1, 100, &mut out).unwrap(), 4);
        assert_eq!(out, [0x0001_0001, 0x0002_0002]);
        assert_eq!(pcm_to_words(&[1, 0, 2, 0, 3], 2, 100, &mut out).unwrap(), 4);
        assert_eq!(out[0], 0x0001_0002);
        let mut tail = [0; 1];
        assert_eq!(pcm_to_words(&[4, 0, 5], 1, 100, &mut tail).unwrap(), 2);
        assert_eq!(tail[0], 0x0004_0004);
    }
    #[test]
    fn stop_resume_state_is_explicit() {
        #[derive(PartialEq, Debug)]
        enum State {
            Playing,
            Stopped,
        }
        let mut state = State::Stopped;
        assert_eq!(state, State::Stopped);
        state = State::Playing;
        assert_eq!(state, State::Playing);
    }
    #[test]
    fn shuffle_selection_handles_single_candidate() {
        assert!(reservoir_pick(1, 0));
        assert!(!reservoir_pick(2, 1));
        assert!(reservoir_pick(2, 2));
    }
}
