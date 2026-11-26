/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Facts about a photo read from its file, before decoding: the EXIF
//! orientation cameras write instead of turning the pixels.

#![no_std]

/// How to turn the stored pixels to show the photo upright.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Orientation {
    /// Quarter turns clockwise.
    pub turns_cw: u8,
    /// Mirror left-right after turning.
    pub mirror: bool,
}

impl Orientation {
    /// From the EXIF tag value (1-8; anything else is upright).
    pub fn from_exif(value: u16) -> Self {
        let (turns_cw, mirror) = match value {
            2 => (0, true),
            3 => (2, false),
            4 => (2, true),
            5 => (1, true),
            6 => (1, false),
            7 => (3, true),
            8 => (3, false),
            _ => (0, false),
        };
        Orientation { turns_cw, mirror }
    }

    /// Width and height swap.
    pub fn sideways(&self) -> bool {
        self.turns_cw % 2 == 1
    }
}

/// The orientation in a JPEG's EXIF block (APP1), or upright.
pub fn jpeg_orientation(jpeg: &[u8]) -> Orientation {
    exif_orientation(jpeg).map(Orientation::from_exif).unwrap_or_default()
}

fn exif_orientation(jpeg: &[u8]) -> Option<u16> {
    if jpeg.get(..2)? != [0xFF, 0xD8] {
        return None;
    }
    let mut at = 2;
    // Walk the markers before the image data.
    loop {
        let [ff, marker, hi, lo] = *jpeg.get(at..at + 4)? else { return None };
        if ff != 0xFF || marker == 0xDA {
            return None;
        }
        let len = usize::from(u16::from_be_bytes([hi, lo]));
        let body = jpeg.get(at + 4..at + 2 + len)?;
        if marker == 0xE1 && body.starts_with(b"Exif\0\0") {
            return tiff_orientation(body.get(6..)?);
        }
        at += 2 + len;
    }
}

fn tiff_orientation(tiff: &[u8]) -> Option<u16> {
    let big = match tiff.get(..2)? {
        b"MM" => true,
        b"II" => false,
        _ => return None,
    };
    let u16_at = |i: usize| tiff.get(i..i + 2).map(|b| if big { u16::from_be_bytes([b[0], b[1]]) } else { u16::from_le_bytes([b[0], b[1]]) });
    let u32_at = |i: usize| {
        tiff.get(i..i + 4).map(|b| {
            let b = [b[0], b[1], b[2], b[3]];
            if big { u32::from_be_bytes(b) } else { u32::from_le_bytes(b) }
        })
    };
    let ifd = u32_at(4)? as usize;
    let count = usize::from(u16_at(ifd)?);
    (0..count).find_map(|i| {
        let entry = ifd + 2 + i * 12;
        (u16_at(entry)? == 0x0112).then(|| u16_at(entry + 8)).flatten()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    extern crate std;
    use std::vec::Vec;

    fn jpeg_with(orientation: u16, big: bool) -> Vec<u8> {
        let w16 = |v: u16| if big { v.to_be_bytes() } else { v.to_le_bytes() };
        let w32 = |v: u32| if big { v.to_be_bytes() } else { v.to_le_bytes() };
        let mut tiff = Vec::new();
        tiff.extend_from_slice(if big { b"MM" } else { b"II" });
        tiff.extend_from_slice(&w16(42));
        tiff.extend_from_slice(&w32(8));
        tiff.extend_from_slice(&w16(2)); // two entries
        for (tag, value) in [(0x010F, 7u16), (0x0112, orientation)] {
            tiff.extend_from_slice(&w16(tag));
            tiff.extend_from_slice(&w16(3)); // SHORT
            tiff.extend_from_slice(&w32(1));
            tiff.extend_from_slice(&w16(value));
            tiff.extend_from_slice(&[0, 0]);
        }
        let mut app1 = b"Exif\0\0".to_vec();
        app1.extend_from_slice(&tiff);
        let mut out = std::vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 0, 0]; // an APP0 first
        out.extend_from_slice(&[0xFF, 0xE1]);
        out.extend_from_slice(&((app1.len() + 2) as u16).to_be_bytes());
        out.extend_from_slice(&app1);
        out.extend_from_slice(&[0xFF, 0xDA, 0, 2]);
        out
    }

    #[test]
    fn reads_both_byte_orders() {
        assert_eq!(jpeg_orientation(&jpeg_with(6, true)), Orientation { turns_cw: 1, mirror: false });
        assert_eq!(jpeg_orientation(&jpeg_with(8, false)), Orientation { turns_cw: 3, mirror: false });
        assert_eq!(jpeg_orientation(&jpeg_with(2, false)), Orientation { turns_cw: 0, mirror: true });
        assert!(jpeg_orientation(&jpeg_with(6, false)).sideways());
    }

    #[test]
    fn upright_without_exif_or_on_junk() {
        assert_eq!(jpeg_orientation(&[0xFF, 0xD8, 0xFF, 0xDA, 0, 2]), Orientation::default());
        assert_eq!(jpeg_orientation(b"not a jpeg"), Orientation::default());
        let mut cut = jpeg_with(6, true);
        cut.truncate(20);
        assert_eq!(jpeg_orientation(&cut), Orientation::default());
    }
}
