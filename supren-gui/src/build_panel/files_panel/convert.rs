/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Standalone MP3 -> canonical WAV conversion tool.
//!
//! Produces exactly the preferred device format: PCM, mono, 44,100 Hz,
//! 16-bit. Real MP3s are
//! not guaranteed to already be 44.1kHz (48kHz is common), so this resamples
//! rather than rejecting — silently refusing those would make the whole tool
//! unreliable for a large class of real files.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, *};

use super::super::BuildPanel;

#[derive(Clone)]
pub struct ConvertedWav {
    pub file_name: String,
    pub bytes: Vec<u8>,
    pub sample_rate: u32,
    pub bits: u16,
    pub duration_secs: f32,
}

#[derive(Clone)]
pub enum ConvertStatus {
    Idle,
    Converting,
    Done,
}

pub struct ConvertToolState {
    session_id: u64,
    pub status: ConvertStatus,
    pub source_count: usize,
    pub results: Vec<ConvertedWav>,
    pub errors: Vec<String>,
    pub saved_to: Option<String>,
}

impl Default for ConvertToolState {
    fn default() -> Self {
        static NEXT_SESSION_ID: AtomicU64 = AtomicU64::new(1);
        Self {
            session_id: NEXT_SESSION_ID.fetch_add(1, Ordering::Relaxed),
            status: ConvertStatus::Idle,
            source_count: 0,
            results: Vec::new(),
            errors: Vec::new(),
            saved_to: None,
        }
    }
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
    let frame_count = pcm.len();
    let duration_secs = frame_count as f32 / final_rate as f32;
    let wav_bytes = build_wav_bytes(&pcm, channels, final_rate);

    let file_name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| format!("{s}.wav"))
        .unwrap_or_else(|| "converted.wav".to_string());

    Ok(ConvertedWav {
        file_name,
        bytes: wav_bytes,
        sample_rate: final_rate,
        bits: 16,
        duration_secs,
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

// `build_wav_bytes`/`float_to_i16_interleaved` live in the `wav-header`
// crate (see its doc comment) — a `#[test]` anywhere in `supren-gui` itself
// blows well past rustc's default macro-recursion limit and keeps climbing,
// simply from `cargo test` needing to instrument the whole crate alongside
// `gpui`'s deeply nested generic builder chains. Splitting the pure,
// dependency-free math into its own crate keeps its tests fast and isolated.
use wav_header::{build_wav_bytes, float_to_i16_interleaved};

// ── UI ───────────────────────────────────────────────────────────────────────

pub fn render_convert_tool(panel: &mut BuildPanel, cx: &mut Context<BuildPanel>) -> AnyElement {
    let Some(convert) = &panel.audio_converter else {
        return div().into_any_element();
    };
    let is_converting = matches!(convert.status, ConvertStatus::Converting);
    let source_count = convert.source_count;
    let results = convert
        .results
        .iter()
        .map(|wav| {
            (
                wav.file_name.clone(),
                wav.sample_rate,
                wav.bits,
                wav.duration_secs,
                wav.bytes.len(),
            )
        })
        .collect::<Vec<_>>();
    let errors = convert.errors.clone();
    let saved_to = convert.saved_to.clone();

    let choose_btn = div()
        .id("convert-choose-btn")
        .px_2()
        .py_px()
        .rounded_sm()
        .text_xs()
        .when(!is_converting, |el| {
            el.bg(rgb(0x1f6feb))
                .text_color(rgb(0xffffff))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(0x388bfd)))
                .on_click(cx.listener(|this, _, _, cx| trigger_convert(this, cx)))
        })
        .when(is_converting, |el| {
            el.bg(rgb(0x21262d)).text_color(rgb(0x484f58))
        })
        .child(if is_converting {
            "Converting…"
        } else {
            "Choose MP3s…"
        });

    let toolbar = div()
        .flex()
        .items_center()
        .gap_2()
        .px_3()
        .h(px(32.))
        .bg(rgb(0x161b22))
        .border_b_1()
        .border_color(rgb(0x161b22))
        .child(
            div()
                .text_sm()
                .text_color(rgb(0xc9d1d9))
                .child("Audio Converter"),
        )
        .child(choose_btn)
        .when(source_count > 0, |el| {
            el.child(
                div()
                    .text_xs()
                    .text_color(rgb(0x6b7280))
                    .child(format!("{source_count} selected")),
            )
        })
        .child(div().flex_1())
        .when(!results.is_empty() && !is_converting, |el| {
            let count = results.len();
            el.child(
                div()
                    .id("convert-save-all-btn")
                    .px_2()
                    .py_px()
                    .rounded_sm()
                    .text_xs()
                    .bg(rgb(0x238636))
                    .text_color(rgb(0xffffff))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(0x2ea043)))
                    .on_click(cx.listener(|this, _, _, cx| trigger_save_all(this, cx)))
                    .child(format!(
                        "Save {count} WAV{}…",
                        if count == 1 { "" } else { "s" }
                    )),
            )
        });

    let body: AnyElement = if !results.is_empty() || !errors.is_empty() {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .overflow_y_scroll()
            .children(results.into_iter().map(
                |(file_name, sample_rate, bits, duration_secs, bytes_len)| {
                    let details = format!(
                        "{} Hz · {}-bit · mono · {:.1}s · {}",
                        sample_rate,
                        bits,
                        duration_secs,
                        super::format_size(bytes_len as u32)
                    );
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .p_2()
                        .rounded_sm()
                        .bg(rgb(0x161b22))
                        .text_sm()
                        .text_color(rgb(0xc9d1d9))
                        .child(file_name)
                        .child(div().text_xs().text_color(rgb(0x6b7280)).child(details))
                },
            ))
            .children(errors.into_iter().map(|error| {
                div()
                    .p_2()
                    .rounded_sm()
                    .bg(rgb(0x2d1618))
                    .text_xs()
                    .text_color(rgb(0xf87171))
                    .child(error)
            }))
            .when_some(saved_to, |el, path| {
                el.child(
                    div()
                        .text_xs()
                        .text_color(rgb(0x34d399))
                        .child(format!("Saved WAVs to {path}")),
                )
            })
            .into_any_element()
    } else {
        div()
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .text_sm()
            .text_color(rgb(0x6b7280))
            .child("Choose one or more MP3 files. Device connection not required.")
            .into_any_element()
    };

    div()
        .flex_1()
        .flex()
        .flex_col()
        .child(toolbar)
        .child(body)
        .into_any_element()
}

/// Opens the MP3 picker on a background thread, then decodes/resamples/
/// encodes on a background thread too (symphonia+rubato work is not fast
/// enough to run on the UI thread without visibly stalling rendering).
fn trigger_convert(panel: &mut BuildPanel, cx: &mut Context<BuildPanel>) {
    let Some(session_id) = panel
        .audio_converter
        .as_ref()
        .map(|convert| convert.session_id)
    else {
        return;
    };
    cx.spawn(async move |this, cx| {
        let picked = cx
            .background_spawn(async {
                rfd::FileDialog::new()
                    .add_filter("MP3", &["mp3"])
                    .pick_files()
            })
            .await;
        let Some(paths) = picked else {
            return;
        };
        if paths.is_empty() {
            return;
        }

        let session_open = this
            .update(cx, |panel, cx| {
                let Some(convert) = &mut panel.audio_converter else {
                    return false;
                };
                if convert.session_id != session_id {
                    return false;
                }
                convert.status = ConvertStatus::Converting;
                convert.source_count = paths.len();
                convert.results.clear();
                convert.errors.clear();
                convert.saved_to = None;
                cx.notify();
                true
            })
            .unwrap_or(false);
        if !session_open {
            return;
        }

        let converted = cx
            .background_spawn(async move {
                paths
                    .into_iter()
                    .map(|path| {
                        let name = path
                            .file_name()
                            .and_then(|name| name.to_str())
                            .unwrap_or("audio file")
                            .to_string();
                        (name, convert_mp3_to_wav(&path))
                    })
                    .collect::<Vec<_>>()
            })
            .await;

        this.update(cx, |panel, cx| {
            if let Some(convert) = &mut panel.audio_converter {
                if convert.session_id != session_id {
                    return;
                }
                convert.status = ConvertStatus::Done;
                for (name, result) in converted {
                    match result {
                        Ok(wav) => convert.results.push(wav),
                        Err(error) => convert.errors.push(format!("{name}: {error}")),
                    }
                }
            }
            cx.notify();
        })
        .ok();
    })
    .detach();
}

fn trigger_save_all(panel: &mut BuildPanel, cx: &mut Context<BuildPanel>) {
    let Some((session_id, results)) = panel
        .audio_converter
        .as_ref()
        .map(|convert| (convert.session_id, convert.results.clone()))
        .filter(|(_, results)| !results.is_empty())
    else {
        return;
    };
    cx.spawn(async move |this, cx| {
        let saved = cx
            .background_spawn(async move {
                let directory = rfd::FileDialog::new().pick_folder()?;
                let mut names = std::collections::HashSet::new();
                for wav in &results {
                    if !names.insert(&wav.file_name) {
                        return Some(Err(format!(
                            "Multiple selected files produce {}. Rename one source first.",
                            wav.file_name
                        )));
                    }
                }
                for wav in results {
                    if let Err(error) = std::fs::write(directory.join(&wav.file_name), &wav.bytes) {
                        return Some(Err(format!("Could not save {}: {error}", wav.file_name)));
                    }
                }
                Some(Ok(directory.display().to_string()))
            })
            .await;
        if let Some(saved) = saved {
            this.update(cx, |panel, cx| {
                if let Some(convert) = &mut panel.audio_converter {
                    if convert.session_id != session_id {
                        return;
                    }
                    match saved {
                        Ok(path) => convert.saved_to = Some(path),
                        Err(error) => convert.errors.push(error),
                    }
                }
                cx.notify();
            })
            .ok();
        }
    })
    .detach();
}
