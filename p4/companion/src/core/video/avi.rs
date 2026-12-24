/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Writes the AVI file.

use std::io::{Result, Seek, SeekFrom, Write};

use frame_video::{HEIGHT, WIDTH};

pub struct Writer<W> {
    out: W,
    fps: u32,
    sound_rate: Option<u32>,
    frames: u32,
    /// Sound written, in samples of both sides.
    samples: u32,
    /// Bytes written, and where the pictures and sound begin.
    len: u32,
    movie: u32,
}

impl<W: Write + Seek> Writer<W> {
    pub fn new(out: W, fps: u32, sound_rate: Option<u32>) -> Result<Self> {
        let mut w = Writer { out, fps, sound_rate, frames: 0, samples: 0, len: 0, movie: 0 };
        w.headers()?;
        Ok(w)
    }

    /// Bytes written so far.
    pub fn len(&self) -> u64 {
        u64::from(self.len)
    }

    /// The headers, with what has been counted so far.
    fn headers(&mut self) -> Result<()> {
        let words = |w: &[u32]| w.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
        let chunk = |name: &[u8; 4], data: Vec<u8>| [&name[..], &(data.len() as u32).to_le_bytes(), &data].concat();
        let list = |kind: &[u8; 4], inside: Vec<Vec<u8>>| chunk(b"LIST", [&kind[..], &inside.concat()].concat());
        let mut streams = vec![list(b"strl", vec![
            chunk(b"strh", [&b"vidsMJPG"[..], &words(&[0, 0, 0, 1, self.fps, 0, self.frames, 0, u32::MAX, 0, 0, WIDTH | HEIGHT << 16])].concat()),
            chunk(b"strf", [&words(&[40, WIDTH, HEIGHT, 1 | 24 << 16])[..], b"MJPG", &words(&[WIDTH * HEIGHT * 3, 0, 0, 0, 0])].concat()),
        ])];
        if let Some(rate) = self.sound_rate {
            streams.push(list(b"strl", vec![
                chunk(b"strh", [&b"auds"[..], &words(&[0, 0, 0, 0, 1, rate, 0, self.samples, 0, u32::MAX, 4, 0, 0])].concat()),
                chunk(b"strf", words(&[1 | 2 << 16, rate, rate * 4, 4 | 16 << 16])),
            ]));
        }
        let main = words(&[1_000_000 / self.fps, 0, 0, 0, self.frames, 0, streams.len() as u32, 0, WIDTH, HEIGHT, 0, 0, 0, 0]);
        let head = list(b"hdrl", [vec![chunk(b"avih", main)], streams].concat());
        self.movie = 12 + head.len() as u32;
        self.len = self.len.max(self.movie + 12);
        self.out.write_all(&[&b"RIFF"[..], &(self.len - 8).to_le_bytes(), b"AVI ", &head].concat())?;
        self.out.write_all(&[&b"LIST"[..], &(self.len - self.movie - 8).to_le_bytes(), b"movi"].concat())
    }

    fn chunk(&mut self, name: &[u8; 4], data: &[u8]) -> Result<()> {
        self.out.write_all(name)?;
        self.out.write_all(&(data.len() as u32).to_le_bytes())?;
        self.out.write_all(data)?;
        self.out.write_all(&[0][..data.len() % 2])?;
        self.len += 8 + data.len().next_multiple_of(2) as u32;
        Ok(())
    }

    /// The next picture; empty to show the last one again.
    pub fn picture(&mut self, jpeg: &[u8]) -> Result<()> {
        self.frames += 1;
        self.chunk(b"00dc", jpeg)
    }

    /// 16-bit samples, left and right in turn.
    pub fn sound(&mut self, samples: &[i16]) -> Result<()> {
        self.samples += samples.len() as u32 / 2;
        let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        self.chunk(b"01wb", &bytes)
    }

    /// Fill in the headers.
    pub fn finish(mut self) -> Result<()> {
        self.out.seek(SeekFrom::Start(0))?;
        self.headers()?;
        self.out.flush()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use frame_video::{Demux, Event, FRAME_MAX, Format};

    /// What the frame finds in `file`: its format, the pictures, and how
    /// many samples of sound.
    pub fn read(file: &[u8]) -> (Format, Vec<Vec<u8>>, usize) {
        let mut data = vec![0; FRAME_MAX];
        let mut demux = Demux::new(&mut data);
        let (mut input, mut frames, mut samples) = (file, Vec::new(), 0);
        loop {
            match demux.feed(&mut input) {
                Event::More => return (demux.format(), frames, samples),
                Event::Frame(n) => frames.push(demux.data()[..n].to_vec()),
                Event::Sound(n) => samples += n / 4,
                Event::Bad(why) => panic!("{why}"),
            }
        }
    }

    #[test]
    fn the_frame_reads_it() {
        for rate in [None, Some(48_000)] {
            let mut file = std::io::Cursor::new(Vec::new());
            let mut w = Writer::new(&mut file, 25, rate).unwrap();
            if rate.is_some() {
                w.sound(&[1, -1, 2, -2]).unwrap();
            }
            w.picture(b"odd").unwrap();
            w.picture(b"").unwrap();
            w.picture(b"even").unwrap();
            let len = w.len();
            w.finish().unwrap();
            let file = file.into_inner();
            assert_eq!(file.len() as u64, len);
            assert_eq!(u32::from_le_bytes(file[4..8].try_into().unwrap()) as u64, len - 8);
            let (format, frames, samples) = read(&file);
            assert_eq!(format, Format { width: 1024, height: 600, frame_us: 40_000, sound_rate: rate });
            assert_eq!(frames, [&b"odd"[..], b"", b"even"]);
            assert_eq!(samples, if rate.is_some() { 2 } else { 0 });
        }
    }
}
