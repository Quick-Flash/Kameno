/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Cartridges: the `.p8` text format and the `.p8.png` image format, with
//! both code compression schemes PICO-8 has used.
//!
//! The formats follow the PICO-8 manual's description of the cartridge
//! layout and the published notes on its compressed code formats.

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

/// Bytes of cartridge data below the code: sprites, map, flags, music, sfx.
pub const ROM_SIZE: usize = 0x4300;
/// The whole cartridge image stored in a `.p8.png` (data and code).
const IMAGE_SIZE: usize = 0x8000;
/// Largest decompressed program PICO-8 accepts.
const MAX_CODE: usize = 0x10000;

const GFX: usize = 0x0000;
const MAP: usize = 0x2000;
const FLAGS: usize = 0x3000;
const MUSIC: usize = 0x3100;
const SFX: usize = 0x3200;

/// A loaded cartridge.
pub struct Cart {
    /// Cartridge data as it appears at the start of PICO-8 memory:
    /// [`ROM_SIZE`] bytes, on the heap, as stacks here are short.
    pub rom: Box<[u8]>,
    /// Lua source, in P8SCII.
    pub code: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CartError {
    NotPng,
    ImageTooSmall,
    BadCompression,
    CodeTooLarge,
    NotText,
}

impl Cart {
    /// A cart with no data or code.
    pub fn empty() -> Self {
        Cart { rom: vec![0; ROM_SIZE].into(), code: Vec::new() }
    }

    /// Load a cartridge from either file format, detected by content.
    pub fn load(bytes: &[u8]) -> Result<Self, CartError> {
        if bytes.starts_with(b"\x89PNG") {
            Self::from_png(bytes)
        } else {
            Self::from_p8(core::str::from_utf8(bytes).map_err(|_| CartError::NotText)?)
        }
    }

    /// The `.p8` text format: `__lua__`, `__gfx__`, `__gff__`, `__map__`,
    /// `__sfx__` and `__music__` sections.
    pub fn from_p8(text: &str) -> Result<Self, CartError> {
        let mut cart = Cart { rom: vec![0; ROM_SIZE].into(), code: Vec::new() };
        let mut section = "";
        let mut row = 0usize;
        for line in text.lines() {
            let line = line.trim_end_matches('\r');
            if line.starts_with("__") && line.ends_with("__") && line.len() > 4 {
                section = line;
                row = 0;
                continue;
            }
            match section {
                "__lua__" => {
                    cart.code.extend(line.chars().map(p8scii));
                    cart.code.push(b'\n');
                }
                // 128 hex digits per row, one pixel each, low nibble first.
                "__gfx__" => {
                    for (i, pair) in hex_digits(line).as_chunks::<2>().0.iter().enumerate() {
                        if let Some(byte) = cart.rom.get_mut(GFX + row * 64 + i) {
                            *byte = pair[0] | pair[1] << 4;
                        }
                    }
                    row += 1;
                }
                "__gff__" => {
                    write_hex_bytes(&mut cart.rom, FLAGS + row * 128, line);
                    row += 1;
                }
                "__map__" => {
                    write_hex_bytes(&mut cart.rom, MAP + row * 128, line);
                    row += 1;
                }
                "__sfx__" => {
                    parse_sfx_row(&mut cart.rom, row, line);
                    row += 1;
                }
                "__music__" => {
                    parse_music_row(&mut cart.rom, row, line);
                    row += 1;
                }
                _ => {}
            }
        }
        Ok(cart)
    }

    /// The `.p8.png` format: each pixel carries one byte in the low two
    /// bits of its A, R, G and B channels.
    pub fn from_png(bytes: &[u8]) -> Result<Self, CartError> {
        use zune_core::bytestream::ZCursor;
        use zune_core::colorspace::ColorSpace;
        use zune_core::options::DecoderOptions;

        let options = DecoderOptions::default().png_set_strip_to_8bit(true).set_max_width(1024).set_max_height(1024);
        let mut decoder = zune_png::PngDecoder::new_with_options(ZCursor::new(bytes), options);
        decoder.decode_headers().map_err(|_| CartError::NotPng)?;
        let colorspace = decoder.colorspace().ok_or(CartError::NotPng)?;
        let pixels = decoder.decode_raw().map_err(|_| CartError::NotPng)?;
        if colorspace != ColorSpace::RGBA {
            return Err(CartError::NotPng);
        }
        let image: Vec<u8> = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .take(IMAGE_SIZE)
            .map(|&[r, g, b, a]| (a & 3) << 6 | (r & 3) << 4 | (g & 3) << 2 | (b & 3))
            .collect();
        if image.len() < IMAGE_SIZE {
            return Err(CartError::ImageTooSmall);
        }
        let rom = image[..ROM_SIZE].into();
        let code = decompress_code(&image[ROM_SIZE..])?;
        Ok(Cart { rom, code })
    }
}

/// A `.p8` text character as P8SCII: ASCII stays, PICO-8's lower-case
/// display letters are stored upper-case in the text format's Unicode
/// mapping only for glyphs, which are not supported here.
fn p8scii(c: char) -> u8 {
    if c.is_ascii() { c as u8 } else { b'?' }
}

fn hex_digits(line: &str) -> Vec<u8> {
    line.bytes().filter_map(|c| (c as char).to_digit(16).map(|d| d as u8)).collect()
}

fn write_hex_bytes(rom: &mut [u8], start: usize, line: &str) {
    for (i, pair) in hex_digits(line).as_chunks::<2>().0.iter().enumerate() {
        if let Some(byte) = rom.get_mut(start + i) {
            *byte = pair[0] << 4 | pair[1];
        }
    }
}

/// One `.p8` sfx row: editor mode, speed, loop start, loop end, then 32
/// notes of five hex digits (pitch: 2, waveform, volume, effect). In memory
/// each note is 16 bits: pitch 0-5, waveform 6-8, volume 9-11, effect
/// 12-14, custom instrument 15.
fn parse_sfx_row(rom: &mut [u8], index: usize, line: &str) {
    let digits = hex_digits(line);
    let base = SFX + index * 68;
    let byte = |i: usize| digits.get(i).copied().unwrap_or(0) << 4 | digits.get(i + 1).copied().unwrap_or(0);
    for note in 0..32 {
        let d = |k: usize| u16::from(digits.get(8 + note * 5 + k).copied().unwrap_or(0));
        let pitch = d(0) << 4 | d(1);
        let waveform = d(2);
        let value = (pitch & 63) | (waveform & 7) << 6 | (d(3) & 7) << 9 | (d(4) & 7) << 12 | (waveform >> 3) << 15;
        if let Some(slot) = rom.get_mut(base + note * 2..base + note * 2 + 2) {
            slot.copy_from_slice(&value.to_le_bytes());
        }
    }
    for (offset, value) in [(64, byte(0)), (65, byte(2)), (66, byte(4)), (67, byte(6))] {
        if let Some(slot) = rom.get_mut(base + offset) {
            *slot = value;
        }
    }
}

/// One `.p8` music row: flags, then four channel bytes. The flag bits
/// (begin loop, end loop, stop) go into bit 7 of channels 0, 1 and 2.
fn parse_music_row(rom: &mut [u8], index: usize, line: &str) {
    let mut fields = line.split_whitespace();
    let flags = fields.next().and_then(|f| u8::from_str_radix(f, 16).ok()).unwrap_or(0);
    let channels = fields.next().unwrap_or("");
    let digits = hex_digits(channels);
    for channel in 0..4 {
        let value = digits.get(channel * 2).copied().unwrap_or(0) << 4 | digits.get(channel * 2 + 1).copied().unwrap_or(0);
        let flag = if channel < 3 { (flags >> channel & 1) << 7 } else { 0 };
        if let Some(slot) = rom.get_mut(MUSIC + index * 4 + channel) {
            *slot = value | flag;
        }
    }
}

/// The code region of a `.p8.png`: plain text, the old `:c:` compression,
/// or the newer `pxa` compression.
pub fn decompress_code(data: &[u8]) -> Result<Vec<u8>, CartError> {
    let bytes = if data.starts_with(b":c:\0") {
        decompress_old(data)?
    } else if data.starts_with(b"\0pxa") {
        decompress_pxa(data)?
    } else {
        data.iter().copied().take_while(|&b| b != 0).collect()
    };
    Ok(bytes)
}

/// `:c:\0`, decompressed length (2 bytes, big-endian), two zero bytes, then
/// tokens: 0 plus a literal byte, 1-59 an entry of a fixed character table,
/// or a back reference over two bytes.
fn decompress_old(data: &[u8]) -> Result<Vec<u8>, CartError> {
    const TABLE: &[u8] = b"\n 0123456789abcdefghijklmnopqrstuvwxyz!#%(){}[]<>+=/*:;.,~_";
    let length = usize::from(u16::from_be_bytes([*data.get(4).ok_or(CartError::BadCompression)?, data[5]]));
    if length > MAX_CODE {
        return Err(CartError::CodeTooLarge);
    }
    let mut out = Vec::with_capacity(length);
    let mut input = data.get(8..).unwrap_or_default().iter().copied();
    while out.len() < length {
        let Some(token) = input.next() else { break };
        match token {
            0 => out.push(input.next().ok_or(CartError::BadCompression)?),
            1..=0x3b => out.push(TABLE[usize::from(token - 1)]),
            _ => {
                let next = input.next().ok_or(CartError::BadCompression)?;
                let offset = usize::from(token - 0x3c) * 16 + usize::from(next & 0xf);
                let count = usize::from(next >> 4) + 2;
                copy_back(&mut out, offset, count)?;
            }
        }
    }
    Ok(out)
}

/// `\0pxa`, decompressed length and compressed length (2 bytes each,
/// big-endian), then a least-significant-bit-first stream of literals coded
/// through a move-to-front table and back references.
fn decompress_pxa(data: &[u8]) -> Result<Vec<u8>, CartError> {
    let length = usize::from(u16::from_be_bytes([*data.get(4).ok_or(CartError::BadCompression)?, data[5]]));
    if length > MAX_CODE {
        return Err(CartError::CodeTooLarge);
    }
    let mut bits = BitReader { data: data.get(8..).unwrap_or_default(), position: 0 };
    let mut table: [u8; 256] = core::array::from_fn(|i| i as u8);
    let mut out = Vec::with_capacity(length);
    while out.len() < length {
        if bits.bit()? {
            let mut unary = 0;
            while bits.bit()? {
                unary += 1;
                if unary > 16 {
                    return Err(CartError::BadCompression);
                }
            }
            let index = bits.read(4 + unary)? as usize + (((1usize << unary) - 1) << 4);
            let byte = *table.get(index).ok_or(CartError::BadCompression)?;
            table.copy_within(0..index, 1);
            table[0] = byte;
            out.push(byte);
        } else {
            let offset_bits = if bits.bit()? { if bits.bit()? { 5 } else { 10 } } else { 15 };
            let offset = bits.read(offset_bits)? as usize + 1;
            if offset_bits == 10 && offset == 1 {
                // A run of raw bytes, ended by zero.
                loop {
                    let byte = bits.read(8)? as u8;
                    if byte == 0 {
                        break;
                    }
                    out.push(byte);
                }
            } else {
                let mut count = 3;
                loop {
                    let part = bits.read(3)? as usize;
                    count += part;
                    if part != 7 {
                        break;
                    }
                }
                copy_back(&mut out, offset, count)?;
            }
        }
        if out.len() > MAX_CODE {
            return Err(CartError::CodeTooLarge);
        }
    }
    out.truncate(length);
    Ok(out)
}

/// Append `count` bytes copied from `offset` bytes back; overlapping copies
/// repeat the pattern.
fn copy_back(out: &mut Vec<u8>, offset: usize, count: usize) -> Result<(), CartError> {
    let start = out.len().checked_sub(offset).filter(|_| offset > 0).ok_or(CartError::BadCompression)?;
    for i in 0..count {
        let byte = out[start + i];
        out.push(byte);
    }
    Ok(())
}

struct BitReader<'a> {
    data: &'a [u8],
    position: usize,
}

impl BitReader<'_> {
    fn bit(&mut self) -> Result<bool, CartError> {
        let byte = self.data.get(self.position / 8).ok_or(CartError::BadCompression)?;
        let bit = byte >> (self.position % 8) & 1 != 0;
        self.position += 1;
        Ok(bit)
    }

    /// `count` bits, least significant first.
    fn read(&mut self, count: u32) -> Result<u32, CartError> {
        let mut value = 0;
        for i in 0..count {
            value |= u32::from(self.bit()?) << i;
        }
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_compression_literals_and_back_references() {
        // "ab" via the table, then copy 2 bytes from 2 back: "abab".
        let mut data = alloc::vec![b':', b'c', b':', 0, 0, 4, 0, 0];
        data.extend_from_slice(&[13, 14, 0x3c, 0x02]);
        assert_eq!(decompress_old(&data).unwrap(), b"abab");
    }

    #[test]
    fn p8_text_sections() {
        let cart = Cart::from_p8("pico-8 cartridge\nversion 16\n__lua__\nprint(1)\n__gfx__\n0123\n__gff__\n0a\n").unwrap();
        assert_eq!(cart.code, b"print(1)\n");
        assert_eq!(cart.rom[0], 0x10);
        assert_eq!(cart.rom[1], 0x32);
        assert_eq!(cart.rom[FLAGS], 0x0a);
    }
}
