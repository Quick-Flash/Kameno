/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! From decoded pictures and sound to the frame's file.

use std::io::{Seek, Write};
use std::time::Duration;

use frame_video::{FPS_MAX, FRAME_MAX, PRELOAD_MS};
use jpeg_encoder::{Encoder, ImageBuffer, JpegColorType, SamplingFactor};

use super::avi::Writer;
use super::scale::{Picture, Screen, screen};
use super::{LIMIT, TOO_LONG};

/// The JPEGs' quality, percent.
const QUALITY: u8 = 70;

/// Sound: 16-bit samples, left and right in turn.
pub struct Sound {
    pub rate: u32,
    pub samples: Vec<i16>,
}

/// Something that decodes a video.
pub trait Input {
    /// Pictures a second, about.
    fn fps(&self) -> f64;
    fn length(&self) -> Duration;
    /// The next picture and its time.
    fn picture(&mut self) -> Result<Option<(Duration, Picture)>, String>;
    /// The next sound, all at one rate. None at the end, or if there is none.
    fn sound(&mut self) -> Result<Option<Sound>, String>;
}

struct Pixels<'a>(&'a Screen);

impl ImageBuffer for Pixels<'_> {
    fn get_jpeg_color_type(&self) -> JpegColorType {
        JpegColorType::Ycbcr
    }

    fn width(&self) -> u16 {
        frame_video::WIDTH as u16
    }

    fn height(&self) -> u16 {
        frame_video::HEIGHT as u16
    }

    fn fill_buffers(&self, y: u16, buffers: &mut [Vec<u8>; 4]) {
        let (w, y) = (usize::from(self.width()), usize::from(y));
        buffers[0].extend_from_slice(&self.0.y[y * w..][..w]);
        // The encoder halves them again.
        for (out, half) in buffers[1..].iter_mut().zip([&self.0.cb, &self.0.cr]) {
            out.extend(half[y / 2 * (w / 2)..][..w / 2].iter().flat_map(|&c| [c, c]));
        }
    }
}

fn jpeg(p: &Picture) -> Result<Vec<u8>, String> {
    let screen = screen(p);
    let mut quality = QUALITY;
    loop {
        let mut out = Vec::with_capacity(128 * 1024);
        // With the standard Huffman tables: for its own, this encoder puts
        // each colour in a scan apart, which the frame cannot decode.
        let mut encoder = Encoder::new(&mut out, quality);
        encoder.set_sampling_factor(SamplingFactor::F_2_2);
        encoder.encode_image(Pixels(&screen)).map_err(|e| e.to_string())?;
        if out.len() <= FRAME_MAX || quality < 20 {
            return Ok(out);
        }
        quality -= 15;
    }
}

/// What goes in the file next.
enum Item {
    Sound(Vec<i16>),
    Picture(Picture),
    /// The last picture again.
    Again,
}

/// Write `items`, the pictures encoded side by side.
fn write<W: Write + Seek>(out: &mut Writer<W>, items: &mut Vec<Item>) -> Result<(), String> {
    let jpegs: Vec<_> = std::thread::scope(|scope| {
        let jobs: Vec<_> = items
            .iter()
            .filter_map(|item| match item {
                Item::Picture(p) => Some(scope.spawn(move || jpeg(p))),
                _ => None,
            })
            .collect();
        jobs.into_iter().map(|job| job.join().unwrap_or_else(|_| Err("could not scale a picture".into()))).collect()
    });
    let mut jpegs = jpegs.into_iter();
    for item in items.drain(..) {
        match item {
            Item::Sound(samples) => out.sound(&samples),
            Item::Again => out.picture(&[]),
            Item::Picture(_) => out.picture(&jpegs.next().unwrap_or(Ok(Vec::new()))?),
        }
        .map_err(|e| e.to_string())?;
    }
    if out.len() > LIMIT { Err(TOO_LONG.into()) } else { Ok(()) }
}

pub fn make<W: Write + Seek>(input: &mut dyn Input, out: W, progress: &mut dyn FnMut(f64)) -> Result<(), String> {
    let fps = (input.fps().round() as u32).clamp(1, FPS_MAX);
    let mut sound = input.sound()?;
    let rate = sound.as_ref().map(|s| s.rate);
    let mut out = Writer::new(out, fps, rate).map_err(|e| e.to_string())?;
    let (start, first) = input.picture()?.ok_or("there is no picture in it")?;
    let mut next = Some((start, first));
    let at_once = std::thread::available_parallelism().map_or(2, |n| n.get().min(6));
    let length = input.length().as_secs_f64().max(0.1);
    let mut items = Vec::new();
    let (mut samples, mut waiting, mut last) = (0u64, 0, start);
    for n in 0u32.. {
        let time = start + Duration::from_secs(1) * n / fps;
        // The sound goes ahead of its picture.
        while let (Some(rate), Some(s)) = (rate, &mut sound) {
            if samples * 1000 > ((time - start).as_millis() as u64 + u64::from(PRELOAD_MS)) * u64::from(rate) {
                break;
            }
            samples += s.samples.len() as u64 / 2;
            items.push(Item::Sound(std::mem::take(&mut s.samples)));
            sound = input.sound()?;
        }
        // The picture that is on at that time.
        let mut now = None;
        while let Some((at, _)) = next.as_ref()
            && *at <= time + Duration::from_secs(1) / fps / 2
        {
            last = *at;
            now = next.take().map(|(_, p)| p);
            next = input.picture()?;
        }
        if now.is_none() && next.is_none() && time > last {
            break;
        }
        waiting += usize::from(now.is_some());
        items.push(now.map_or(Item::Again, Item::Picture));
        if waiting == at_once {
            write(&mut out, &mut items)?;
            waiting = 0;
            progress((n as f64 / f64::from(fps) / length).min(1.0));
        }
    }
    write(&mut out, &mut items)?;
    progress(1.0);
    out.finish().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::video::{avi, scale};

    /// Two seconds at 60 pictures a second, with a pause in it, and sound.
    struct Fake(u32, u32);

    impl Input for Fake {
        fn fps(&self) -> f64 {
            59.94
        }

        fn length(&self) -> Duration {
            Duration::from_secs(2)
        }

        fn picture(&mut self) -> Result<Option<(Duration, Picture)>, String> {
            self.0 += if self.0 == 60 { 30 } else { 1 };
            // Files need not begin at zero.
            Ok((self.0 <= 120).then(|| (Duration::from_millis(500) + Duration::from_secs(1) * self.0 / 60, scale::tests::quarter(320, 180, 0))))
        }

        fn sound(&mut self) -> Result<Option<Sound>, String> {
            self.1 += 1;
            Ok((self.1 <= 94).then(|| Sound { rate: 48_000, samples: vec![0; 2048] }))
        }
    }

    #[test]
    fn makes_what_the_frame_plays() {
        let mut file = std::io::Cursor::new(Vec::new());
        let mut done = 0.0;
        make(&mut Fake(0, 0), &mut file, &mut |p| done = p).unwrap();
        assert_eq!(done, 1.0);
        let (format, frames, samples) = avi::tests::read(&file.into_inner());
        assert_eq!((format.frame_us, format.sound_rate), (33_333, Some(48_000)));
        assert!((59..=61).contains(&frames.len()), "{}", frames.len());
        // The pause shows one picture again and again.
        let again = frames.iter().filter(|f| f.is_empty()).count();
        assert!((13..=15).contains(&again), "{again}");
        assert!(samples >= 90 * 1024, "{samples}");
        let picture = image::load_from_memory(&frames[0]).unwrap().to_rgb8();
        assert_eq!(picture.dimensions(), (1024, 600));
        assert_eq!([picture.get_pixel(10, 10).0, picture.get_pixel(1010, 590).0], [[0; 3], [255; 3]]);
        // 4:2:0, baseline.
        let sof = frames[0].windows(2).position(|w| w == [0xff, 0xc0]).unwrap();
        assert_eq!(frames[0][sof + 11], 0x22);
        assert_eq!(frames[0].windows(2).filter(|w| *w == [0xff, 0xda]).count(), 1, "one scan");
    }
}
