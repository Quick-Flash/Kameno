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

/// Hand-rolled canonical 44-byte WAV header + PCM data, matching exactly the
/// fields the device's `stream_wav` (supren/src/tasks/audio.rs) checks: PCM
/// format (1), given channels, given sample rate, 16 bits per sample.
/// Deliberately not using a general-purpose WAV-writing crate — the header
/// is small enough to write by hand, which guarantees byte-for-byte
/// agreement with the one parser that actually matters, and stays trivially
/// hex-dumpable to verify.
pub fn build_wav_bytes(pcm: &[i16], channels: u16, sample_rate: u32) -> Vec<u8> {
    let bits_per_sample: u16 = 16;
    let block_align = channels * (bits_per_sample / 8);
    let byte_rate = sample_rate * block_align as u32;
    let data_len = (pcm.len() * 2) as u32;
    let riff_len = 36 + data_len;

    let mut out = Vec::with_capacity(44 + pcm.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_len.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // format = PCM
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits_per_sample.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for sample in pcm {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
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
        assert_eq!(riff_len as usize, 36 + pcm.len() * 2);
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
        assert_eq!(&bytes[36..40], b"data");
        assert_eq!(
            u32::from_le_bytes([bytes[40], bytes[41], bytes[42], bytes[43]]) as usize,
            pcm.len() * 2
        );
        assert_eq!(bytes.len(), 44 + pcm.len() * 2);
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
