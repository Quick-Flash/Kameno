/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Canonical PCM WAV byte-buffer construction, split into its own tiny
//! dependency-free crate so its unit tests compile independently of
//! `supren-gui`'s heavy `gpui` builder-macro dependency graph — a `#[test]`
//! anywhere in the `supren-gui` binary crate blows well past rustc's default
//! macro-recursion limit (and keeps climbing, `256` -> `512` -> `1024` ->
//! runaway memory use past `4096`) simply from `cargo test` needing to
//! instrument the whole crate as one test harness alongside `gpui`'s deeply
//! nested generic `Div<...>` builder chains. This crate has none of that.

/// SD sectors are 512 bytes; sd_card_task streams PCM straight into SPI block
/// reads, so a data chunk starting mid-sector makes every read span two
/// physical sectors and pay two command/token-wait handshakes instead of one.
const SD_SECTOR_BYTES: usize = 512;

/// Padding bytes (including the filler chunk's own 8-byte header) needed so a
/// chunk header placed at `offset` puts its content on a sector boundary.
/// Zero when `offset` is already aligned.
fn sector_pad_len(offset: usize) -> usize {
    let target = offset + 8; // the filler's own header, or none if already aligned
    let mut gap = SD_SECTOR_BYTES - target % SD_SECTOR_BYTES;
    if gap == SD_SECTOR_BYTES {
        return 0;
    }
    if gap < 8 {
        gap += SD_SECTOR_BYTES; // must fit a valid chunk header
    }
    gap
}

/// Hand-rolled canonical WAV header + PCM data, matching exactly the fields
/// the device's `stream_wav` (supren/src/tasks/audio.rs) checks: PCM format
/// (1), given channels, given sample rate, 16 bits per sample. Deliberately
/// not using a general-purpose WAV-writing crate — the header is small
/// enough to write by hand, which guarantees byte-for-byte agreement with
/// the one parser that actually matters, and stays trivially hex-dumpable to
/// verify.
///
/// A `JUNK` filler chunk pads the data chunk onto an SD-sector boundary
/// (`sector_pad_len`); `supren_core::audio_codec`'s WAV parser already skips
/// chunks it doesn't recognize, so this is transparent on the device side.
pub fn build_wav_bytes(pcm: &[i16], channels: u16, sample_rate: u32) -> Vec<u8> {
    let bits_per_sample: u16 = 16;
    let block_align = channels * (bits_per_sample / 8);
    let byte_rate = sample_rate * block_align as u32;
    let data_len = (pcm.len() * 2) as u32;

    let mut out = Vec::with_capacity(44 + SD_SECTOR_BYTES + pcm.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&0u32.to_le_bytes()); // patched once the final length is known
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // format = PCM
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits_per_sample.to_le_bytes());

    let pad = sector_pad_len(out.len());
    if pad > 0 {
        let content_size = pad - 8;
        out.extend_from_slice(b"JUNK");
        out.extend_from_slice(&(content_size as u32).to_le_bytes());
        out.resize(out.len() + content_size, 0);
    }

    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for sample in pcm {
        out.extend_from_slice(&sample.to_le_bytes());
    }

    let riff_len = (out.len() - 8) as u32;
    out[4..8].copy_from_slice(&riff_len.to_le_bytes());
    out
}

const FILLER_ID: &[u8; 4] = b"JUNK";

#[derive(Debug, PartialEq, Eq)]
pub enum WavAlignError {
    NotRiffWave,
    Truncated,
    NoDataChunk,
}

/// (chunk-header offset, 4-byte id, content length) for each top-level chunk
/// after the RIFF/WAVE header.
fn iter_chunks(bytes: &[u8]) -> Result<Vec<(usize, [u8; 4], usize)>, WavAlignError> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(WavAlignError::NotRiffWave);
    }
    let mut offset = 12;
    let mut chunks = Vec::new();
    while offset + 8 <= bytes.len() {
        let mut id = [0u8; 4];
        id.copy_from_slice(&bytes[offset..offset + 4]);
        let size = u32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().unwrap()) as usize;
        let content_start = offset + 8;
        if content_start + size > bytes.len() {
            return Err(WavAlignError::Truncated);
        }
        chunks.push((offset, id, size));
        offset = content_start + size + (size & 1);
    }
    Ok(chunks)
}

/// (chunk-header offset, PCM content offset) of the "data" chunk.
fn find_data_chunk(bytes: &[u8]) -> Result<(usize, usize), WavAlignError> {
    iter_chunks(bytes)?
        .into_iter()
        .find(|(_, id, _)| id == b"data")
        .map(|(header, _, _)| (header, header + 8))
        .ok_or(WavAlignError::NoDataChunk)
}

/// Drop a filler chunk this module previously inserted before `data`, so
/// re-running realignment on an already-aligned file is a byte-for-byte
/// no-op instead of stacking padding.
fn strip_existing_filler(bytes: &[u8]) -> Result<Vec<u8>, WavAlignError> {
    let (data_header, _) = find_data_chunk(bytes)?;
    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(&bytes[..12]);
    let mut offset = 12;
    let mut dropped = 0usize;
    for (header, id, size) in iter_chunks(bytes)? {
        let chunk_end = header + 8 + size + (size & 1);
        if &id == FILLER_ID && header < data_header {
            dropped += chunk_end - offset;
            offset = chunk_end;
            continue;
        }
        out.extend_from_slice(&bytes[offset..chunk_end]);
        offset = chunk_end;
    }
    out.extend_from_slice(&bytes[offset..]);
    if dropped > 0 {
        let riff_len = u32::from_le_bytes(out[4..8].try_into().unwrap()) - dropped as u32;
        out[4..8].copy_from_slice(&riff_len.to_le_bytes());
    }
    Ok(out)
}

pub struct RealignedWav {
    pub bytes: Vec<u8>,
    /// Where PCM data currently starts in the file as given.
    pub old_pcm_offset: usize,
    /// Where PCM data starts in `bytes`.
    pub new_pcm_offset: usize,
}

/// Realign a WAV file that already exists on disk (e.g. on an SD card, from
/// before `build_wav_bytes` started sector-aligning new files) so its PCM
/// data starts on a 512-byte boundary. A no-op (`bytes` unchanged) when
/// already aligned. Idempotent otherwise: safe to run repeatedly.
pub fn realign_wav_bytes(bytes: &[u8]) -> Result<RealignedWav, WavAlignError> {
    let (_, current_pcm_offset) = find_data_chunk(bytes)?;
    let stripped = strip_existing_filler(bytes)?;
    let (data_header, pcm_offset) = find_data_chunk(&stripped)?;

    let pad = sector_pad_len(data_header);
    if pad == 0 {
        return Ok(RealignedWav {
            bytes: stripped,
            old_pcm_offset: current_pcm_offset,
            new_pcm_offset: pcm_offset,
        });
    }

    let content_size = pad - 8;
    let mut out = Vec::with_capacity(stripped.len() + pad);
    out.extend_from_slice(&stripped[..data_header]);
    out.extend_from_slice(FILLER_ID);
    out.extend_from_slice(&(content_size as u32).to_le_bytes());
    out.resize(out.len() + content_size, 0);
    out.extend_from_slice(&stripped[data_header..]);

    let riff_len = (out.len() - 8) as u32;
    out[4..8].copy_from_slice(&riff_len.to_le_bytes());

    Ok(RealignedWav {
        bytes: out,
        old_pcm_offset: current_pcm_offset,
        new_pcm_offset: pcm_offset + pad,
    })
}

/// Clamps and scales interleaved float samples (range roughly -1.0..=1.0,
/// as produced by symphonia's decoder) to interleaved 16-bit PCM.
pub fn float_to_i16_interleaved(samples: &[f32]) -> Vec<i16> {
    samples
        .iter()
        .map(|&s| (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16)
        .collect()
}

/// Average interleaved stereo samples into mono. Averaging instead of summing
/// keeps full-scale correlated channels inside input range.
pub fn stereo_to_mono(samples: &[f32]) -> Vec<f32> {
    samples
        .chunks_exact(2)
        .map(|frame| (frame[0] + frame[1]) * 0.5)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_wav_bytes_header_fields() {
        let pcm = [1i16, -1, 2, -2];
        let bytes = build_wav_bytes(&pcm, 2, 44_100);

        assert_eq!(&bytes[0..4], b"RIFF");
        let riff_len = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        assert_eq!(riff_len as usize, bytes.len() - 8);
        assert_eq!(&bytes[8..12], b"WAVE");
        assert_eq!(&bytes[12..16], b"fmt ");
        assert_eq!(
            u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]),
            16
        );
        assert_eq!(u16::from_le_bytes([bytes[20], bytes[21]]), 1); // PCM
        assert_eq!(u16::from_le_bytes([bytes[22], bytes[23]]), 2); // channels
        assert_eq!(
            u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]),
            44_100
        );
        // byte_rate = sample_rate * block_align
        assert_eq!(
            u32::from_le_bytes([bytes[28], bytes[29], bytes[30], bytes[31]]),
            44_100 * 4
        );
        assert_eq!(u16::from_le_bytes([bytes[32], bytes[33]]), 4); // block_align
        assert_eq!(u16::from_le_bytes([bytes[34], bytes[35]]), 16); // bits

        // fmt chunk ends at 36; JUNK padding follows, then data on a sector boundary.
        assert_eq!(&bytes[36..40], b"JUNK");
        let junk_len = u32::from_le_bytes([bytes[40], bytes[41], bytes[42], bytes[43]]) as usize;
        let data_header = 44 + junk_len;
        assert_eq!((data_header + 8) % SD_SECTOR_BYTES, 0); // PCM payload start, not the chunk header
        assert_eq!(&bytes[data_header..data_header + 4], b"data");
        assert_eq!(
            u32::from_le_bytes(bytes[data_header + 4..data_header + 8].try_into().unwrap())
                as usize,
            pcm.len() * 2
        );
        assert_eq!(bytes.len(), data_header + 8 + pcm.len() * 2);
    }

    #[test]
    fn test_data_chunk_always_starts_on_a_sector_boundary() {
        // Sweep enough sample counts to cover every possible pre-padding
        // remainder, for both channel counts (block_align changes nothing
        // about header layout, but exercise it anyway).
        for channels in [1u16, 2] {
            for samples in 0..(SD_SECTOR_BYTES / 2) {
                let pcm = vec![0i16; samples];
                let bytes = build_wav_bytes(&pcm, channels, 44_100);
                let data_at = bytes
                    .windows(4)
                    .position(|w| w == b"data")
                    .expect("data chunk present");
                assert_eq!((data_at + 8) % SD_SECTOR_BYTES, 0, "samples={samples}"); // PCM payload start
                assert_eq!(&bytes[data_at + 8..], pcm_le_bytes(&pcm));
            }
        }
    }

    fn pcm_le_bytes(pcm: &[i16]) -> Vec<u8> {
        pcm.iter().flat_map(|s| s.to_le_bytes()).collect()
    }

    #[test]
    fn test_sector_pad_len_is_never_smaller_than_a_chunk_header() {
        for offset in 0..SD_SECTOR_BYTES * 2 {
            let pad = sector_pad_len(offset);
            assert!(pad == 0 || pad >= 8, "offset={offset} pad={pad}");
            assert_eq!((offset + pad + 8) % SD_SECTOR_BYTES, 0, "offset={offset}");
        }
    }

    /// A canonical 44-byte-header WAV with no padding: what a pre-existing
    /// file on the SD card looks like, since `build_wav_bytes` only started
    /// sector-aligning new files.
    fn unaligned_wav(pcm: &[i16], channels: u16, extra_chunk: &[u8]) -> Vec<u8> {
        let data_len = (pcm.len() * 2) as u32;
        let body_len = 4 + 24 + extra_chunk.len() + 8 + pcm.len() * 2;
        let mut out = Vec::with_capacity(8 + body_len);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(body_len as u32).to_le_bytes());
        out.extend_from_slice(b"WAVE");
        out.extend_from_slice(b"fmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&channels.to_le_bytes());
        out.extend_from_slice(&44_100u32.to_le_bytes());
        out.extend_from_slice(&(44_100 * channels as u32 * 2).to_le_bytes());
        out.extend_from_slice(&(channels * 2).to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(extra_chunk);
        out.extend_from_slice(b"data");
        out.extend_from_slice(&data_len.to_le_bytes());
        for sample in pcm {
            out.extend_from_slice(&sample.to_le_bytes());
        }
        out
    }

    #[test]
    fn test_realign_moves_misaligned_pcm_onto_a_sector_boundary() {
        let original = unaligned_wav(&[1, -1, 2, -2], 2, &[]);
        let result = realign_wav_bytes(&original).unwrap();
        assert_eq!(result.old_pcm_offset, 44);
        assert_ne!(result.old_pcm_offset % SD_SECTOR_BYTES, 0);
        assert_eq!(result.new_pcm_offset % SD_SECTOR_BYTES, 0);
    }

    #[test]
    fn test_realign_preserves_pcm_bytes_exactly() {
        let pcm: Vec<i16> = (0..300).map(|n| n as i16 * 7 - 900).collect();
        let original = unaligned_wav(&pcm, 1, &[]);
        let result = realign_wav_bytes(&original).unwrap();
        let (_, pcm_start) = find_data_chunk(&result.bytes).unwrap();
        assert_eq!(pcm_start, result.new_pcm_offset);
        assert_eq!(&result.bytes[pcm_start..], pcm_le_bytes(&pcm));
    }

    #[test]
    fn test_realign_updates_riff_size_field() {
        let original = unaligned_wav(&[0; 50], 1, &[]);
        let result = realign_wav_bytes(&original).unwrap();
        let riff_len = u32::from_le_bytes(result.bytes[4..8].try_into().unwrap());
        assert_eq!(riff_len as usize, result.bytes.len() - 8);
    }

    #[test]
    fn test_realign_is_idempotent() {
        let original = unaligned_wav(&[3, -3, 4, -4, 5, -5], 2, &[]);
        let once = realign_wav_bytes(&original).unwrap();
        let twice = realign_wav_bytes(&once.bytes).unwrap();
        assert_eq!(twice.bytes, once.bytes);
        assert_eq!(twice.old_pcm_offset, twice.new_pcm_offset);
    }

    #[test]
    fn test_realign_is_a_true_no_op_on_output_from_build_wav_bytes() {
        // build_wav_bytes already aligns; realigning its output must not
        // touch a single byte.
        let already_aligned = build_wav_bytes(&[1, 2, 3, 4, 5], 1, 44_100);
        let result = realign_wav_bytes(&already_aligned).unwrap();
        assert_eq!(result.bytes, already_aligned);
        assert_eq!(result.old_pcm_offset, result.new_pcm_offset);
    }

    #[test]
    fn test_realign_preserves_chunks_between_fmt_and_data() {
        let extra = [b"LIST".as_slice(), &4u32.to_le_bytes(), b"INFO"].concat();
        let original = unaligned_wav(&[5, -5, 6, -6], 2, &extra);
        let result = realign_wav_bytes(&original).unwrap();
        assert!(
            result
                .bytes
                .windows(extra.len())
                .any(|w| w == extra.as_slice())
        );
    }

    #[test]
    fn test_realign_rejects_non_riff_input() {
        assert!(matches!(
            realign_wav_bytes(b"not a wav file"),
            Err(WavAlignError::NotRiffWave)
        ));
    }

    #[test]
    fn test_build_wav_bytes_mono() {
        let pcm = [0i16; 10];
        let bytes = build_wav_bytes(&pcm, 1, 44_100);
        assert_eq!(u16::from_le_bytes([bytes[22], bytes[23]]), 1); // channels
        assert_eq!(u16::from_le_bytes([bytes[32], bytes[33]]), 2); // block_align
    }

    #[test]
    fn test_float_to_i16_clamps_and_scales() {
        let samples = [0.0f32, 1.0, -1.0, 2.0, -2.0, 0.5];
        let pcm = float_to_i16_interleaved(&samples);
        assert_eq!(pcm[0], 0);
        assert_eq!(pcm[1], i16::MAX);
        assert_eq!(pcm[3], i16::MAX); // clamped from 2.0
        assert_eq!(pcm[4], -i16::MAX); // clamped from -2.0
    }

    #[test]
    fn stereo_downmix_averages_each_frame() {
        let stereo = [1.0, 1.0, 1.0, -1.0, -0.5, 0.5];

        assert_eq!(stereo_to_mono(&stereo), [1.0, 0.0, 0.0]);
    }
}
