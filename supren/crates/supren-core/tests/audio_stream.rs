/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embedded_io_async::{ErrorKind, ErrorType, Read, Seek, SeekFrom};
use std::{
    future::Future,
    pin::pin,
    task::{Context, Poll, Waker},
};
use supren_core::audio_codec::{WavError, WavReader, dma_reader_crossed_writer};

fn ready<F: Future>(future: F) -> F::Output {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("memory reader must not block"),
    }
}

struct File {
    data: Vec<u8>,
    position: usize,
    limit: usize,
    fail_at: usize,
}
impl ErrorType for File {
    type Error = ErrorKind;
}
impl Read for File {
    async fn read(&mut self, output: &mut [u8]) -> Result<usize, ErrorKind> {
        if self.position >= self.fail_at {
            return Err(ErrorKind::Other);
        }
        let bytes = output
            .len()
            .min(self.limit)
            .min(self.data.len().saturating_sub(self.position));
        output[..bytes].copy_from_slice(&self.data[self.position..self.position + bytes]);
        self.position += bytes;
        Ok(bytes)
    }
}
impl Seek for File {
    async fn seek(&mut self, from: SeekFrom) -> Result<u64, ErrorKind> {
        let position = match from {
            SeekFrom::Start(value) => value as i64,
            SeekFrom::Current(value) => self.position as i64 + value,
            SeekFrom::End(value) => self.data.len() as i64 + value,
        };
        if position < 0 {
            return Err(ErrorKind::InvalidInput);
        }
        self.position = position as usize;
        Ok(position as u64)
    }
}
fn chunk(wav: &mut Vec<u8>, id: &[u8; 4], bytes: &[u8]) {
    wav.extend_from_slice(id);
    wav.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    wav.extend_from_slice(bytes);
    if bytes.len() % 2 != 0 {
        wav.push(0);
    }
}
fn file(channels: u16, pcm: &[u8]) -> File {
    let mut data = b"RIFF\0\0\0\0WAVE".to_vec();
    chunk(&mut data, b"JUNK", &[99]); // Odd chunk padding must be skipped.
    let mut fmt = [0; 18]; // Extended fmt chunk must also be skipped correctly.
    fmt[..2].copy_from_slice(&1u16.to_le_bytes());
    fmt[2..4].copy_from_slice(&channels.to_le_bytes());
    fmt[4..8].copy_from_slice(&44_100u32.to_le_bytes());
    fmt[12..14].copy_from_slice(&(channels * 2).to_le_bytes());
    fmt[14..16].copy_from_slice(&16u16.to_le_bytes());
    chunk(&mut data, b"fmt ", &fmt);
    chunk(&mut data, b"data", pcm);
    chunk(&mut data, b"LIST", b"metadata must never play");
    let size = data.len() as u32 - 8;
    data[4..8].copy_from_slice(&size.to_le_bytes());
    File {
        data,
        position: 0,
        limit: 1,
        fail_at: usize::MAX,
    }
}

#[test]
fn short_reads_join_frames_and_stop_before_trailing_metadata() {
    for channels in [1, 2] {
        let mut reader = ready(WavReader::open(file(channels, &[1, 0, 2, 0, 3, 0, 4, 0]))).unwrap();
        assert_eq!(reader.channels(), channels);
        // RIFF 12 + padded JUNK 10 + extended fmt 26 + data header 8.
        assert_eq!(reader.data_offset(), 56);
        let mut output = [0xee; 6];
        let first = ready(reader.read_pcm(&mut output)).unwrap();
        assert_eq!(first, if channels == 1 { 6 } else { 4 });
        assert_eq!(&output[..first], &[1, 0, 2, 0, 3, 0][..first]);
        assert!(!reader.is_finished());
        let last = ready(reader.read_pcm(&mut output)).unwrap();
        assert_eq!(first + last, 8);
        assert!(reader.is_finished());
        output.fill(0xee);
        assert_eq!(ready(reader.read_pcm(&mut output)), Ok(0));
        assert_eq!(output, [0xee; 6]);
    }
}

#[test]
fn empty_invalid_truncated_and_io_failed_streams_are_explicit() {
    let mut reader = ready(WavReader::open(file(1, &[]))).unwrap();
    assert!(reader.is_finished());
    assert_eq!(ready(reader.read_pcm(&mut [0; 8])), Ok(0));
    assert!(matches!(
        ready(WavReader::open(file(2, &[0; 2]))),
        Err(WavError::Invalid)
    ));
    let mut truncated = file(1, &[0; 2]);
    truncated.data.truncate(truncated.data.len() - 1);
    assert!(matches!(
        ready(WavReader::open(truncated)),
        Err(WavError::Truncated)
    ));
    let mut failure = file(1, &[0; 2]);
    failure.fail_at = 56; // PCM starts at byte 56, after JUNK/fmt/data headers.
    let mut reader = ready(WavReader::open(failure)).unwrap();
    assert_eq!(ready(reader.read_pcm(&mut [0; 8])), Err(WavError::Io));
}

#[test]
fn underruns_detect_wrap_and_repeated_reader_overtakes() {
    let crossed = |previous, current, writer, elapsed| {
        dma_reader_crossed_writer(previous, current, writer, elapsed, 512, 44_100)
    };
    assert!(!crossed(480, 16, 80, 1000));
    assert!(crossed(480, 80, 80, 2000));
    assert!(crossed(10, 10, 200, 11_610)); // Whole wrap cannot hide an underrun.
    assert!(!crossed(0, 88, 256, 2000)); // Restart begins with fresh buffered audio.
    assert!(crossed(88, 300, 256, 5000)); // Later underrun must still be detected.
}
