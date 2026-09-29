/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::WavError;
use embedded_io_async::{Read, ReadExactError, Seek, SeekFrom};

pub struct WavReader<R> {
    reader: R,
    channels: u16,
    remaining: u32,
    data_offset: u64,
}

async fn read_exact(reader: &mut impl Read, bytes: &mut [u8]) -> Result<(), WavError> {
    reader.read_exact(bytes).await.map_err(|error| match error {
        ReadExactError::UnexpectedEof => WavError::Truncated,
        ReadExactError::Other(_) => WavError::Io,
    })
}

impl<R: Read + Seek> WavReader<R> {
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
        if &riff[..4] != b"RIFF" || &riff[8..] != b"WAVE" {
            return Err(WavError::Invalid);
        }
        let riff_end = 8 + u64::from(u32::from_le_bytes(riff[4..8].try_into().unwrap()));
        if riff_end < 12 {
            return Err(WavError::Invalid);
        }
        if riff_end > file_len {
            return Err(WavError::Truncated);
        }
        let mut position = 12;
        let mut channels = None;
        while riff_end - position >= 8 {
            let mut chunk = [0; 8];
            read_exact(&mut reader, &mut chunk).await?;
            position += 8;
            let size = u32::from_le_bytes(chunk[4..8].try_into().unwrap());
            let chunk_end = position + u64::from(size);
            let next = chunk_end + u64::from(size & 1);
            if next > riff_end {
                return Err(WavError::Truncated);
            }
            match &chunk[..4] {
                b"fmt " => {
                    if size < 16 {
                        return Err(WavError::Invalid);
                    }
                    let mut fmt = [0; 16];
                    read_exact(&mut reader, &mut fmt).await?;
                    let format = u16::from_le_bytes([fmt[0], fmt[1]]);
                    let count = u16::from_le_bytes([fmt[2], fmt[3]]);
                    let rate = u32::from_le_bytes(fmt[4..8].try_into().unwrap());
                    let bits = u16::from_le_bytes([fmt[14], fmt[15]]);
                    if format != 1 || !matches!(count, 1 | 2) || rate != 44_100 || bits != 16 {
                        return Err(WavError::Unsupported);
                    }
                    if u16::from_le_bytes([fmt[12], fmt[13]]) != count * 2 {
                        return Err(WavError::Invalid);
                    }
                    channels = Some(count);
                }
                b"data" => {
                    let channels = channels.ok_or(WavError::Invalid)?;
                    if size % u32::from(channels * 2) != 0 {
                        return Err(WavError::Invalid);
                    }
                    return Ok(Self {
                        reader,
                        channels,
                        remaining: size,
                        data_offset: position,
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

    pub fn channels(&self) -> u16 {
        self.channels
    }
    /// File offset where PCM data starts.
    pub fn data_offset(&self) -> u64 {
        self.data_offset
    }
    pub fn is_finished(&self) -> bool {
        self.remaining == 0
    }

    /// Fill whole PCM frames, joining short reads without consuming metadata.
    pub async fn read_pcm(&mut self, output: &mut [u8]) -> Result<usize, WavError> {
        let frame_bytes = self.channels as usize * 2;
        let capacity = output.len() - output.len() % frame_bytes;
        if capacity == 0 && self.remaining != 0 {
            return Err(WavError::Invalid);
        }
        let bytes = capacity.min(self.remaining as usize);
        read_exact(&mut self.reader, &mut output[..bytes]).await?;
        self.remaining -= bytes as u32;
        Ok(bytes)
    }
}
