/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! MP3 to WAV conversion in the radio's preferred format: PCM, mono,
//! 44,100 Hz, 16-bit, with sector-aligned sample data. Other sample rates
//! are resampled rather than refused.

use std::path::Path;

pub struct ConvertedWav {
    pub file_name: String,
    pub bytes: Vec<u8>,
}

const TARGET_SAMPLE_RATE: u32 = 44_100;

/// Decode `path` (an MP3 file) and produce a canonical WAV byte buffer. Runs
/// entirely off the UI thread (called from a `cx.background_spawn` future).
pub fn convert_mp3_to_wav(path: &Path) -> Result<ConvertedWav, String> {
    use symphonia::core::audio::{AudioBufferRef, SampleBuffer};
    use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
    use symphonia::core::errors::Error as SymError;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let file = std::fs::File::open(path).map_err(|e| format!("Cannot open file: {e}"))?;
    let mss = MediaSourceStream::new(Box::new(file), MediaSourceStreamOptions::default());

    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| format!("Unrecognized audio format: {e}"))?;
    let mut format = probed.format;

    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| "No audio track found in file".to_string())?;
    let track_id = track.id;
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Unsupported codec: {e}"))?;

    let mut source_rate = 0u32;
    let mut source_channels = 0usize;
    let mut samples: Vec<f32> = Vec::new(); // interleaved

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(SymError::ResetRequired) => break,
            Err(_) => break,
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded: AudioBufferRef = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(SymError::DecodeError(_)) => continue,
            Err(_) => break,
        };
        let spec = *decoded.spec();
        source_rate = spec.rate;
        source_channels = spec.channels.count();
        let mut sample_buf = SampleBuffer::<f32>::new(decoded.frames() as u64, spec);
        sample_buf.copy_interleaved_ref(decoded);
        samples.extend_from_slice(sample_buf.samples());
    }

    if samples.is_empty() || source_rate == 0 {
        return Err("No decodable audio data found in file".to_string());
    }
    if source_channels != 1 && source_channels != 2 {
        return Err(format!(
            "Unsupported channel count: {source_channels} (only mono or stereo input is supported)"
        ));
    }

    // Device duplicates mono into both I2S channels. Keeping source stereo
    // doubles SD traffic, CRC work, and sample scaling for no useful output
    // benefit on current mono speaker hardware.
    let mono_samples = if source_channels == 2 {
        wav_header::stereo_to_mono(&samples)
    } else {
        samples
    };

    let (final_samples, final_rate) = if source_rate == TARGET_SAMPLE_RATE {
        (mono_samples, source_rate)
    } else {
        (
            resample_to_44100(&mono_samples, 1, source_rate)?,
            TARGET_SAMPLE_RATE,
        )
    };

    let channels = 1;
    let pcm = float_to_i16_interleaved(&final_samples);
    let wav_bytes = build_wav_bytes(&pcm, channels, final_rate);

    let file_name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| format!("{s}.wav"))
        .unwrap_or_else(|| "converted.wav".to_string());

    Ok(ConvertedWav {
        file_name,
        bytes: wav_bytes,
    })
}

/// De-interleaves, resamples every channel to 44,100 Hz via `rubato`'s FFT
/// resampler, then re-interleaves. Only reached when the source MP3 isn't
/// already 44.1kHz (a common case — 48kHz MP3s are everywhere).
fn resample_to_44100(
    samples: &[f32],
    channels: usize,
    source_rate: u32,
) -> Result<Vec<f32>, String> {
    use rubato::{FftFixedIn, Resampler};

    let frames = samples.len() / channels;
    let mut input: Vec<Vec<f32>> = vec![Vec::with_capacity(frames); channels];
    for frame in samples.chunks_exact(channels) {
        for (ch, &s) in frame.iter().enumerate() {
            input[ch].push(s);
        }
    }

    const CHUNK_SIZE: usize = 4096;
    let mut resampler = FftFixedIn::<f32>::new(
        source_rate as usize,
        TARGET_SAMPLE_RATE as usize,
        CHUNK_SIZE,
        2,
        channels,
    )
    .map_err(|e| format!("Resampler init failed: {e}"))?;

    let mut output: Vec<Vec<f32>> = vec![Vec::new(); channels];
    let mut pos = 0;
    while pos + CHUNK_SIZE <= frames {
        let chunk: Vec<&[f32]> = input.iter().map(|ch| &ch[pos..pos + CHUNK_SIZE]).collect();
        let processed = resampler
            .process(&chunk, None)
            .map_err(|e| format!("Resample failed: {e}"))?;
        for (out_ch, proc_ch) in output.iter_mut().zip(processed) {
            out_ch.extend(proc_ch);
        }
        pos += CHUNK_SIZE;
    }
    // Flush the tail (remaining < CHUNK_SIZE frames, plus the resampler's
    // internal delay) — pass it even if empty, `process_partial` pads either way.
    let tail: Vec<&[f32]> = input.iter().map(|ch| &ch[pos..]).collect();
    let processed = resampler
        .process_partial(Some(&tail), None)
        .map_err(|e| format!("Resample tail failed: {e}"))?;
    for (out_ch, proc_ch) in output.iter_mut().zip(processed) {
        out_ch.extend(proc_ch);
    }

    let out_frames = output.iter().map(|c| c.len()).min().unwrap_or(0);
    let mut interleaved = Vec::with_capacity(out_frames * channels);
    for i in 0..out_frames {
        for ch in &output {
            interleaved.push(ch[i]);
        }
    }
    Ok(interleaved)
}

// The WAV encoding lives in the `wav-header` crate so its tests stay small.
use wav_header::{build_wav_bytes, float_to_i16_interleaved};
