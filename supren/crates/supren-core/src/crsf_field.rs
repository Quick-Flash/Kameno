/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Streaming projection of CRSF parameters. Wire strings can span all 256
//! chunks; only display text and one requested selection label are retained.

use crate::crsf::{self, Field, FieldKind};

const TEXT: u8 = 24;
#[derive(Clone, Copy)]
pub struct FieldData {
    bytes: [u8; 128],
    len: u8,
    pub target: u8,
    pub previous: Option<u8>,
    pub next: Option<u8>,
    pub value: u8,
    pub clipped: bool,
}

impl Default for FieldData {
    fn default() -> Self {
        Self::new()
    }
}
impl FieldData {
    pub const fn new() -> Self {
        Self {
            bytes: [0; 128],
            len: 0,
            target: 0,
            previous: None,
            next: None,
            value: 0,
            clipped: false,
        }
    }
    pub fn field(&self) -> Option<Field<'_>> {
        let mut field = crsf::parse_field(self.bytes.get(..usize::from(self.len))?)?;
        if let FieldKind::Select { options, unit, .. } = field.kind {
            field.kind = FieldKind::Selection {
                label: options,
                value: self.target,
                previous: self.previous,
                next: self.next,
                unit,
            };
        }
        Some(field)
    }
    fn push(&mut self, byte: u8) {
        if let Some(dst) = self.bytes.get_mut(usize::from(self.len)) {
            *dst = byte;
            self.len += 1;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Parent,
    Type,
    Name,
    Options,
    Numbers,
    Unit,
    Text,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamError {
    Sequence,
    Malformed,
    TooManyChunks,
}

pub struct FieldStream {
    pub data: FieldData,
    stage: Stage,
    kind: u8,
    number: u8,
    numbers: u8,
    text_len: u8,
    text_limit: u8,
    option: u16,
    nonempty: bool,
    expected: Option<u8>,
    chunk: u8,
}

impl Default for FieldStream {
    fn default() -> Self {
        Self::new(0)
    }
}
impl FieldStream {
    pub const fn new(target: u8) -> Self {
        let mut data = FieldData::new();
        data.target = target;
        Self {
            data,
            stage: Stage::Parent,
            kind: 0,
            number: 0,
            numbers: 0,
            text_len: 0,
            text_limit: TEXT,
            option: 0,
            nonempty: false,
            expected: None,
            chunk: 0,
        }
    }
    pub fn next_chunk(&self) -> u8 {
        self.chunk
    }

    /// Ok(false) needs the next chunk, Ok(true) is complete, Err restarts at
    /// chunk zero. Caller matches field and origin before passing a response.
    pub fn push(&mut self, remaining: u8, bytes: &[u8]) -> Result<bool, StreamError> {
        if self.expected.is_some_and(|expected| expected != remaining) {
            return Err(StreamError::Sequence);
        }
        for &byte in bytes {
            self.byte(byte);
        }
        if remaining == 0 {
            if self.stage != Stage::Done || self.data.field().is_none() {
                return Err(StreamError::Malformed);
            }
            return Ok(true);
        }
        self.expected = Some(remaining - 1);
        self.chunk = self
            .chunk
            .checked_add(1)
            .ok_or(StreamError::TooManyChunks)?;
        Ok(false)
    }

    fn text_byte(&mut self, byte: u8) {
        if self.text_len < self.text_limit {
            self.data.push(byte);
            self.text_len += 1;
        } else {
            self.data.clipped = true;
            // Mark clipping explicitly, including a very long option label.
            let end = usize::from(self.data.len);
            if let Some(tail) = self.data.bytes.get_mut(end.saturating_sub(3)..end) {
                tail.fill(b'.');
            }
        }
    }
    fn end_text(&mut self) {
        self.data.push(0);
        self.text_len = 0;
    }
    fn option_end(&mut self) {
        if self.nonempty {
            if self.option < u16::from(self.data.target) {
                self.data.previous = Some(self.option as u8);
            } else if self.option > u16::from(self.data.target)
                && self.option <= 255
                && self.data.next.is_none()
            {
                self.data.next = Some(self.option as u8);
            }
        }
        self.nonempty = false;
    }
    fn byte(&mut self, byte: u8) {
        match self.stage {
            Stage::Parent => {
                self.data.push(byte);
                self.stage = Stage::Type;
            }
            Stage::Type => {
                self.kind = byte & 0x7f;
                self.data.push(byte);
                self.stage = Stage::Name;
            }
            Stage::Name if byte != 0 => self.text_byte(byte),
            Stage::Name => {
                self.end_text();
                self.numbers = match self.kind {
                    0..=3 => 4 * (self.kind / 2 + 1),
                    8 => 21,
                    13 => 2,
                    _ => 0,
                };
                self.stage = match self.kind {
                    0..=3 | 8 | 13 => Stage::Numbers,
                    9 => Stage::Options,
                    10 | 12 => {
                        self.text_limit = 48;
                        Stage::Text
                    }
                    _ => Stage::Done,
                };
            }
            Stage::Options if byte == 0 => {
                self.option_end();
                self.end_text();
                self.numbers = 4;
                self.stage = Stage::Numbers;
            }
            Stage::Options if byte == b';' => {
                self.option_end();
                self.option = self.option.saturating_add(1);
            }
            Stage::Options => {
                self.nonempty = true;
                if self.option == u16::from(self.data.target) {
                    self.text_byte(byte);
                }
            }
            Stage::Numbers => {
                if self.kind == 9 && self.number == 0 {
                    self.data.value = byte;
                }
                self.data.push(byte);
                self.number += 1;
                if self.number == self.numbers {
                    self.text_limit = if self.kind == 13 { 48 } else { TEXT };
                    self.stage = if self.kind == 13 {
                        Stage::Text
                    } else {
                        Stage::Unit
                    };
                }
            }
            Stage::Unit | Stage::Text if byte != 0 => self.text_byte(byte),
            Stage::Unit | Stage::Text => {
                self.end_text();
                self.stage = Stage::Done;
            }
            Stage::Done => {}
        }
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::vec::Vec;

    #[test]
    fn all_256_wire_chunks_are_consumed_without_wrapping_the_request_index() {
        let mut wire = std::vec![b'x'; 56 * 256];
        wire[..7].copy_from_slice(b"\0\x0cInfo\0");
        *wire.last_mut().unwrap() = 0;
        let mut stream = FieldStream::new(0);
        for (index, chunk) in wire.chunks(56).enumerate() {
            assert_eq!(stream.next_chunk(), index as u8);
            assert_eq!(stream.push((255 - index) as u8, chunk), Ok(index == 255));
        }
        let FieldKind::Info { value } = stream.data.field().unwrap().kind else {
            panic!()
        };
        assert_eq!(value.len(), 48);
        assert!(value.ends_with(b"..."));
    }

    #[test]
    fn many_chunks_and_long_options_use_constant_memory() {
        let mut wire = Vec::from(&b"\0\x09Rate\0"[..]);
        for option in 0..200u8 {
            if option != 0 {
                wire.push(b';');
            }
            wire.extend(core::iter::repeat_n(b'A' + option % 26, 40));
        }
        wire.extend_from_slice(&[0, 150, 0, 199, 0, b'H', b'z', 0]);
        let count = wire.len().div_ceil(56);
        let mut stream = FieldStream::new(150);
        for (i, bytes) in wire.chunks(56).enumerate() {
            assert_eq!(stream.next_chunk(), i as u8);
            assert_eq!(
                stream.push((count - i - 1) as u8, bytes),
                Ok(i == count - 1)
            );
        }
        assert_eq!(stream.data.value, 150);
        assert_eq!(stream.data.previous, Some(149));
        assert_eq!(stream.data.next, Some(151));
        assert!(stream.data.clipped);
        assert!(core::mem::size_of::<FieldStream>() < 200);
        let FieldKind::Selection { label, unit, .. } = stream.data.field().unwrap().kind else {
            panic!()
        };
        assert_eq!(label.len(), 24);
        assert!(label.ends_with(b"..."));
        assert_eq!(unit, b"Hz");
    }

    #[test]
    fn skipped_chunks_and_truncated_fields_fail_instead_of_looping() {
        let mut stream = FieldStream::new(0);
        assert_eq!(stream.push(2, b"\0\x0cInfo\0hello"), Ok(false));
        assert_eq!(stream.push(0, b"world\0"), Err(StreamError::Sequence));
        assert_eq!(
            FieldStream::new(0).push(0, b"\0\x09Bad\0options"),
            Err(StreamError::Malformed)
        );
    }
}
