/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The video files the frame plays: AVI, with pictures the P4's JPEG engine
//! decodes straight into the frame buffer and sound that needs no decoding.
//! The companion app makes them.
//!
//! - Motion JPEG, each picture a baseline JPEG of exactly [`WIDTH`] x
//!   [`HEIGHT`], full-range YCbCr sampled 4:2:0, stored turned by 180
//!   degrees as the panel sits in the case, at most [`FRAME_MAX`] bytes.
//! - Optional sound: 16-bit stereo PCM, [`PRELOAD_MS`] ahead of its picture.

#![no_std]

pub const WIDTH: u32 = 1024;
pub const HEIGHT: u32 = 600;
/// The largest JPEG.
pub const FRAME_MAX: usize = 256 * 1024;
/// The fastest the pictures may come.
pub const FPS_MAX: u32 = 30;
/// How far the sound is ahead of the pictures in the file, so that it does
/// not run out while a picture is read.
pub const PRELOAD_MS: u32 = 250;

/// What a file holds, from its headers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Format {
    pub width: u32,
    pub height: u32,
    /// Time from one picture to the next.
    pub frame_us: u32,
    /// Samples a second, if it has sound.
    pub sound_rate: Option<u32>,
}

/// What [`Demux::feed`] came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// All input is used; feed it more.
    More,
    /// A picture is in the first bytes of [`Demux::data`]. None: it shows
    /// the last one again.
    Frame(usize),
    /// Sound, likewise.
    Sound(usize),
    /// Not a file the frame plays.
    Bad(&'static str),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    /// A chunk's name and size.
    Head,
    /// The rest of a list's head: what is in it.
    List,
    /// A header chunk, by its name.
    Header([u8; 4]),
    Frame,
    Sound,
}

/// Longest header read; the rest of one is skipped.
const HEADER: usize = 56;

/// Takes a file apart as it streams in, a chunk at a time.
pub struct Demux<'a> {
    data: &'a mut [u8],
    part: Part,
    /// Bytes of the part had and wanted.
    got: usize,
    want: usize,
    /// Bytes to pass over before the part, and after it.
    skip: usize,
    after: usize,
    /// The stream whose headers come: its number and kind.
    stream: u8,
    kind: [u8; 4],
    streams: u8,
    /// The first streams of pictures and of sound.
    video: Option<u8>,
    sound: Option<u8>,
    format: Format,
}

impl<'a> Demux<'a> {
    /// Chunks are gathered in `data`: [`FRAME_MAX`] bytes.
    pub fn new(data: &'a mut [u8]) -> Self {
        Demux { data, part: Part::Head, got: 0, want: 8, skip: 0, after: 0, stream: 0, kind: [0; 4], streams: 0, video: None, sound: None, format: Format::default() }
    }

    /// At the start of a file.
    pub fn restart(&mut self) {
        self.expect(Part::Head, 8);
        (self.skip, self.after) = (0, 0);
        self.streams = 0;
        (self.video, self.sound) = (None, None);
        self.format = Format::default();
    }

    pub fn format(&self) -> Format {
        self.format
    }

    /// What the last event was about.
    pub fn data(&self) -> &[u8] {
        self.data
    }

    fn expect(&mut self, part: Part, want: usize) {
        (self.part, self.got, self.want) = (part, 0, want);
    }

    /// Take from the front of `input` up to the next picture or sound.
    pub fn feed(&mut self, input: &mut &[u8]) -> Event {
        loop {
            let skipped = self.skip.min(input.len());
            *input = input.get(skipped..).unwrap_or(&[]);
            self.skip -= skipped;
            let n = (self.want - self.got).min(input.len());
            if let (Some(to), Some(from)) = (self.data.get_mut(self.got..self.got + n), input.get(..n)) {
                to.copy_from_slice(from);
            }
            *input = input.get(n..).unwrap_or(&[]);
            self.got += n;
            if self.skip > 0 || self.got < self.want {
                return Event::More;
            }
            let (part, len) = (self.part, self.want);
            self.expect(Part::Head, 8);
            self.skip = core::mem::take(&mut self.after);
            match part {
                Part::Head => {
                    if let Err(why) = self.head() {
                        return Event::Bad(why);
                    }
                }
                Part::List => {}
                Part::Header(name) => self.header(name, len),
                Part::Frame => return Event::Frame(len),
                Part::Sound => return Event::Sound(len),
            }
        }
    }

    /// A chunk begins: `data` holds its name and size.
    fn head(&mut self) -> Result<(), &'static str> {
        let Some(&[a, b, c, d, s0, s1, s2, s3]) = self.data.first_chunk::<8>() else { return Err("no memory") };
        let (name, size) = ([a, b, c, d], u32::from_le_bytes([s0, s1, s2, s3]) as usize);
        // The headers come first: without them it is no AVI.
        let known = self.streams > 0 || matches!(&name, b"RIFF" | b"LIST" | b"avih" | b"strh" | b"JUNK");
        if !known {
            return Err("not an AVI file");
        }
        let padded = size.saturating_add(size & 1);
        let digit = |b: u8| b.is_ascii_digit().then(|| b - b'0');
        let stream = digit(a).zip(digit(b)).map(|(a, b)| a * 10 + b);
        match &name {
            b"RIFF" | b"LIST" => self.expect(Part::List, 4),
            b"strh" | b"strf" => {
                let want = size.min(HEADER);
                self.expect(Part::Header(name), want);
                self.after = padded - want;
            }
            _ if stream.is_some() && stream == self.video && matches!([c, d], [b'd', b'c' | b'b']) => {
                self.playable()?;
                if size > FRAME_MAX.min(self.data.len()) {
                    // Too large to show: the last one stays.
                    self.expect(Part::Frame, 0);
                    self.after = padded;
                    return Ok(());
                }
                self.expect(Part::Frame, size);
                self.after = size & 1;
            }
            _ if stream.is_some() && stream == self.sound && [c, d] == *b"wb" => {
                if size > self.data.len() {
                    return Err("too much sound at once");
                }
                self.expect(Part::Sound, size);
                self.after = size & 1;
            }
            _ => self.skip = padded,
        }
        Ok(())
    }

    fn playable(&self) -> Result<(), &'static str> {
        let f = self.format;
        if (f.width, f.height) != (WIDTH, HEIGHT) {
            return Err("not made for this screen");
        }
        if f.frame_us < 1_000_000 / (FPS_MAX + 1) {
            return Err("too many pictures a second");
        }
        Ok(())
    }

    fn header(&mut self, name: [u8; 4], len: usize) {
        let data = self.data.get(..len).unwrap_or(&[]);
        let word = |at: usize| data.get(at..at + 4).and_then(|b| b.first_chunk::<4>()).map_or(0, |b| u32::from_le_bytes(*b));
        if &name == b"strh" {
            self.stream = self.streams;
            self.streams = self.streams.saturating_add(1);
            self.kind = word(0).to_le_bytes();
            if &self.kind == b"vids" && self.video.is_none() {
                let (scale, rate) = (u64::from(word(20)), u64::from(word(24)));
                self.format.frame_us = u32::try_from(scale * 1_000_000 / rate.max(1)).unwrap_or(u32::MAX);
            }
            return;
        }
        match &self.kind {
            b"vids" if self.video.is_none() => {
                // BITMAPINFOHEADER; another codec's size stays unknown.
                if word(16).to_le_bytes().eq_ignore_ascii_case(b"MJPG") {
                    (self.format.width, self.format.height) = (word(4), word(8));
                }
                self.video = Some(self.stream);
            }
            b"auds" if self.sound.is_none() => {
                // WAVEFORMATEX: PCM (or "extensible"), stereo, 16-bit.
                let (tag, channels, bits) = (word(0) & 0xffff, word(0) >> 16, word(12) >> 16);
                if matches!(tag, 1 | 0xfffe) && channels == 2 && bits == 16 {
                    self.format.sound_rate = Some(word(4));
                    self.sound = Some(self.stream);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::vec::Vec;

    fn chunk(name: &[u8], data: &[u8]) -> Vec<u8> {
        let mut c = [name, &(data.len() as u32).to_le_bytes(), data].concat();
        if data.len() % 2 == 1 {
            c.push(0);
        }
        c
    }

    fn list(name: &[u8], kind: &[u8], inside: &[Vec<u8>]) -> Vec<u8> {
        chunk(name, &[kind, &inside.concat()].concat())
    }

    fn words(w: &[u32]) -> Vec<u8> {
        w.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    fn file(width: u32, rate: u32) -> Vec<u8> {
        let mjpg = u32::from_le_bytes(*b"MJPG");
        let video = [
            chunk(b"strh", &[b"vidsMJPG".to_vec(), words(&[0, 0, 0, 1, rate, 0, 0, 0, 0, 0, 0, 0])].concat()),
            chunk(b"strf", &words(&[40, width, 600, 1 | 24 << 16, mjpg, 0, 0, 0, 0, 0])),
        ];
        let sound = [
            chunk(b"strh", &[b"auds".to_vec(), words(&[0; 13])].concat()),
            chunk(b"strf", &words(&[1 | 2 << 16, 44_100, 176_400, 4 | 16 << 16])),
        ];
        let headers = list(b"LIST", b"hdrl", &[chunk(b"avih", &[0; 56]), list(b"LIST", b"strl", &video), list(b"LIST", b"strl", &sound)]);
        let movie = list(b"LIST", b"movi", &[chunk(b"01wb", &[1, 2, 3, 4]), chunk(b"00dc", b"odd"), chunk(b"JUNK", &[9; 7]), chunk(b"00dc", b""), chunk(b"00dc", b"last")]);
        list(b"RIFF", b"AVI ", &[headers, chunk(b"JUNK", &[0; 99]), movie, chunk(b"idx1", &[7; 48])])
    }

    /// Feed `file` in pieces of `step` bytes.
    fn events(d: &mut Demux<'_>, file: &[u8], step: usize) -> Vec<(char, Vec<u8>)> {
        let mut out = Vec::new();
        for mut piece in file.chunks(step) {
            loop {
                match d.feed(&mut piece) {
                    Event::More => break,
                    Event::Frame(n) => out.push(('f', d.data()[..n].to_vec())),
                    Event::Sound(n) => out.push(('s', d.data()[..n].to_vec())),
                    Event::Bad(why) => {
                        out.push(('!', why.into()));
                        return out;
                    }
                }
            }
        }
        out
    }

    #[test]
    fn plays_and_repeats() {
        let mut data = [0; 1024];
        let mut d = Demux::new(&mut data);
        let want = [('s', [1, 2, 3, 4].to_vec()), ('f', b"odd".to_vec()), ('f', Vec::new()), ('f', b"last".to_vec())];
        for step in [1, 7, 64, 100_000] {
            assert_eq!(events(&mut d, &file(1024, 25), step), want, "{step} bytes at a time");
            assert_eq!(d.format(), Format { width: 1024, height: 600, frame_us: 40_000, sound_rate: Some(44_100) });
            d.restart();
        }
    }

    #[test]
    fn refuses() {
        let mut data = [0; 1024];
        let mut d = Demux::new(&mut data);
        let mut why = |file: &[u8]| {
            d.restart();
            events(&mut d, file, 512).pop().map(|(_, why)| std::string::String::from_utf8(why).unwrap())
        };
        assert_eq!(why(&file(1920, 25)).as_deref(), Some("not made for this screen"));
        assert_eq!(why(&file(1024, 60)).as_deref(), Some("too many pictures a second"));
        assert_eq!(why(b"\0\0\0\x20ftypisom").as_deref(), Some("not an AVI file"));
        let mut huge = file(1024, 30);
        let at = huge.windows(4).position(|w| w == b"00dc").unwrap();
        huge[at + 4..at + 8].copy_from_slice(&[0xff; 4]);
        assert_eq!(why(&huge).as_deref(), Some(""), "passed over");
    }
}
