/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Large cartridges keep executable prefix contiguous for direct JIT reads.
//! Compress remaining pages once at load. Cache misses never touch SD.
use crate::{SaveType, rtc::Rtc};
use alloc::{boxed::Box, vec, vec::Vec};
use core::cell::RefCell;
use lz4_flex::block;
use miniz_oxide::DataFormat;
use miniz_oxide::deflate::core::{CompressorOxide, TDEFLFlush, TDEFLStatus, compress};
use miniz_oxide::inflate::TINFLStatus;
use miniz_oxide::inflate::core::{DecompressorOxide, decompress, inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF};

pub const PREFIX: usize = 1024 * 1024;
// Tiny Woods battles repeatedly cycle through more than 16 distinct
// 64 KiB pages. Smaller pages fit the active data in 1.75 MiB.
pub const PAGE: usize = 32 * 1024;
pub(crate) const SLOTS: usize = 56;
// One byte per ROM page, including the direct prefix. Zero means absent,
// otherwise slot + 1. Generated loads use the same table as the interpreter.
pub(crate) const TABLE: usize = crate::MAX_ROM_SIZE / PAGE;
pub(crate) const CACHE_SIZE: usize = TABLE + PAGE * SLOTS;

/// Packs pages, while a cartridge is loaded.
pub struct Packer {
    scratch: Vec<u8>,
    deflate: Option<Box<CompressorOxide>>,
}

impl Packer {
    /// `dense`: pages take a quarter less memory than with LZ4, and longer to unpack. Red Rescue
    /// Team takes 16.5 MB with LZ4, and does not fit.
    pub fn new(dense: bool) -> Self {
        let deflate = dense.then(|| {
            let mut state = Box::<CompressorOxide>::default();
            // Level 3 gains 2 % for a quarter more time.
            state.set_format_and_level(DataFormat::Raw, 2);
            state
        });
        Self { scratch: vec![0; block::get_maximum_output_size(PAGE)], deflate }
    }

    fn pack(&mut self, page: &[u8]) -> Option<&[u8]> {
        let size = match &mut self.deflate {
            Some(state) => {
                state.reset();
                let (status, _, size) = compress(state, page, &mut self.scratch, TDEFLFlush::Finish);
                (status == TDEFLStatus::Done).then_some(size)?
            }
            None => block::compress_into(page, &mut self.scratch).ok()?,
        };
        self.scratch.get(..size)
    }
}

pub struct Tail {
    pages: Vec<Vec<u8>>,
    cache: RefCell<Cache>,
    pub(crate) len: usize,
    pub(crate) rtc: bool,
    kind: SaveType,
}

struct Cache {
    #[cfg(test)]
    misses: usize,
    tags: [u16; SLOTS],
    next: usize,
    bytes: Vec<u8>,
    /// For pages of a dense [`Packer`].
    inflate: Option<Box<DecompressorOxide>>,
}

impl Tail {
    pub fn new(prefix: &[u8], packer: &Packer) -> Option<Self> {
        if prefix.len() != PREFIX {
            return None;
        }
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(CACHE_SIZE).ok()?;
        bytes.resize(CACHE_SIZE, 0);
        Some(Self {
            pages: Vec::new(),
            cache: RefCell::new(Cache {
                #[cfg(test)]
                misses: 0,
                tags: [u16::MAX; SLOTS],
                next: 0,
                bytes,
                inflate: packer.deflate.is_some().then(Box::default),
            }),
            len: 0,
            rtc: Rtc::detect(prefix),
            kind: SaveType::detect(prefix),
        })
    }

    pub fn rom_size(&self) -> usize {
        PREFIX + self.len
    }

    pub fn save_type(&self) -> SaveType {
        self.kind
    }

    /// Input includes last 16 bytes of preceding page for split SDK markers.
    pub fn push(&mut self, input: &[u8], packer: &mut Packer) -> Option<()> {
        let page = input.get(16..)?;
        if page.is_empty()
            || page.len() > PAGE
            || !self.len.is_multiple_of(PAGE)
            || PREFIX + self.len + page.len() > crate::MAX_ROM_SIZE
        {
            return None;
        }
        self.rtc |= Rtc::detect(input);
        let kind = SaveType::detect(input);
        let priority = |k| match k {
            SaveType::Flash128 => 4,
            SaveType::Flash64 => 3,
            SaveType::Sram => 2,
            SaveType::EepromAuto => 1,
            _ => 0,
        };
        if priority(kind) > priority(self.kind) {
            self.kind = kind;
        }
        let packed = packer.pack(page)?;
        let mut data = Vec::new();
        data.try_reserve_exact(packed.len()).ok()?;
        data.extend_from_slice(packed);
        self.pages.try_reserve(1).ok()?;
        self.pages.push(data);
        self.len += page.len();
        Some(())
    }

    #[cfg(feature = "jit")]
    pub(crate) fn cache_ptr(&mut self) -> *mut u8 {
        let ptr = self.cache.get_mut().bytes.as_mut_ptr();
        if ptr.cast::<u32>().is_aligned() {
            ptr
        } else {
            core::ptr::null_mut()
        }
    }

    #[cfg(test)]
    pub(crate) fn misses(&self) -> usize {
        self.cache.borrow().misses
    }

    pub(crate) fn word(&self, offset: usize) -> Option<u32> {
        let offset = offset & !3;
        if offset + 4 > self.rom_size() {
            return None;
        }
        let index = offset / PAGE;
        let mut cache = self.cache.borrow_mut();
        let Cache {
            tags,
            bytes,
            next,
            inflate,
            #[cfg(test)]
            misses,
        } = &mut *cache;
        let (table, data) = bytes.split_at_mut(TABLE);
        let slot = if let Some(slot) = table.get(index)?.checked_sub(1) {
            usize::from(slot)
        } else if let Some(slot) = tags.iter().position(|&tag| usize::from(tag) == index) {
            // A cached partial page stays invisible to generated loads.
            slot
        } else {
            #[cfg(test)]
            {
                *misses += 1;
            }
            let slot = *next;
            if let Some(old) = table.get_mut(usize::from(tags[slot])) {
                *old = 0;
            }
            let page = data.get_mut(slot * PAGE..(slot + 1) * PAGE)?;
            let source = self.pages.get(index.checked_sub(PREFIX / PAGE)?)?;
            // Partial last page must keep bounds checks in the decoder.
            tags[slot] = u16::MAX;
            let size = match inflate {
                Some(state) => {
                    state.init();
                    let flags = TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF;
                    let (status, _, size) = decompress(state, source, page, 0, flags);
                    (status == TINFLStatus::Done).then_some(size)?
                }
                None => block::decompress_into(source, page).ok()?,
            };
            if size == PAGE {
                *table.get_mut(index)? = (slot + 1) as u8;
            }
            tags[slot] = index as u16;
            *next = (slot + 1) % SLOTS;
            slot
        };
        let start = slot * PAGE + offset % PAGE;
        Some(u32::from_le_bytes(*data.get(start..)?.first_chunk()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_markers_and_cache_eviction() {
        for dense in [false, true] {
            check(dense);
        }
    }

    fn check(dense: bool) {
        let mut rom = vec![0; PREFIX + (SLOTS + 1) * PAGE];
        rom[PREFIX - 4..PREFIX + 5].copy_from_slice(b"FLASH1M_V");
        rom[PREFIX + PAGE - 4..PREFIX + PAGE + 4].copy_from_slice(b"SIIRTC_V");
        let mut packer = Packer::new(dense);
        let mut tail = Tail::new(&rom[..PREFIX], &packer).unwrap();
        for pos in (PREFIX..rom.len()).step_by(PAGE) {
            rom[pos + 16..pos + 20].copy_from_slice(&(pos as u32).to_le_bytes());
            tail.push(&rom[pos - 16..pos + PAGE], &mut packer).unwrap();
        }
        assert_eq!(tail.save_type(), SaveType::Flash128);
        assert!(tail.rtc);
        for index in (0..=SLOTS).chain([1, 0]) {
            let pos = PREFIX + index * PAGE;
            assert_eq!(tail.word(pos + 16), Some(pos as u32));
        }
        assert_eq!(tail.word(rom.len()), None);
    }
}
