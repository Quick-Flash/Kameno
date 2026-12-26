/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The chip's instructions.
//!
//! The byte after an instruction is always read before that is done, so after a jump it comes first. R15 is the
//! address after that byte's instruction would be: that of the byte while an instruction runs.

#[cfg(feature = "jit")]
use super::program::Prefix;
use super::status;

/// How many bytes the code's cache has, and a line of it.
pub(super) const CACHE: u16 = 512;
pub(super) const LINE: u16 = 16;

/// The state of its program.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Core {
    pub(super) r: [u16; 16],
    /// All of its status register but the flags for zero, sign, carry and overflow.
    pub(super) status: u16,
    /// Z is that the low 16 bits are 0, and S is bit 15 of `sign`.
    zero: u16,
    sign: u16,
    pub(super) carry: bool,
    pub(super) overflow: bool,
    /// The registers for the next instruction.
    from: u8,
    to: u8,
    /// The byte that was read before the last instruction was done.
    next: u8,
    /// It begins an instruction, and is the one before R15.
    is_plain: bool,
    /// Where it is from.
    fetched: u16,
    /// The main processor has written into the cache.
    is_written: bool,
    pub(super) bank: u8,
    pub(super) rom_bank: u8,
    pub(super) ram_bank: u8,
    /// $3038, $303A and $3039.
    pub(super) screen: u8,
    pub(super) mode: u8,
    pub(super) fast: bool,
    pub(super) color: u8,
    pub(super) options: u8,
    /// Where the last use of the RAM was, for SBK.
    pub(super) last_ram: u32,
    pub(super) cache_base: u16,
    pub(super) cache: [u8; CACHE as usize],
    /// Which lines are there.
    pub(super) lines: u32,
    /// The 8 pixels that are drawn together, which of them there are, and where: the column of 8, and the line.
    pub(super) pixels: [u8; 8],
    pub(super) drawn: u8,
    pub(super) place: (u8, u8),
    /// The byte at R14, which is read when that changes, and with the bank of then.
    pub(super) rom_data: u8,
    /// The clock in this slice, when the RAM is free again, and when that byte is there.
    pub(super) clock: u32,
    pub(super) ram_free: u32,
    pub(super) rom_free: u32,
}

/// The cartridge's memories, and how long a byte of them takes.
pub(super) struct Memory<'a> {
    pub rom: &'a [u8],
    pub ram: &'a mut [u8],
    pub byte: u32,
}

impl Memory<'_> {
    /// The memory where a bank is, and the place in it.
    fn place(&self, bank: u8, at: u16) -> (&[u8], usize) {
        let at = usize::from(at);
        let bank = usize::from(bank);
        match bank {
            0x00..=0x3F => (self.rom, bank << 15 | at & 0x7FFF),
            0x40..=0x5F => (self.rom, (bank & 0x1F) << 16 | at),
            _ => (&*self.ram, (bank & 1) << 16 | at),
        }
    }

    /// Bytes from an address on.
    #[cfg(feature = "jit")]
    pub(super) fn codes(&self, bank: u8, at: u16) -> [u8; 8] {
        let (memory, start) = self.place(bank, at);
        match memory.get(start..).and_then(|rest| rest.first_chunk()) {
            Some(bytes) if at & 0x7FFF <= 0x7FF8 => *bytes,
            _ => core::array::from_fn(|by| self.code(bank, at.wrapping_add(by as u16))),
        }
    }

    pub(super) fn code(&self, bank: u8, at: u16) -> u8 {
        let (memory, at) = self.place(bank, at);
        memory.get(at % memory.len().max(1)).copied().unwrap_or(0)
    }

    fn ram(&self, at: u32) -> u8 {
        self.ram.get(at as usize % self.ram.len().max(1)).copied().unwrap_or(0)
    }

    fn set_ram(&mut self, at: u32, value: u8) {
        let size = self.ram.len().max(1);
        if let Some(byte) = self.ram.get_mut(at as usize % size) {
            *byte = value;
        }
    }
}

/// How the pixels are in the RAM.
#[derive(Clone, Copy, Debug)]
pub(super) struct Shape {
    pub options: u8,
    pub mode: u8,
    pub screen: u8,
}

impl Shape {
    fn planes(self) -> u32 {
        [2, 4, 4, 8][usize::from(self.mode & 3)]
    }

    /// Where the 8 pixels at a place are.
    #[inline]
    fn row_at(self, (x, y): (u8, u8)) -> u32 {
        let (column, row) = (u32::from(x >> 3), u32::from(y >> 3));
        let height = if self.options & 0x10 != 0 { 3 } else { self.mode >> 2 & 1 | self.mode >> 4 & 2 };
        let tile = match height {
            0 => column * 0x10 + row,
            1 => column * 0x14 + row,
            2 => column * 0x18 + row,
            _ => (row >> 4) << 9 | (column >> 4) << 8 | (row & 15) << 4 | column & 15,
        };
        u32::from(self.screen) * 0x400 + tile * self.planes() * 8 + u32::from(y & 7) * 2
    }
}

/// Writes those of 8 pixels that were drawn. Gives how long it takes.
pub(super) fn write_pixels(ram: &mut [u8], shape: Shape, place: (u8, u8), pixels: &[u8; 8], drawn: u8, byte: u32) -> u32 {
    let (at, planes) = (shape.row_at(place) as usize, shape.planes());
    let at = if at < ram.len() { at } else { at % ram.len().max(1) };
    if let Some(row) = ram.get_mut(at..) {
        let [low, high] = planes_of(*pixels);
        let keep = !(u16::from(drawn) * 0x0101);
        let mut put = |at: usize, new: u16| {
            if let Some(two) = row.get_mut(at..at + 2).and_then(|two| two.first_chunk_mut()) {
                *two = (u16::from_le_bytes(*two) & keep | new & !keep).to_le_bytes();
            }
        };
        put(0, low as u16);
        if planes > 2 {
            put(16, (low >> 16) as u16);
        }
        if planes > 4 {
            put(32, high as u16);
            put(48, (high >> 16) as u16);
        }
    }
    // What is not drawn has to be read first.
    byte * planes * if drawn == 0xFF { 1 } else { 2 }
}

/// The planes 0 to 3 and 4 to 7 of 8 pixels, a byte each. The first pixel is the highest bit.
///
/// It changes places of bits, then of pairs and at last of halves of bytes: Hacker's Delight, "Transposing a Bit Matrix".
#[inline(always)]
fn planes_of([a, b, c, d, e, f, g, h]: [u8; 8]) -> [u32; 2] {
    let [left, right] = [[a, b, c, d], [e, f, g, h]].map(|half| {
        let half = u32::from_be_bytes(half);
        let bits = (half ^ half >> 7) & 0x00AA_00AA;
        let half = half ^ bits ^ bits << 7;
        let pairs = (half ^ half >> 14) & 0x0000_CCCC;
        half ^ pairs ^ pairs << 14
    });
    let halves = (left ^ right >> 4) & 0x0F0F_0F0F;
    [right ^ halves << 4, left ^ halves]
}

#[cfg(feature = "jit")]
pub(super) type Translated = crate::translated::Translated<super::jit::Jit>;
#[cfg(not(feature = "jit"))]
pub(super) type Translated = ();

impl Core {
    pub(super) fn new() -> Self {
        Self {
            r: [0; 16],
            status: 0,
            zero: 1,
            sign: 0,
            carry: false,
            overflow: false,
            from: 0,
            to: 0,
            next: 1,
            is_plain: false,
            fetched: 0,
            is_written: false,
            bank: 0,
            rom_bank: 0,
            ram_bank: 0,
            screen: 0,
            mode: 0,
            fast: false,
            color: 0,
            options: 0,
            last_ram: 0,
            cache_base: 0,
            cache: [0; CACHE as usize],
            lines: 0,
            pixels: [0; 8],
            drawn: 0,
            place: (0, 0),
            rom_data: 0,
            clock: 0,
            ram_free: 0,
            rom_free: 0,
        }
    }

    pub(super) fn shown_status(&self) -> u16 {
        let flag = |set: bool, bit: u16| if set { bit } else { 0 };
        self.status
            | flag(self.zero == 0, status::ZERO)
            | flag(self.carry, status::CARRY)
            | flag(self.sign & 0x8000 != 0, status::SIGN)
            | flag(self.overflow, status::OVERFLOW)
    }

    pub(super) fn set_flags(&mut self, flags: u16) {
        self.zero = u16::from(flags & status::ZERO == 0);
        self.carry = flags & status::CARRY != 0;
        self.sign = if flags & status::SIGN != 0 { 0x8000 } else { 0 };
        self.overflow = flags & status::OVERFLOW != 0;
    }

    /// Nothing is in the code's cache, which is somewhere else then.
    pub(super) fn forget_cache(&mut self, base: u16) {
        self.cache_base = base & !(LINE - 1);
        self.lines = 0;
        self.is_written = false;
    }

    /// The main processor writes code. A line is there after its last byte.
    pub(super) fn write_cache(&mut self, at: u16, value: u8) {
        let at = (at + self.cache_base) % CACHE;
        self.cache[usize::from(at)] = value;
        self.is_written = true;
        if at % LINE == LINE - 1 {
            self.lines |= 1 << (at / LINE);
        }
    }

    /// The first thing that a program does is nothing, while its first byte is read.
    pub(super) fn begin(&mut self, rom: &[u8], ram: &mut [u8]) {
        self.expect_rom(&Memory { rom, ram, byte: 0 });
        self.next = 1;
        self.is_plain = false;
        self.end_prefix();
    }

    fn end_prefix(&mut self) {
        self.status &= !(status::ALT_1 | status::ALT_2 | status::WITH);
        (self.from, self.to) = (0, 0);
    }

    /// Runs about `slice` master clocks. Gives how many they were, and whether the program has stopped.
    #[cfg_attr(not(feature = "jit"), allow(unused_variables))]
    pub(super) fn run(&mut self, jit: &mut Translated, memory: &mut Memory<'_>, slice: u32, fast_multiply: bool) -> (u32, bool) {
        let mut stopped = false;
        // Whether the core goes on up to a jump, as the program was seldom there.
        #[cfg(feature = "jit")]
        let mut is_new = false;
        while self.clock < slice && !stopped {
            #[cfg(feature = "jit")]
            let before = self.fetched;
            #[cfg(feature = "jit")]
            if !is_new
                && self.is_plain
                && !self.is_written
                && self.bank < 0x60
                && let Some(jit) = jit.get()
                && let Some(result) = self.shown_result()
            {
                is_new = jit.run(self, result, memory, slice, fast_multiply);
                if self.clock >= slice {
                    break;
                }
            }
            stopped = self.step(memory, fast_multiply);
            let has_prefix = self.status & (status::ALT_1 | status::ALT_2 | status::WITH) != 0 || self.from | self.to != 0;
            self.is_plain = !has_prefix && self.r[15] == self.fetched.wrapping_add(1);
            // No instruction has more bytes.
            #[cfg(feature = "jit")]
            if self.fetched.wrapping_sub(before) > 3 {
                is_new = false;
            }
        }
        let spent = self.clock;
        self.clock = 0;
        self.ram_free = self.ram_free.saturating_sub(spent);
        self.rom_free = self.rom_free.saturating_sub(spent);
        (spent, stopped)
    }

    /// How long a byte of memory takes.
    pub(super) const fn byte(&self) -> u32 {
        if self.fast { 5 } else { 6 }
    }

    /// A number that has the flags for zero and sign: 0, and bit 15. Both at once are only after MERGE, and no number has
    /// them.
    #[cfg(feature = "jit")]
    pub(super) fn shown_result(&self) -> Option<u32> {
        match (self.zero, self.sign & 0x8000) {
            (0, 0) => Some(0),
            (0, _) => None,
            (_, sign) => Some(u32::from(sign | 1)),
        }
    }

    #[cfg(feature = "jit")]
    pub(super) fn set_result(&mut self, result: u32) {
        (self.zero, self.sign) = (result as u16, result as u16);
    }

    /// Goes on at an address, with prefixes.
    #[cfg(feature = "jit")]
    pub(super) fn go_on_at(&mut self, memory: &Memory<'_>, at: u16, prefix: Prefix) {
        self.next = memory.code(self.bank, at);
        self.fetched = at;
        self.r[15] = at.wrapping_add(1);
        (self.from, self.to) = (prefix.from, prefix.to);
        self.status |= u16::from(prefix.alt) << 8 | if prefix.with { status::WITH } else { 0 };
        self.is_plain = prefix == Prefix::default();
    }

    /// The byte of the program at an address.
    fn fetch(&mut self, memory: &Memory<'_>, at: u16) -> u8 {
        self.fetched = at;
        let cycle = self.cycle();
        if at.wrapping_sub(self.cache_base) >= CACHE {
            if self.bank >= 0x60 {
                self.clock = self.clock.max(self.ram_free);
            }
            self.clock += memory.byte;
            return memory.code(self.bank, at);
        }
        let line = at % CACHE / LINE;
        if self.lines & 1 << line == 0 {
            self.lines |= 1 << line;
            for at in at & !(LINE - 1)..=at | (LINE - 1) {
                self.cache[usize::from(at % CACHE)] = memory.code(self.bank, at);
            }
            if self.bank >= 0x60 {
                self.clock = self.clock.max(self.ram_free);
            }
            self.clock += u32::from(LINE) * memory.byte;
        }
        self.clock += cycle;
        self.cache[usize::from(at % CACHE)]
    }

    /// A cycle of the chip, in master clocks.
    fn cycle(&self) -> u32 {
        if self.fast { 1 } else { 2 }
    }

    /// The byte that follows in the program.
    fn operand(&mut self, memory: &Memory<'_>) -> u8 {
        let value = self.next;
        self.r[15] = self.r[15].wrapping_add(1);
        self.next = self.fetch(memory, self.r[15]);
        value
    }

    /// Does an instruction, or a prefix of one. Whether it was the last one.
    #[allow(clippy::too_many_lines)]
    fn step(&mut self, memory: &mut Memory<'_>, fast_multiply: bool) -> bool {
        let opcode = self.next;
        self.next = self.fetch(memory, self.r[15]);
        let n = usize::from(opcode & 15);
        let alt_1 = self.status & status::ALT_1 != 0;
        let alt_2 = self.status & status::ALT_2 != 0;
        let with = self.status & status::WITH != 0;
        let source = self.r[usize::from(self.from & 15)];
        let mut jumped = false;
        let mut stops = false;
        macro_rules! set {
            ($to:expr, $value:expr) => {{
                let to = usize::from($to);
                self.r[to & 15] = $value;
                match to {
                    15 => jumped = true,
                    14 => self.expect_rom(memory),
                    _ => {}
                }
            }};
        }
        // The result, with the flags for it.
        macro_rules! result {
            ($value:expr) => {{
                let value: u16 = $value;
                (self.zero, self.sign) = (value, value);
                set!(self.to, value);
            }};
        }
        // By its upper half first: a table of jumps, where ranges would be compared one after the other.
        match opcode >> 4 {
            0x0 => match opcode {
                0x00 => stops = true,
                0x01 => {}
                0x02 => {
                    let base = self.r[15] & !(LINE - 1);
                    if base != self.cache_base {
                        self.forget_cache(base);
                    }
                }
                0x03 => {
                    self.carry = source & 1 != 0;
                    result!(source >> 1);
                }
                0x04 => {
                    let value = source << 1 | u16::from(self.carry);
                    self.carry = source & 0x8000 != 0;
                    result!(value);
                }
                0x05..=0x0F => {
                    let by = self.operand(memory) as i8;
                    let sign = self.sign & 0x8000 != 0;
                    let is_wanted = match opcode {
                        0x05 => true,
                        0x06 => sign == self.overflow,
                        0x07 => sign != self.overflow,
                        0x08 => self.zero != 0,
                        0x09 => self.zero == 0,
                        0x0A => !sign,
                        0x0B => sign,
                        0x0C => !self.carry,
                        0x0D => self.carry,
                        0x0E => !self.overflow,
                        _ => self.overflow,
                    };
                    self.r[15] = match is_wanted {
                        true => self.r[15].wrapping_add_signed(by.into()),
                        false => self.r[15].wrapping_add(1),
                    };
                    // The prefixes stay.
                    return false;
                }
                _ => {}
            },
            0x1 => match opcode {
                0x10..=0x1F if with => set!(n, source),
                0x10..=0x1F => {
                    self.to = n as u8;
                    self.r[15] = self.r[15].wrapping_add(1);
                    return false;
                }
                _ => {}
            },
            0x2 => match opcode {
                0x20..=0x2F => {
                    (self.from, self.to) = (n as u8, n as u8);
                    self.status |= status::WITH;
                    self.r[15] = self.r[15].wrapping_add(1);
                    return false;
                }
                _ => {}
            },
            0x3 => match opcode {
                0x30..=0x3B => {
                    let at = self.ram_at(self.r[n]);
                    self.store(memory, at, source, !alt_1);
                }
                0x3C => {
                    let left = self.r[12].wrapping_sub(1);
                    self.r[12] = left;
                    (self.zero, self.sign) = (left, left);
                    if left != 0 {
                        set!(15u8, self.r[13]);
                    }
                }
                0x3D..=0x3F => {
                    self.status |= u16::from(opcode - 0x3C) << 8;
                    self.r[15] = self.r[15].wrapping_add(1);
                    return false;
                }
                _ => {}
            },
            0x4 => match opcode {
                0x40..=0x4B => {
                    let at = self.ram_at(self.r[n]);
                    let value = self.load(memory, at, !alt_1);
                    set!(self.to, value);
                }
                0x4C if alt_1 => {
                    let value = self.read_pixel(memory);
                    self.zero = value;
                    self.sign = 0;
                    set!(self.to, value);
                }
                0x4C => {
                    self.plot(memory);
                    self.r[1] = self.r[1].wrapping_add(1);
                }
                0x4D => result!(source.swap_bytes()),
                0x4E if alt_1 => self.options = source as u8 & 0x1F,
                0x4E => self.set_color(source as u8),
                0x4F => result!(!source),
                _ => {}
            },
            0x5 => match opcode {
                0x50..=0x5F => {
                    let value = if alt_2 { n as u16 } else { self.r[n] };
                    let sum = u32::from(source) + u32::from(value) + u32::from(alt_1 && self.carry);
                    let short = sum as u16;
                    self.carry = sum > 0xFFFF;
                    self.overflow = !(source ^ value) & (source ^ short) & 0x8000 != 0;
                    result!(short);
                }
                _ => {}
            },
            0x6 => match opcode {
                0x60..=0x6F => {
                    let is_compare = alt_1 && alt_2;
                    let value = if alt_2 && !alt_1 { n as u16 } else { self.r[n] };
                    let borrow = alt_1 && !alt_2 && !self.carry;
                    let difference = i32::from(source) - i32::from(value) - i32::from(borrow);
                    let short = difference as u16;
                    self.carry = difference >= 0;
                    self.overflow = (source ^ value) & (source ^ short) & 0x8000 != 0;
                    if is_compare {
                        (self.zero, self.sign) = (short, short);
                    } else {
                        result!(short);
                    }
                }
                _ => {}
            },
            0x7 => match opcode {
                0x70 => {
                    let value = self.r[7] & 0xFF00 | self.r[8] >> 8;
                    self.sign = if value & 0x8080 != 0 { 0x8000 } else { 0 };
                    self.overflow = value & 0xC0C0 != 0;
                    self.carry = value & 0xE0E0 != 0;
                    self.zero = u16::from(value & 0xF0F0 == 0);
                    set!(self.to, value);
                }
                0x71..=0x7F => {
                    let value = if alt_2 { n as u16 } else { self.r[n] };
                    result!(source & if alt_1 { !value } else { value });
                }
                _ => {}
            },
            0x8 => match opcode {
                0x80..=0x8F => {
                    let value = if alt_2 { n as u16 } else { self.r[n] };
                    self.clock += if fast_multiply || self.fast { 0 } else { self.cycle() };
                    result!(if alt_1 {
                        (source & 0xFF) * (value & 0xFF)
                    } else {
                        (i16::from(source as i8) * i16::from(value as i8)) as u16
                    });
                }
                _ => {}
            },
            0x9 => match opcode {
                0x90 => self.store(memory, self.last_ram, source, true),
                0x91..=0x94 => self.r[11] = self.r[15].wrapping_add(n as u16),
                0x95 => result!(source as i8 as u16),
                0x96 => {
                    self.carry = source & 1 != 0;
                    let value = (source as i16 >> 1) as u16;
                    result!(if alt_1 && source == 0xFFFF { 0 } else { value });
                }
                0x97 => {
                    let value = source >> 1 | u16::from(self.carry) << 15;
                    self.carry = source & 1 != 0;
                    result!(value);
                }
                0x98..=0x9D => {
                    if alt_1 {
                        self.bank = self.r[n] as u8 & 0x7F;
                        self.forget_cache(source);
                        set!(15u8, source);
                    } else {
                        set!(15u8, self.r[n]);
                    }
                }
                0x9E => {
                    let value = source & 0xFF;
                    (self.zero, self.sign) = (value, value << 8);
                    set!(self.to, value);
                }
                0x9F => {
                    let product = i32::from(source as i16) * i32::from(self.r[6] as i16);
                    self.clock += self.cycle() * if fast_multiply || self.fast { 3 } else { 7 };
                    if alt_1 {
                        self.r[4] = product as u16;
                    }
                    self.carry = product & 0x8000 != 0;
                    result!((product >> 16) as u16);
                }
                _ => {}
            },
            0xA => match opcode {
                0xA0..=0xAF if alt_1 => {
                    let at = u16::from(self.operand(memory)) << 1;
                    let at = self.ram_at(at);
                    let value = self.load(memory, at, true);
                    set!(n as u8, value);
                }
                0xA0..=0xAF if alt_2 => {
                    let at = u16::from(self.operand(memory)) << 1;
                    let at = self.ram_at(at);
                    self.store(memory, at, self.r[n], true);
                }
                0xA0..=0xAF => {
                    let value = self.operand(memory) as i8 as u16;
                    set!(n as u8, value);
                }
                _ => {}
            },
            0xB => match opcode {
                0xB0..=0xBF if with => {
                    let value = self.r[n];
                    self.overflow = value & 0x80 != 0;
                    result!(value);
                }
                0xB0..=0xBF => {
                    self.from = n as u8;
                    self.r[15] = self.r[15].wrapping_add(1);
                    return false;
                }
                _ => {}
            },
            0xC => match opcode {
                0xC0 => {
                    let value = source >> 8;
                    (self.zero, self.sign) = (value, value << 8);
                    set!(self.to, value);
                }
                0xC1..=0xCF => {
                    let value = if alt_2 { n as u16 } else { self.r[n] };
                    result!(if alt_1 { source ^ value } else { source | value });
                }
                _ => {}
            },
            0xD => match opcode {
                0xD0..=0xDE => {
                    let value = self.r[n].wrapping_add(1);
                    (self.zero, self.sign) = (value, value);
                    set!(n, value);
                }
                0xDF if alt_2 && alt_1 => self.rom_bank = source as u8 & 0x7F,
                0xDF if alt_2 => {
                    self.clock = self.clock.max(self.ram_free);
                    self.ram_bank = source as u8 & 1;
                }
                0xDF => {
                    let value = self.read_rom();
                    self.set_color(value);
                }
                _ => {}
            },
            0xE => match opcode {
                0xE0..=0xEE => {
                    let value = self.r[n].wrapping_sub(1);
                    (self.zero, self.sign) = (value, value);
                    set!(n, value);
                }
                0xEF => {
                    let byte = u16::from(self.read_rom());
                    let value = match (alt_1, alt_2) {
                        (false, false) => byte,
                        (true, false) => source & 0x00FF | byte << 8,
                        (false, true) => source & 0xFF00 | byte,
                        (true, true) => byte as i8 as u16,
                    };
                    set!(self.to, value);
                }
                _ => {}
            },
            _ => match opcode {
                0xF0..=0xFF => {
                    let value = u16::from_le_bytes([self.operand(memory), self.operand(memory)]);
                    if alt_1 {
                        let at = self.ram_at(value);
                        let value = self.load(memory, at, true);
                        set!(n as u8, value);
                    } else if alt_2 {
                        let at = self.ram_at(value);
                        self.store(memory, at, self.r[n], true);
                    } else {
                        set!(n as u8, value);
                    }
                }
                _ => {}
            },
        }
        if !jumped {
            self.r[15] = self.r[15].wrapping_add(1);
        }
        self.end_prefix();
        stops
    }

    fn ram_at(&self, at: u16) -> u32 {
        u32::from(self.ram_bank) << 16 | u32::from(at)
    }

    /// Reads the RAM, after what is still written to it. The bytes of a word at an odd address are in the other order.
    fn load(&mut self, memory: &Memory<'_>, at: u32, wide: bool) -> u16 {
        self.last_ram = at;
        self.clock = self.clock.max(self.ram_free) + memory.byte * (1 + u32::from(wide));
        let low = memory.ram(at);
        u16::from_le_bytes([low, if wide { memory.ram(at ^ 1) } else { 0 }])
    }

    fn store(&mut self, memory: &mut Memory<'_>, at: u32, value: u16, wide: bool) {
        self.last_ram = at;
        self.clock = self.clock.max(self.ram_free);
        self.ram_free = self.clock + memory.byte * (1 + u32::from(wide));
        let [low, high] = value.to_le_bytes();
        memory.set_ram(at, low);
        if wide {
            memory.set_ram(at ^ 1, high);
        }
    }

    /// R14 has changed, so the chip reads what is there.
    fn expect_rom(&mut self, memory: &Memory<'_>) {
        self.rom_data = memory.code(self.rom_bank, self.r[14]);
        self.rom_free = self.clock + memory.byte;
    }

    /// The byte that it read then.
    fn read_rom(&mut self) -> u8 {
        self.clock = self.clock.max(self.rom_free);
        self.rom_data
    }

    fn set_color(&mut self, value: u8) {
        let value = if self.options & 4 != 0 { value & 0xF0 | value >> 4 } else { value };
        self.color = if self.options & 8 != 0 { self.color & 0xF0 | value & 0x0F } else { value };
    }

    pub(super) fn shape(&self) -> Shape {
        Shape { options: self.options, mode: self.mode, screen: self.screen }
    }

    fn plot(&mut self, memory: &mut Memory<'_>) {
        let (x, y) = (self.r[1] as u8, self.r[2] as u8);
        let planes = self.shape().planes();
        let mut color = self.color;
        if planes != 8 {
            if self.options & 2 != 0 && (x ^ y) & 1 != 0 {
                color >>= 4;
            }
            color &= 0x0F;
        }
        if self.options & 1 == 0 {
            let seen = match planes {
                2 => 0x03,
                8 if self.options & 8 == 0 => 0xFF,
                _ => 0x0F,
            };
            if color & seen == 0 {
                return;
            }
        }
        let place = (x & 0xF8, y);
        if self.place != place {
            self.draw(memory);
            self.place = place;
        }
        self.pixels[usize::from(x & 7)] = color;
        self.drawn |= 0x80 >> (x & 7);
        if self.drawn == 0xFF {
            self.draw(memory);
        }
    }

    /// Writes the pixels that were drawn.
    fn draw(&mut self, memory: &mut Memory<'_>) {
        let drawn = core::mem::take(&mut self.drawn);
        if drawn != 0 {
            self.clock = self.clock.max(self.ram_free);
            let clocks = write_pixels(memory.ram, self.shape(), self.place, &self.pixels, drawn, memory.byte);
            self.ram_free = self.clock + clocks;
        }
    }

    fn read_pixel(&mut self, memory: &mut Memory<'_>) -> u16 {
        self.draw(memory);
        let (x, y) = (self.r[1] as u8, self.r[2] as u8);
        let shape = self.shape();
        let (at, planes) = (shape.row_at((x & 0xF8, y)), shape.planes());
        self.clock = self.clock.max(self.ram_free) + memory.byte * planes;
        (0..planes).fold(0, |color, plane| {
            let bits = memory.ram(at + (plane >> 1) * 16 + (plane & 1));
            color | u16::from(bits >> (7 - (x & 7)) & 1) << plane
        })
    }
}
