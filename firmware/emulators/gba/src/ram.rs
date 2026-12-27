/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Power-of-two RAM blocks that mirror across their address range, stored as
//! little-endian words so that word accesses are single aligned loads.

use alloc::{boxed::Box, vec};
use core::ops::Range;

/// Storage for a block of `WORDS` words: owned on the heap by default, or
/// lent by the host (for example from faster internal memory).
pub trait Words<const WORDS: usize>: AsRef<[u32; WORDS]> + AsMut<[u32; WORDS]> {}

impl<const WORDS: usize, S: AsRef<[u32; WORDS]> + AsMut<[u32; WORDS]>> Words<WORDS> for S {}

/// `WORDS` 32-bit words of memory. Every address is masked to the block, so
/// accesses need no bounds checks.
pub(crate) struct Ram<const WORDS: usize, S: Words<WORDS> = Box<[u32; WORDS]>>(S);

/// Zeroed words on the heap.
pub(crate) fn zeroed_words<const WORDS: usize>() -> Box<[u32; WORDS]> {
    let words = vec![0; WORDS].into_boxed_slice();
    // A boxed slice of length WORDS always converts to a boxed array.
    words.try_into().unwrap_or_else(|_| unreachable!())
}

impl<const WORDS: usize> Ram<WORDS> {
    pub(crate) fn new() -> Self {
        Self(zeroed_words())
    }
}

impl<const WORDS: usize, S: Words<WORDS>> Ram<WORDS, S> {
    const MASK: u32 = {
        assert!(WORDS.is_power_of_two());
        (WORDS * 4 - 1) as u32
    };

    /// Use `storage`, cleared.
    pub(crate) fn with_storage(mut storage: S) -> Self {
        storage.as_mut().fill(0);
        Self(storage)
    }

    #[inline(always)]
    fn index(addr: u32) -> usize {
        ((addr & Self::MASK) >> 2) as usize
    }

    #[inline(always)]
    pub(crate) fn read_8(&self, addr: u32) -> u8 {
        (self.0.as_ref()[Self::index(addr)] >> ((addr & 3) * 8)) as u8
    }

    #[inline(always)]
    pub(crate) fn read_16(&self, addr: u32) -> u16 {
        (self.0.as_ref()[Self::index(addr)] >> ((addr & 2) * 8)) as u16
    }

    #[inline(always)]
    pub(crate) fn read_32(&self, addr: u32) -> u32 {
        self.0.as_ref()[Self::index(addr)]
    }

    #[inline(always)]
    pub(crate) fn write_8(&mut self, addr: u32, value: u8) {
        let shift = (addr & 3) * 8;
        let word = &mut self.0.as_mut()[Self::index(addr)];
        *word = (*word & !(0xff << shift)) | (u32::from(value) << shift);
    }

    #[inline(always)]
    pub(crate) fn write_16(&mut self, addr: u32, value: u16) {
        let shift = (addr & 2) * 8;
        let word = &mut self.0.as_mut()[Self::index(addr)];
        *word = (*word & !(0xffff << shift)) | (u32::from(value) << shift);
    }

    #[inline(always)]
    pub(crate) fn write_32(&mut self, addr: u32, value: u32) {
        self.0.as_mut()[Self::index(addr)] = value;
    }

    /// The storage, for translated code that accesses it directly.
    #[cfg(feature = "jit")]
    pub(crate) fn as_mut_ptr(&mut self) -> *mut u8 {
        self.0.as_mut().as_mut_ptr().cast()
    }

    /// Fill `bytes` bytes (short of the mirror) from `addr` with `value`'s
    /// halfwords, as that many writes of it would. Both are even.
    pub(crate) fn fill(&mut self, mut addr: u32, mut bytes: u32, value: u32) {
        if addr & 2 != 0 && bytes != 0 {
            self.write_16(addr, value as u16);
            (addr, bytes) = (addr + 2, bytes - 2);
        }
        let start = Self::index(addr);
        if let Some(words) = self.0.as_mut().get_mut(start..start + bytes as usize / 4) {
            words.fill(value);
        }
        if bytes & 2 != 0 {
            self.write_16(addr + bytes - 2, value as u16);
        }
    }

    /// Repeat the `count` bytes from `back` bytes before `addr` at `addr`,
    /// one after the other: they may overlap. All short of the mirror.
    pub(crate) fn repeat(&mut self, addr: u32, back: u32, count: u32) {
        let at = (addr & Self::MASK) as usize;
        let words = self.0.as_mut();
        // SAFETY: u8 has alignment 1 and no invalid bit patterns, and the
        // view covers exactly the words' memory for the same lifetime.
        let bytes = unsafe { core::slice::from_raw_parts_mut(words.as_mut_ptr().cast::<u8>(), WORDS * 4) };
        let back = back as usize;
        let Some(bytes) = at.checked_sub(back).and_then(|from| bytes.get_mut(from..at + count as usize)) else { return };
        for i in back..bytes.len() {
            bytes[i] = bytes[i - back];
        }
    }

    /// Zero the bytes in `range`, which must be word-aligned.
    pub(crate) fn clear(&mut self, range: Range<usize>) {
        if let Some(words) = self.0.as_mut().get_mut(range.start / 4..range.end / 4) {
            words.fill(0);
        }
    }
}

/// View little-endian words as bytes (the GBA and both targets are
/// little-endian).
pub(crate) fn word_bytes(words: &[u32]) -> &[u8] {
    // SAFETY: u8 has alignment 1 and no invalid bit patterns, and the view
    // covers exactly the words' memory for the same lifetime.
    unsafe { core::slice::from_raw_parts(words.as_ptr().cast(), words.len() * 4) }
}

#[cfg(test)]
mod tests {
    use super::Ram;

    #[test]
    fn byte_and_halfword_lanes() {
        let mut ram = Ram::<4>::new();
        ram.write_32(4, 0x4433_2211);
        assert_eq!(ram.read_8(5), 0x22);
        assert_eq!(ram.read_16(6), 0x4433);
        ram.write_8(7, 0xaa);
        ram.write_16(4, 0xbbcc);
        assert_eq!(ram.read_32(4), 0xaa33_bbcc);
        // Mirrored every 16 bytes.
        assert_eq!(ram.read_32(0x14), 0xaa33_bbcc);
    }
}
