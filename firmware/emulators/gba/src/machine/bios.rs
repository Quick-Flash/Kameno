/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

impl<R: AsRef<[u32]>, I: Words<IWRAM_WORDS>> SystemBus<R, I> {
    pub(super) fn copy_firmware(&mut self, source: u32, destination: u32, options: u32, fast: bool) {
        use MemoryAccess::{NonSeq, Seq};
        let word = fast || options & (1 << 26) != 0;
        let width = if word { 4 } else { 2 };
        let source = source & !(width - 1);
        let destination = destination & !(width - 1);
        let fill = options & (1 << 24) != 0;
        let mut count = options & 0x1f_ffff;
        if fast {
            count = count.next_multiple_of(8);
        }
        // Internal work RAM is the largest supported transfer destination.
        if count == 0 || source < 0x0200_0000 || count > 0x40000 / width {
            return;
        }
        // Whether all of it at `addr` is short of the mirror.
        let inside = |addr: u32| {
            let (mirror, size) = match addr >> 24 {
                2 => (0x4_0000, 0x4_0000),
                3 => (0x8000, 0x8000),
                5 | 7 => (0x400, 0x400),
                6 => (0x2_0000, 0x1_8000),
                _ => return false,
            };
            (addr & (mirror - 1)) + count * width <= size
        };
        // A fill of work RAM or VRAM (scene changes clear all of it): in
        // bulk, as `count` stores would.
        if fill && matches!(destination >> 24, 2 | 3 | 6) && inside(destination) {
            let value = if word {
                self.load_32(source, NonSeq)
            } else {
                let half = u32::from(self.load_16(source, NonSeq));
                half | half << 16
            };
            self.ticks += self.bus_cycles(destination, NonSeq, word) + (count - 1) * self.bus_cycles(destination, Seq, word);
            self.effects = self.effects.wrapping_add(count);
            let bytes = count * width;
            match destination >> 24 {
                2 => self.ewram.fill(destination, bytes, value),
                3 => self.iwram.fill(destination, bytes, value),
                _ => return self.video.fill_vram(destination & 0x1_ffff, bytes, value),
            }
            #[cfg(feature = "jit")]
            self.code.write_range(destination, bytes);
            return;
        }
        // From nowhere to nowhere (Super Mario Advance 4 follows an empty
        // pointer for a second, 18,000 words a frame): only time passes.
        // Not across a cartridge burst's end, which costs more (`bus_cycles`).
        let nowhere = |addr: u32| addr >> 24 >= 16 && (addr & 0x1_ffff) + count * width <= 0x2_0000;
        if !fill && nowhere(source) && nowhere(destination) {
            self.ticks += self.bus_cycles(source, NonSeq, word)
                + self.bus_cycles(destination, NonSeq, word)
                + (count - 1) * (self.bus_cycles(source, Seq, word) + self.bus_cycles(destination, Seq, word));
            self.effects = self.effects.wrapping_add(count);
            return;
        }
        // Work RAM to work RAM or video memory, each side inside one
        // mirror (the per-frame sprite copy to OAM, buffer copies): the
        // same stores without the bus decode per access.
        if matches!(source >> 24, 2 | 3) && inside(source) && inside(destination) {
            let to = destination >> 24;
            self.ticks += self.bus_cycles(source, NonSeq, word)
                + if fill { 0 } else { (count - 1) * self.bus_cycles(source, Seq, word) }
                + self.bus_cycles(destination, NonSeq, word)
                + (count - 1) * self.bus_cycles(destination, Seq, word);
            self.effects = self.effects.wrapping_add(count);
            let mut value = 0;
            for index in 0..count {
                let (from, at) = (source + index * width, destination + index * width);
                if index == 0 || !fill {
                    value = match (source >> 24 == 2, word) {
                        (true, true) => self.ewram.read_32(from),
                        (true, false) => u32::from(self.ewram.read_16(from)),
                        (false, true) => self.iwram.read_32(from),
                        (false, false) => u32::from(self.iwram.read_16(from)),
                    };
                }
                match to {
                    2 | 3 => {
                        match (to == 2, word) {
                            (true, true) => self.ewram.write_32(at, value),
                            (true, false) => self.ewram.write_16(at, value as u16),
                            (false, true) => self.iwram.write_32(at, value),
                            (false, false) => self.iwram.write_16(at, value as u16),
                        }
                        #[cfg(feature = "jit")]
                        self.code.write(at);
                    }
                    _ => {
                        self.video.write_16(at, value as u16);
                        if word {
                            self.video.write_16(at + 2, (value >> 16) as u16);
                        }
                    }
                }
            }
            return;
        }
        let mut value = 0;
        for index in 0..count {
            let offset = index * width;
            let access = if index == 0 { NonSeq } else { Seq };
            if index == 0 || !fill {
                value = if word {
                    self.load_32(source.wrapping_add(offset), access)
                } else {
                    u32::from(self.load_16(source.wrapping_add(offset), access))
                };
            }
            if word {
                self.store_32(destination.wrapping_add(offset), value, access);
            } else {
                self.store_16(destination.wrapping_add(offset), value as u16, access);
            }
        }
    }

    pub(super) fn affine_firmware(&mut self, registers: &[u32; 15], objects: bool) {
        use MemoryAccess::NonSeq;
        let mut source = registers[0];
        let mut destination = registers[1];
        let stride = if objects { registers[3] } else { 2 };
        for _ in 0..registers[2].min(128) {
            let scale = source.wrapping_add(if objects { 0 } else { 12 });
            let sx = self.load_16(scale, NonSeq) as i16 as i32;
            let sy = self.load_16(scale.wrapping_add(2), NonSeq) as i16 as i32;
            let angle = (self.load_16(scale.wrapping_add(4), NonSeq) >> 8) as u8;
            let sin = sine(angle);
            let cos = sine(angle.wrapping_add(64));
            let matrix = [
                (sx * cos) >> 14,
                (-sx * sin) >> 14,
                (sy * sin) >> 14,
                (sy * cos) >> 14,
            ];
            for (i, value) in matrix.into_iter().enumerate() {
                self.store_16(
                    destination.wrapping_add(stride.wrapping_mul(i as u32)),
                    value as u16,
                    NonSeq,
                );
            }
            if objects {
                source = source.wrapping_add(8);
                destination = destination.wrapping_add(stride.wrapping_mul(4));
            } else {
                let ox = self.load_32(source, NonSeq) as i32;
                let oy = self.load_32(source.wrapping_add(4), NonSeq) as i32;
                let cx = self.load_16(source.wrapping_add(8), NonSeq) as i16 as i32;
                let cy = self.load_16(source.wrapping_add(10), NonSeq) as i16 as i32;
                let x = ox.wrapping_sub(matrix[0] * cx + matrix[1] * cy);
                let y = oy.wrapping_sub(matrix[2] * cx + matrix[3] * cy);
                self.store_32(destination.wrapping_add(8), x as u32, NonSeq);
                self.store_32(destination.wrapping_add(12), y as u32, NonSeq);
                source = source.wrapping_add(20);
                destination = destination.wrapping_add(16);
            }
        }
    }

    /// [`Self::decompress_lz77`] into video RAM at `start`, with the cycles
    /// and effects of reading back each byte and storing halfwords.
    fn decompress_to_vram(&mut self, mut source: u32, start: u32, length: u32) {
        use MemoryAccess::Seq;
        let cycles = self.bus_cycles(0x0600_0000, Seq, false);
        let mut written = 0;
        while written < length {
            let flags = self.load_8(source, Seq);
            source = source.wrapping_add(1);
            for bit in (0..8).rev() {
                if written == length {
                    break;
                }
                let encoded = self.load_8(source, Seq);
                source = source.wrapping_add(1);
                let before = written;
                if flags & (1 << bit) == 0 {
                    self.video.unpack_byte(start + written, encoded);
                    written += 1;
                } else {
                    let tail = u32::from(self.load_8(source, Seq));
                    source = source.wrapping_add(1);
                    let offset = (u32::from(encoded & 15) << 8 | tail) + 1;
                    if offset > written {
                        return;
                    }
                    let count = (u32::from(encoded >> 4) + 3).min(length - written);
                    self.video.unpack_run(start + written, offset, count);
                    written += count;
                    // The first byte of a halfword is not read back from
                    // memory for its second.
                    let kept = if offset == 1 { written / 2 - before / 2 } else { 0 };
                    self.ticks += (count - kept) * cycles;
                }
                let halfwords = written / 2 - before / 2;
                self.ticks += halfwords * cycles;
                self.effects = self.effects.wrapping_add(halfwords);
            }
        }
        if written & 1 != 0 {
            self.video.unpack_byte(start + written, 0);
            self.ticks += cycles;
            self.effects = self.effects.wrapping_add(1);
        }
    }

    pub(super) fn decompress_lz77(&mut self, mut source: u32, destination: u32, halfword_output: bool) {
        use MemoryAccess::Seq;
        let header = self.load_32(source, MemoryAccess::NonSeq);
        let length = header >> 8;
        if header as u8 != 0x10
            || length > 0x40000
            || !(0x02..=0x0d).contains(&(source >> 24))
            || !matches!(destination >> 24, 2 | 3 | 5 | 6)
        {
            return;
        }
        source = source.wrapping_add(4);
        let destination = if halfword_output {
            destination & !1
        } else {
            destination
        };
        // Halfwords to VRAM short of the mirror: most graphics.
        if halfword_output && destination >> 24 == 6 && (destination & 0x1_ffff) + length <= 0x1_8000 {
            return self.decompress_to_vram(source, destination & 0x1_ffff, length);
        }
        // Bytes to work RAM short of the mirror: without the bus for each.
        let size = if destination >> 24 == 2 { 0x4_0000 } else { 0x8000 };
        let direct = !halfword_output && matches!(destination >> 24, 2 | 3) && (destination & (size - 1)) + length <= size;
        let cycles = self.bus_cycles(destination, Seq, false);
        let mut written = 0;
        let mut low = 0;
        'all: while written < length {
            let flags = self.load_8(source, Seq);
            source = source.wrapping_add(1);
            for bit in (0..8).rev() {
                if written == length {
                    break;
                }
                let copy = flags & (1 << bit) != 0;
                let encoded = self.load_8(source, Seq);
                source = source.wrapping_add(1);
                let (count, offset) = if copy {
                    let tail = u32::from(self.load_8(source, Seq));
                    source = source.wrapping_add(1);
                    (
                        u32::from(encoded >> 4) + 3,
                        (u32::from(encoded & 15) << 8 | tail) + 1,
                    )
                } else {
                    (1, 0)
                };
                if offset > written {
                    break 'all;
                }
                if direct {
                    let addr = destination + written;
                    let count = count.min(length - written);
                    match (copy, destination >> 24) {
                        (false, 2) => self.ewram.write_8(addr, encoded),
                        (false, _) => self.iwram.write_8(addr, encoded),
                        (true, 2) => self.ewram.repeat(addr, offset, count),
                        (true, _) => self.iwram.repeat(addr, offset, count),
                    }
                    self.ticks += count * cycles * if copy { 2 } else { 1 };
                    self.effects = self.effects.wrapping_add(count);
                    written += count;
                    continue;
                }
                for _ in 0..count.min(length - written) {
                    let addr = destination.wrapping_add(written);
                    let byte = if !copy {
                        encoded
                    } else if halfword_output && written & 1 != 0 && offset == 1 {
                        low
                    } else {
                        self.load_8(addr.wrapping_sub(offset), Seq)
                    };
                    if !halfword_output {
                        self.store_8(addr, byte, Seq);
                    } else if written & 1 == 0 {
                        low = byte;
                    } else {
                        self.store_16(addr - 1, u16::from_le_bytes([low, byte]), Seq);
                    }
                    written += 1;
                }
            }
        }
        #[cfg(feature = "jit")]
        if direct {
            self.code.write_range(destination, written);
        }
        if halfword_output && written == length && written & 1 != 0 {
            self.store_16(destination.wrapping_add(written - 1), u16::from(low), Seq);
        }
    }

    /// `RLUnCompWram`, `RLUnCompVram`: runs of one byte, and bytes as they are.
    pub(super) fn unpack_runs(&mut self, mut source: u32, destination: u32, halfword_output: bool) {
        use MemoryAccess::Seq;
        let header = self.load_32(source, MemoryAccess::NonSeq);
        let length = header >> 8;
        if header as u8 & 0xf0 != 0x30
            || length > 0x40000
            || !(0x02..=0x0d).contains(&(source >> 24))
            || !matches!(destination >> 24, 2 | 3 | 5 | 6)
        {
            return;
        }
        source = source.wrapping_add(4);
        let mut next = |bus: &mut Self| {
            let byte = bus.load_8(source, Seq);
            source = source.wrapping_add(1);
            byte
        };
        let mut written = 0;
        let mut low = 0;
        while written < length {
            let flags = next(self);
            let run = flags & 0x80 != 0;
            let count = u32::from(flags & 0x7f) + if run { 3 } else { 1 };
            let mut byte = if run { next(self) } else { 0 };
            for _ in 0..count.min(length - written) {
                if !run {
                    byte = next(self);
                }
                let addr = destination.wrapping_add(written);
                if !halfword_output {
                    self.store_8(addr, byte, Seq);
                } else if written & 1 == 0 {
                    low = byte;
                } else {
                    self.store_16(addr & !1, u16::from_le_bytes([low, byte]), Seq);
                }
                written += 1;
            }
        }
        if halfword_output && written & 1 != 0 {
            self.store_16(destination.wrapping_add(written - 1), u16::from(low), Seq);
        }
    }

}
