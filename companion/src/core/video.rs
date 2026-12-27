/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Videos are made for the frame before they are sent: scaled to its
//! screen, turned as its panel sits, and written as the AVI of Motion JPEG
//! and plain sound it plays (`frame_video`).
//!
//! A computer does it with ffmpeg ([`ffmpeg`]). A phone has decoders of its
//! own ([`decode`]); [`make`] does the rest.

#[cfg(any(target_os = "android", test))]
mod avi;
#[cfg(target_os = "android")]
mod decode;
#[cfg(not(target_os = "android"))]
mod ffmpeg;
#[cfg(any(target_os = "android", test))]
mod make;
#[cfg(any(target_os = "android", test))]
mod scale;

use std::io::{Read, Seek, SeekFrom};

use frame_video::{Demux, Event, FRAME_MAX, HEIGHT, WIDTH};

/// The largest video the frame takes, bytes.
pub const LIMIT: u64 = 2 * 1024 * 1024 * 1024 - 1;
const TOO_LONG: &str = "too long: the frame takes about 20 to 40 minutes";

/// A video on this phone or computer: an open document, or its path.
#[cfg(target_os = "android")]
pub type Source = std::fs::File;
#[cfg(not(target_os = "android"))]
pub type Source = std::path::PathBuf;

/// Make `source` into a video for the frame at `out`. `progress` gets how
/// much is done, 0 to 1. One that was made already is only copied.
pub fn convert(source: &mut Source, out: &std::path::Path, progress: &mut dyn FnMut(f64)) -> Result<(), String> {
    #[cfg(target_os = "android")]
    let file = source;
    #[cfg(not(target_os = "android"))]
    let file = &mut std::fs::File::open(&source).map_err(|e| e.to_string())?;
    let io = |e: std::io::Error| e.to_string();
    let made = plays(file);
    file.seek(SeekFrom::Start(0)).map_err(io)?;
    if made {
        return std::io::copy(file, &mut std::fs::File::create(out).map_err(io)?).map(drop).map_err(io);
    }
    #[cfg(target_os = "android")]
    let done = decode::Decoder::open(file).and_then(|mut d| make::make(&mut d, std::fs::File::create(out).map_err(io)?, progress));
    #[cfg(not(target_os = "android"))]
    let done = ffmpeg::convert(source, out, progress);
    done
}

/// The frame's name for the video made from file `name`.
pub fn name(name: &str) -> String {
    format!("{}.avi", name.rsplit_once('.').map_or(name, |(stem, _)| stem))
}

/// Whether the frame plays `file` as it is: it finds a picture in it.
fn plays(file: &mut impl Read) -> bool {
    first_picture(file).is_some()
}

/// The first picture (a JPEG, turned as the frame's panel sits) of a video
/// made for the frame.
pub fn first_picture(file: &mut impl Read) -> Option<Vec<u8>> {
    let mut data = vec![0; FRAME_MAX];
    let mut demux = Demux::new(&mut data);
    let mut buf = vec![0; 64 * 1024];
    // The headers and the sound ahead of the first picture.
    let mut left = 1024 * 1024;
    while left > 0 {
        let Ok(n @ 1..) = file.read(&mut buf) else { return None };
        left -= n.min(left);
        let mut input = &buf[..n];
        loop {
            match demux.feed(&mut input) {
                Event::More => break,
                Event::Sound(_) => {}
                Event::Frame(len) => return demux.data().get(..len).map(<[u8]>::to_vec),
                Event::Bad(_) => return None,
            }
        }
    }
    None
}

/// Whether a video of this shape covers the screen (its edges cut), rather
/// than being shown whole between black bars: an upright one is not.
fn covers(width: u32, height: u32) -> bool {
    f64::from(width) / f64::from(height.max(1)) >= 1.3
}

const _: () = assert!(WIDTH == super::photo::SCREEN_W && HEIGHT == super::photo::SCREEN_H);
