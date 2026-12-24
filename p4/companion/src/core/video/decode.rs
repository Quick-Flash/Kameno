/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Android's own video and sound decoders, through the NDK.

#![allow(unsafe_code)]

use std::collections::VecDeque;
use std::ffi::{CStr, CString, c_char};
use std::fs::File;
use std::os::fd::AsRawFd;
use std::ptr::{NonNull, null_mut};
use std::time::Duration;

use ndk_sys::*;

use super::make::{Input, Sound};
use super::scale::{Picture, Plane};

/// `MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420Flexible`: a layout
/// of 4:2:0, the decoder's choice.
const YUV420_FLEXIBLE: i32 = 0x7f42_0888;
const YUV420_PLANAR: i32 = 19;
/// 10 bits a sample, in the upper bits of two bytes.
const YUV420_P010: i32 = 54;
/// `MediaFormat.COLOR_*`.
const RANGE_FULL: i32 = 1;
const STANDARD_BT601: [i32; 2] = [2, 4];
const TRANSFER_SDR: i32 = 3;
/// Give up on a decoder that is quiet for this long.
const PATIENCE: u32 = 500;
const WAIT_US: i64 = 10_000;

struct Format(NonNull<AMediaFormat>);

impl Format {
    fn new(format: *mut AMediaFormat) -> Result<Self, String> {
        NonNull::new(format).map(Format).ok_or_else(|| "no format".into())
    }

    fn int(&self, key: &CStr) -> Option<i32> {
        let mut value = 0;
        // SAFETY: a live format, and a key and a place that outlive the call.
        unsafe { AMediaFormat_getInt32(self.0.as_ptr(), key.as_ptr(), &mut value) }.then_some(value)
    }

    fn long(&self, key: &CStr) -> Option<i64> {
        let mut value = 0;
        // SAFETY: as above.
        unsafe { AMediaFormat_getInt64(self.0.as_ptr(), key.as_ptr(), &mut value) }.then_some(value)
    }

    fn rect(&self, key: &CStr) -> Option<[i32; 4]> {
        let mut r = [0; 4];
        let [left, top, right, bottom] = &mut r;
        // SAFETY: as above.
        unsafe { AMediaFormat_getRect(self.0.as_ptr(), key.as_ptr(), left, top, right, bottom) }.then_some(r)
    }

    /// The pictures' layout (`MediaImage2` in Android's sources), which a
    /// decoder of flexible 4:2:0 tells: of Y, Cb and Cr the first byte, and
    /// the steps to the next sample and row.
    fn layout(&self) -> Option<[Plane; 3]> {
        let (mut data, mut size) = (null_mut(), 0);
        // SAFETY: as above; the bytes live as long as the format, and are copied.
        let bytes = unsafe {
            if !AMediaFormat_getBuffer(self.0.as_ptr(), c"image-data".as_ptr(), &mut data, &mut size) || data.is_null() {
                return None;
            }
            std::slice::from_raw_parts(data.cast::<u8>(), size as usize).to_vec()
        };
        let word = |i: usize| bytes.as_chunks::<4>().0.get(i).map(|b| u32::from_ne_bytes(*b) as usize);
        // Type 1 is YUV. Then: planes, width, height, bits, bits in memory.
        if word(0)? != 1 || word(1)? < 3 {
            return None;
        }
        let deep = word(5)?.div_ceil(8);
        let mut planes = [Plane::default(); 3];
        for (i, plane) in planes.iter_mut().enumerate() {
            let at = 6 + i * 5;
            *plane = Plane { first: word(at)? + deep - 1, step: word(at + 1)?, stride: word(at + 2)? };
        }
        Some(planes)
    }

    fn mime(&self) -> Option<CString> {
        let mut value: *const c_char = std::ptr::null();
        // SAFETY: as above; the text lives as long as the format, and is copied.
        unsafe { AMediaFormat_getString(self.0.as_ptr(), c"mime".as_ptr(), &mut value).then(|| CStr::from_ptr(value).to_owned()) }
    }

    fn set(&self, key: &CStr, value: i32) {
        // SAFETY: as above.
        unsafe { AMediaFormat_setInt32(self.0.as_ptr(), key.as_ptr(), value) };
    }
}

impl Drop for Format {
    fn drop(&mut self) {
        // SAFETY: ours, and not used again.
        unsafe { AMediaFormat_delete(self.0.as_ptr()) };
    }
}

/// The file's encoded samples, by track. The video and the sound are read
/// at different speeds: what comes early for one waits.
struct Samples {
    extractor: NonNull<AMediaExtractor>,
    waiting: Vec<VecDeque<(i64, Vec<u8>)>>,
}

impl Samples {
    fn next(&mut self, track: usize) -> Option<(i64, Vec<u8>)> {
        loop {
            if let Some(sample) = self.waiting.get_mut(track)?.pop_front() {
                return Some(sample);
            }
            let ex = self.extractor.as_ptr();
            // SAFETY: a live extractor, and a buffer of the size given.
            unsafe {
                let size = usize::try_from(AMediaExtractor_getSampleSize(ex)).ok()?;
                let of = usize::try_from(AMediaExtractor_getSampleTrackIndex(ex)).ok()?;
                let mut data = vec![0; size];
                let n = usize::try_from(AMediaExtractor_readSampleData(ex, data.as_mut_ptr(), size)).ok()?;
                data.truncate(n);
                let time = AMediaExtractor_getSampleTime(ex);
                AMediaExtractor_advance(ex);
                self.waiting.get_mut(of)?.push_back((time, data));
            }
        }
    }
}

impl Drop for Samples {
    fn drop(&mut self) {
        // SAFETY: ours, and not used again.
        unsafe { AMediaExtractor_delete(self.extractor.as_ptr()) };
    }
}

/// One track's decoder.
struct Codec {
    codec: NonNull<AMediaCodec>,
    track: usize,
    /// Of what comes out.
    format: Format,
    fed: bool,
    done: bool,
}

impl Codec {
    fn new(track: usize, format: &Format) -> Result<Self, String> {
        let mime = format.mime().ok_or("no format")?;
        let cannot = || format!("this phone cannot decode {}", mime.to_string_lossy());
        // SAFETY: live objects; a null surface has it decode to memory.
        unsafe {
            let codec = NonNull::new(AMediaCodec_createDecoderByType(mime.as_ptr())).ok_or_else(cannot)?;
            let ok = AMediaCodec_configure(codec.as_ptr(), format.0.as_ptr(), null_mut(), null_mut(), 0) == media_status_t::AMEDIA_OK
                && AMediaCodec_start(codec.as_ptr()) == media_status_t::AMEDIA_OK;
            let out = Format::new(AMediaCodec_getOutputFormat(codec.as_ptr()));
            match out {
                Ok(format) if ok => Ok(Codec { codec, track, format, fed: false, done: false }),
                _ => {
                    AMediaCodec_delete(codec.as_ptr());
                    Err(cannot())
                }
            }
        }
    }

    /// The next decoded buffer and its time, µs.
    fn next(&mut self, samples: &mut Samples) -> Result<Option<(i64, Vec<u8>)>, String> {
        let codec = self.codec.as_ptr();
        let mut quiet = 0;
        while !self.done {
            // SAFETY: a live, started codec. Its buffers are used between
            // dequeuing and queuing or releasing them, within their sizes.
            unsafe {
                while !self.fed {
                    let Ok(i) = usize::try_from(AMediaCodec_dequeueInputBuffer(codec, 0)) else { break };
                    let mut room = 0;
                    let to = AMediaCodec_getInputBuffer(codec, i, &mut room);
                    let (time, data) = samples.next(self.track).unwrap_or_default();
                    if to.is_null() || data.len() > room {
                        return Err("the phone's decoder did not take it".into());
                    }
                    std::ptr::copy_nonoverlapping(data.as_ptr(), to, data.len());
                    self.fed = data.is_empty();
                    let flags = if self.fed { AMEDIACODEC_BUFFER_FLAG_END_OF_STREAM as u32 } else { 0 };
                    AMediaCodec_queueInputBuffer(codec, i, 0, data.len(), time.max(0) as u64, flags);
                }
                let mut info: AMediaCodecBufferInfo = std::mem::zeroed();
                let i = AMediaCodec_dequeueOutputBuffer(codec, &mut info, WAIT_US);
                if let Ok(i) = usize::try_from(i) {
                    self.done = info.flags & AMEDIACODEC_BUFFER_FLAG_END_OF_STREAM as u32 != 0;
                    let mut size = 0;
                    let from = AMediaCodec_getOutputBuffer(codec, i, &mut size);
                    let (at, len) = (info.offset.max(0) as usize, info.size.max(0) as usize);
                    let data = if from.is_null() || at + len > size { Vec::new() } else { std::slice::from_raw_parts(from.add(at), len).to_vec() };
                    AMediaCodec_releaseOutputBuffer(codec, i, false);
                    if !data.is_empty() {
                        return Ok(Some((info.presentationTimeUs, data)));
                    }
                } else if i == AMEDIACODEC_INFO_OUTPUT_FORMAT_CHANGED as isize {
                    self.format = Format::new(AMediaCodec_getOutputFormat(codec))?;
                } else if i == AMEDIACODEC_INFO_TRY_AGAIN_LATER as isize {
                    quiet += 1;
                    if quiet > PATIENCE {
                        return Err("the phone's decoder stopped".into());
                    }
                } else if i != AMEDIACODEC_INFO_OUTPUT_BUFFERS_CHANGED as isize {
                    return Err("the phone's decoder failed".into());
                }
            }
        }
        Ok(None)
    }
}

impl Drop for Codec {
    fn drop(&mut self) {
        // SAFETY: ours, and not used again.
        unsafe {
            AMediaCodec_stop(self.codec.as_ptr());
            AMediaCodec_delete(self.codec.as_ptr());
        }
    }
}

pub struct Decoder {
    video: Codec,
    sound: Option<Codec>,
    samples: Samples,
    fps: f64,
    length: Duration,
    turns: u8,
}

impl Decoder {
    pub fn open(file: &File) -> Result<Self, String> {
        let len = file.metadata().map_err(|e| e.to_string())?.len();
        // SAFETY: `file` is open during the call, which duplicates it.
        let (extractor, opened) = unsafe {
            let ex = NonNull::new(AMediaExtractor_new()).ok_or("no extractor")?;
            (ex, AMediaExtractor_setDataSourceFd(ex.as_ptr(), file.as_raw_fd(), 0, len as _))
        };
        let mut samples = Samples { extractor, waiting: Vec::new() };
        if opened != media_status_t::AMEDIA_OK {
            return Err("not a video this phone can read".into());
        }
        let ex = extractor.as_ptr();
        // SAFETY: a live extractor.
        let tracks = unsafe { AMediaExtractor_getTrackCount(ex) };
        samples.waiting.resize_with(tracks, VecDeque::new);
        let (mut video, mut sound) = (None, None);
        for track in 0..tracks {
            // SAFETY: as above, and one of its tracks.
            let format = Format::new(unsafe { AMediaExtractor_getTrackFormat(ex, track) })?;
            let kind = format.mime().unwrap_or_default();
            let slot = match kind.to_bytes() {
                m if m.starts_with(b"video/") => &mut video,
                m if m.starts_with(b"audio/") => &mut sound,
                _ => continue,
            };
            if slot.is_none() {
                *slot = Some((track, format));
            }
        }
        let (track, format) = video.ok_or("there is no picture in it")?;
        format.set(c"color-format", YUV420_FLEXIBLE);
        // HDR to the usual colours, where the phone can.
        format.set(c"color-transfer-request", TRANSFER_SDR);
        let codec = Codec::new(track, &format)?;
        // Sound the phone cannot decode is left out.
        let sound = sound.and_then(|(track, format)| Codec::new(track, &format).ok());
        for track in [Some(codec.track), sound.as_ref().map(|s| s.track)].into_iter().flatten() {
            // SAFETY: as above.
            unsafe { AMediaExtractor_selectTrack(ex, track) };
        }
        Ok(Decoder {
            fps: format.int(c"frame-rate").filter(|f| *f > 0).map_or(30.0, f64::from),
            length: Duration::from_micros(format.long(c"durationUs").unwrap_or(0).max(0) as u64),
            turns: (format.int(c"rotation-degrees").unwrap_or(0).rem_euclid(360) / 90) as u8,
            video: codec,
            sound,
            samples,
        })
    }
}

impl Input for Decoder {
    fn fps(&self) -> f64 {
        self.fps
    }

    fn length(&self) -> Duration {
        self.length
    }

    fn picture(&mut self) -> Result<Option<(Duration, Picture)>, String> {
        let Some((time, data)) = self.video.next(&mut self.samples)? else { return Ok(None) };
        let f = &self.video.format;
        let int = |key: &CStr| f.int(key).and_then(|v| usize::try_from(v).ok()).filter(|v| *v > 0);
        let (Some(width), Some(height)) = (int(c"width"), int(c"height")) else { return Err("no picture size".into()) };
        let color = f.int(c"color-format").unwrap_or(0);
        // Without a layout. Bytes a sample; the upper one of two counts.
        let deep = if color == YUV420_P010 { 2 } else { 1 };
        let stride = int(c"stride").unwrap_or(0).max(width * deep);
        let rows = int(c"slice-height").unwrap_or(0).max(height);
        let [left, top, right, bottom] = f.rect(c"crop").map_or([0, 0, width - 1, height - 1], |r| r.map(|v| v.max(0) as usize));
        let (right, bottom) = (right.min(width - 1), bottom.min(height - 1));
        // Colour begins on an even place.
        let (left, top) = (left.min(right) & !1, top.min(bottom) & !1);
        let colour = stride * rows;
        let whole = f.layout().unwrap_or_else(|| {
            let plane = |first, step, stride| Plane { first: first + deep - 1, step, stride };
            let y = plane(0, deep, stride);
            // Flexible, and no word of how: planar, as Android's own are.
            if color == YUV420_PLANAR || color == YUV420_FLEXIBLE {
                [y, plane(colour, 1, stride / 2), plane(colour + colour / 4, 1, stride / 2)]
            } else {
                [y, plane(colour, 2 * deep, stride), plane(colour + deep, 2 * deep, stride)]
            }
        });
        let [y, cb, cr] = whole;
        let from = |p: Plane, half: usize| Plane { first: p.first + top / half * p.stride + left / half * p.step, ..p };
        let planes = [from(y, 1), from(cb, 2), from(cr, 2)];
        let (width, height) = (right - left + 1, bottom - top + 1);
        let end = |p: &Plane, w: usize, h: usize| p.first + (w - 1) * p.step + (h - 1) * p.stride;
        let [y, cb, cr] = &planes;
        let (half_w, half_h) = (width.div_ceil(2), height.div_ceil(2));
        if [end(y, width, height), end(cb, half_w, half_h), end(cr, half_w, half_h)].iter().any(|&end| end >= data.len()) {
            return Err(format!("the phone's decoder gives pictures in a way this app does not know ({color})"));
        }
        let hd = match f.int(c"color-standard") {
            Some(standard) => !STANDARD_BT601.contains(&standard),
            None => width.max(height) >= 1280,
        };
        let picture = Picture { width, height, planes, data, turns: self.turns, full_range: f.int(c"color-range") == Some(RANGE_FULL), hd };
        Ok(Some((Duration::from_micros(time.max(0) as u64), picture)))
    }

    fn sound(&mut self) -> Result<Option<Sound>, String> {
        let Some(codec) = &mut self.sound else { return Ok(None) };
        let Some((_, data)) = codec.next(&mut self.samples)? else { return Ok(None) };
        let rate = codec.format.int(c"sample-rate").and_then(|r| u32::try_from(r).ok()).filter(|r| *r > 0).ok_or("no sample rate")?;
        let channels = codec.format.int(c"channel-count").map_or(1, |c| c.max(1) as usize);
        let samples: Vec<i16> = data.as_chunks::<2>().0.iter().map(|s| i16::from_le_bytes(*s)).collect();
        // Mono on both sides; of more, the front ones.
        let samples = samples.chunks_exact(channels).flat_map(|c| [c[0], c[1.min(channels - 1)]]).collect();
        Ok(Some(Sound { rate, samples }))
    }
}
