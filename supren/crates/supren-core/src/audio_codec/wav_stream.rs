/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::WavError;
use embedded_io_async::{Read, ReadExactError, Seek, SeekFrom};
use supren_no_panic::{no_panic, panic_unproven};

pub struct WavReader<R> {
    reader: R,
    channels: u16,
    remaining: u32,
    data_offset: u64,
    /// PCM bytes in the whole track.
    data_len: u32,
}

// Parsing and validation live in synchronous `#[no_panic]` helpers. The async
// functions below only sequence I/O: their state machines carry a "resumed
// after completion" trap and they await filesystem code outside this crate,
// neither of which can be proven here.

/// End offset of the RIFF container declared by its 12-byte header.
#[no_panic]
fn riff_end(header: &[u8; 12], file_len: u64) -> Result<u64, WavError> {
    let [r, i, f1, f2, s0, s1, s2, s3, w, a, v, e] = *header;
    if [r, i, f1, f2] != *b"RIFF" || [w, a, v, e] != *b"WAVE" {
        return Err(WavError::Invalid);
    }
    let end = 8 + u64::from(u32::from_le_bytes([s0, s1, s2, s3]));
    if end < 12 {
        return Err(WavError::Invalid);
    }
    if end > file_len {
        return Err(WavError::Truncated);
    }
    Ok(end)
}

/// Chunk id and payload size from an 8-byte chunk header.
#[no_panic]
fn chunk_header(header: &[u8; 8]) -> ([u8; 4], u32) {
    let [a, b, c, d, s0, s1, s2, s3] = *header;
    ([a, b, c, d], u32::from_le_bytes([s0, s1, s2, s3]))
}

/// Offset of the chunk after one whose payload starts at `payload_start`,
/// including its pad byte. Must fit inside the RIFF container.
#[no_panic]
fn next_chunk(payload_start: u64, size: u32, riff_end: u64) -> Result<u64, WavError> {
    payload_start
        .checked_add(u64::from(size))
        .and_then(|end| end.checked_add(u64::from(size & 1)))
        .filter(|next| *next <= riff_end)
        .ok_or(WavError::Truncated)
}

/// Channel count of a supported 16-bit 44.1 kHz PCM `fmt ` payload.
#[no_panic]
fn parse_fmt(fmt: &[u8; 16]) -> Result<u16, WavError> {
    let [f0, f1, c0, c1, r0, r1, r2, r3, _, _, _, _, b0, b1, p0, p1] = *fmt;
    let format = u16::from_le_bytes([f0, f1]);
    let count = u16::from_le_bytes([c0, c1]);
    let rate = u32::from_le_bytes([r0, r1, r2, r3]);
    let bits = u16::from_le_bytes([p0, p1]);
    if format != 1 || !matches!(count, 1 | 2) || rate != 44_100 || bits != 16 {
        return Err(WavError::Unsupported);
    }
    if u16::from_le_bytes([b0, b1]) != count.saturating_mul(2) {
        return Err(WavError::Invalid);
    }
    Ok(count)
}

/// PCM payload must be a whole number of frames.
#[no_panic]
fn check_data_size(channels: u16, size: u32) -> Result<(), WavError> {
    let frame_bytes = u32::from(channels).saturating_mul(2);
    match size.checked_rem(frame_bytes) {
        Some(0) => Ok(()),
        _ => Err(WavError::Invalid),
    }
}

/// Bytes of PCM to read: whole frames that fit in `output_len` and remain.
#[no_panic]
fn pcm_len(channels: u16, remaining: u32, output_len: usize) -> Result<usize, WavError> {
    let frame_bytes = usize::from(channels).saturating_mul(2);
    let partial = output_len
        .checked_rem(frame_bytes)
        .ok_or(WavError::Invalid)?;
    let capacity = output_len.saturating_sub(partial);
    if capacity == 0 && remaining != 0 {
        return Err(WavError::Invalid);
    }
    Ok(capacity.min(remaining as usize))
}

#[panic_unproven(reason = "async state machine; awaits embedded-io reads outside this crate")]
async fn read_exact(reader: &mut impl Read, bytes: &mut [u8]) -> Result<(), WavError> {
    reader.read_exact(bytes).await.map_err(|error| match error {
        ReadExactError::UnexpectedEof => WavError::Truncated,
        ReadExactError::Other(_) => WavError::Io,
    })
}

impl<R: Read + Seek> WavReader<R> {
    #[panic_unproven(
        reason = "async state machine; awaits embedded-io reads and seeks outside this crate"
    )]
    pub async fn open(mut reader: R) -> Result<Self, WavError> {
        let file_len = reader
            .seek(SeekFrom::End(0))
            .await
            .map_err(|_| WavError::Io)?;
        reader
            .seek(SeekFrom::Start(0))
            .await
            .map_err(|_| WavError::Io)?;
        let mut riff = [0; 12];
        read_exact(&mut reader, &mut riff).await?;
        let riff_end = riff_end(&riff, file_len)?;
        let mut position = 12;
        let mut channels = None;
        while riff_end - position >= 8 {
            let mut chunk = [0; 8];
            read_exact(&mut reader, &mut chunk).await?;
            position += 8;
            let (id, size) = chunk_header(&chunk);
            let next = next_chunk(position, size, riff_end)?;
            match &id {
                b"fmt " => {
                    if size < 16 {
                        return Err(WavError::Invalid);
                    }
                    let mut fmt = [0; 16];
                    read_exact(&mut reader, &mut fmt).await?;
                    channels = Some(parse_fmt(&fmt)?);
                }
                b"data" => {
                    let channels = channels.ok_or(WavError::Invalid)?;
                    check_data_size(channels, size)?;
                    return Ok(Self {
                        reader,
                        channels,
                        remaining: size,
                        data_offset: position,
                        data_len: size,
                    });
                }
                _ => {}
            }
            reader
                .seek(SeekFrom::Start(next))
                .await
                .map_err(|_| WavError::Io)?;
            position = next;
        }
        Err(WavError::Invalid)
    }

    /// Track length in whole seconds (every track is 44.1 kHz 16-bit).
    #[no_panic]
    pub fn length_secs(&self) -> u32 {
        // u64: channels * 88_200 cannot overflow it.
        let secs = u64::from(self.data_len)
            .checked_div(u64::from(self.channels) * (2 * 44_100))
            .unwrap_or(0);
        secs as u32
    }

    #[no_panic]
    pub fn channels(&self) -> u16 {
        self.channels
    }
    /// File offset where PCM data starts.
    #[no_panic]
    pub fn data_offset(&self) -> u64 {
        self.data_offset
    }
    #[no_panic]
    pub fn is_finished(&self) -> bool {
        self.remaining == 0
    }

    /// Fill whole PCM frames, joining short reads without consuming metadata.
    #[panic_unproven(reason = "async state machine; awaits embedded-io reads outside this crate")]
    pub async fn read_pcm(&mut self, output: &mut [u8]) -> Result<usize, WavError> {
        let bytes = pcm_len(self.channels, self.remaining, output.len())?;
        let buffer = output.get_mut(..bytes).ok_or(WavError::Invalid)?;
        read_exact(&mut self.reader, buffer).await?;
        self.remaining = self.remaining.saturating_sub(bytes as u32);
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use embassy_futures::block_on;
    use embedded_io_async::{ErrorKind, ErrorType};
    use std::{io::Cursor, vec::Vec};

    struct File {
        cursor: Cursor<Vec<u8>>,
        read_limit: usize,
        fail_read: bool,
        fail_seek: bool,
    }

    impl ErrorType for File {
        type Error = ErrorKind;
    }

    impl Read for File {
        async fn read(&mut self, output: &mut [u8]) -> Result<usize, ErrorKind> {
            if self.fail_read {
                return Err(ErrorKind::Other);
            }
            let capacity = output.len().min(self.read_limit);
            std::io::Read::read(&mut self.cursor, &mut output[..capacity])
                .map_err(|_| ErrorKind::Other)
        }
    }

    impl Seek for File {
        async fn seek(&mut self, from: SeekFrom) -> Result<u64, ErrorKind> {
            if self.fail_seek {
                return Err(ErrorKind::Other);
            }
            let from = match from {
                SeekFrom::Start(offset) => std::io::SeekFrom::Start(offset),
                SeekFrom::End(offset) => std::io::SeekFrom::End(offset),
                SeekFrom::Current(offset) => std::io::SeekFrom::Current(offset),
            };
            std::io::Seek::seek(&mut self.cursor, from).map_err(|_| ErrorKind::Other)
        }
    }

    fn fmt(channels: u16) -> [u8; 16] {
        let mut bytes = [0; 16];
        bytes[..2].copy_from_slice(&1u16.to_le_bytes());
        bytes[2..4].copy_from_slice(&channels.to_le_bytes());
        bytes[4..8].copy_from_slice(&44_100u32.to_le_bytes());
        bytes[8..12].copy_from_slice(&(44_100u32 * u32::from(channels * 2)).to_le_bytes());
        bytes[12..14].copy_from_slice(&(channels * 2).to_le_bytes());
        bytes[14..16].copy_from_slice(&16u16.to_le_bytes());
        bytes
    }

    fn file(chunks: &[(&[u8; 4], &[u8])]) -> File {
        let mut bytes = b"RIFF\0\0\0\0WAVE".to_vec();
        for (id, payload) in chunks {
            bytes.extend_from_slice(*id);
            bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            bytes.extend_from_slice(payload);
            if payload.len() % 2 != 0 {
                bytes.push(0);
            }
        }
        let size = bytes.len() as u32 - 8;
        bytes[4..8].copy_from_slice(&size.to_le_bytes());
        File {
            cursor: Cursor::new(bytes),
            read_limit: usize::MAX,
            fail_read: false,
            fail_seek: false,
        }
    }

    fn assert_open_error(file: File, expected: WavError) {
        assert_eq!(block_on(WavReader::open(file)).err(), Some(expected));
    }

    #[test]
    fn rejects_invalid_riff_and_wave_signatures() {
        for index in [0, 8] {
            let mut file = file(&[(b"fmt ", &fmt(1)), (b"data", &[0; 2])]);
            file.cursor.get_mut()[index] = b'X';
            assert_open_error(file, WavError::Invalid);
        }
    }

    #[test]
    fn distinguishes_truncated_header_and_invalid_riff_size() {
        let mut short = file(&[]);
        short.cursor.get_mut().truncate(11);
        assert_open_error(short, WavError::Truncated);

        let mut invalid = file(&[]);
        invalid.cursor.get_mut()[4..8].copy_from_slice(&3u32.to_le_bytes());
        assert_open_error(invalid, WavError::Invalid);

        let mut truncated = file(&[]);
        truncated.cursor.get_mut()[4..8].copy_from_slice(&5u32.to_le_bytes());
        assert_open_error(truncated, WavError::Truncated);
    }

    #[test]
    fn requires_format_before_data_and_a_data_chunk() {
        assert_open_error(file(&[(b"data", &[0; 2])]), WavError::Invalid);
        assert_open_error(file(&[(b"fmt ", &fmt(1))]), WavError::Invalid);
        assert_open_error(file(&[]), WavError::Invalid);
    }

    #[test]
    fn rejects_short_format_and_incorrect_block_alignment() {
        assert_open_error(
            file(&[(b"fmt ", &[0; 15]), (b"data", &[0; 2])]),
            WavError::Invalid,
        );
        for channels in [1, 2] {
            let mut format = fmt(channels);
            format[12..14].copy_from_slice(&1u16.to_le_bytes());
            assert_open_error(
                file(&[(b"fmt ", &format), (b"data", &[0; 4])]),
                WavError::Invalid,
            );
        }
    }

    #[test]
    fn rejects_unsupported_encoding_channels_rate_and_sample_width() {
        for (offset, value) in [(0, 3), (2, 0), (2, 3), (4, 48_000), (14, 8)] {
            let mut format = fmt(1);
            if offset == 4 {
                format[4..8].copy_from_slice(&(value as u32).to_le_bytes());
            } else {
                format[offset..offset + 2].copy_from_slice(&(value as u16).to_le_bytes());
            }
            assert_open_error(
                file(&[(b"fmt ", &format), (b"data", &[0; 2])]),
                WavError::Unsupported,
            );
        }
    }

    #[test]
    fn chunk_payload_and_padding_must_fit_inside_riff() {
        let mut oversized = file(&[(b"JUNK", &[0; 2])]);
        oversized.cursor.get_mut()[16..20].copy_from_slice(&4u32.to_le_bytes());
        assert_open_error(oversized, WavError::Truncated);

        let mut missing_padding = file(&[(b"JUNK", &[0])]);
        // Keep padding physically present, but outside declared RIFF boundary.
        missing_padding.cursor.get_mut()[4..8].copy_from_slice(&13u32.to_le_bytes());
        assert_open_error(missing_padding, WavError::Truncated);
    }

    #[test]
    fn pcm_reads_require_whole_frames_and_preserve_unused_output() {
        for channels in [1, 2] {
            let frame_bytes = channels as usize * 2;
            let pcm = [1, 0, 2, 0, 3, 0, 4, 0];
            let mut file = file(&[(b"fmt ", &fmt(channels)), (b"data", &pcm)]);
            file.read_limit = 1;
            let mut reader = block_on(WavReader::open(file)).unwrap();
            assert_eq!(reader.channels(), channels);
            assert_eq!(reader.data_offset(), 44);
            assert!(!reader.is_finished());

            let mut too_small = [0xee; 3];
            assert_eq!(
                block_on(reader.read_pcm(&mut too_small[..frame_bytes - 1])),
                Err(WavError::Invalid)
            );
            assert_eq!(too_small, [0xee; 3]);

            let mut output = [0xee; 5];
            let first = block_on(reader.read_pcm(&mut output)).unwrap();
            assert_eq!(first, 4);
            assert_eq!(&output[..first], &pcm[..first]);
            assert_eq!(output[4], 0xee);
            assert!(!reader.is_finished());
            let last = block_on(reader.read_pcm(&mut output)).unwrap();
            assert_eq!(&output[..last], &pcm[first..]);
            assert!(reader.is_finished());
            assert_eq!(block_on(reader.read_pcm(&mut [])), Ok(0));
        }
    }

    #[test]
    fn rejects_partial_pcm_frames() {
        for (channels, pcm_bytes) in [(1, 1), (2, 2), (2, 3)] {
            assert_open_error(
                file(&[(b"fmt ", &fmt(channels)), (b"data", &[0; 3][..pcm_bytes])]),
                WavError::Invalid,
            );
        }
    }

    #[test]
    fn reports_io_errors_during_open_and_pcm_read() {
        let mut read_failure = file(&[]);
        read_failure.fail_read = true;
        assert_open_error(read_failure, WavError::Io);
        let mut seek_failure = file(&[]);
        seek_failure.fail_seek = true;
        assert_open_error(seek_failure, WavError::Io);

        let mut reader = block_on(WavReader::open(file(&[
            (b"fmt ", &fmt(1)),
            (b"data", &[0; 2]),
        ])))
        .unwrap();
        reader.reader.fail_read = true;
        assert_eq!(block_on(reader.read_pcm(&mut [0; 2])), Err(WavError::Io));
        assert!(!reader.is_finished());
    }

    #[test]
    fn detects_pcm_truncation_after_open() {
        let mut reader = block_on(WavReader::open(file(&[
            (b"fmt ", &fmt(1)),
            (b"data", &[0; 4]),
        ])))
        .unwrap();
        reader.reader.cursor.get_mut().truncate(46);
        assert_eq!(
            block_on(reader.read_pcm(&mut [0; 4])),
            Err(WavError::Truncated)
        );
        assert!(!reader.is_finished());
    }
}
