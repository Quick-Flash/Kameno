/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The CX4 (Hitachi HG51B169), a processor for mathematics in Mega Man X2 and X3. Its program is in the
//! cartridge's ROM.
//!
//! # What it rests on
//!
//! - **fullsnes** (<https://problemkaputt.de/fullsnes.htm>), "SNES Cart Capcom CX4": ports, instructions, and
//!   the numbers in its own ROM.
//! - **The Super Famicom Development Wiki** (<https://wiki.superfamicom.org/capcom-cx4-hitachi-hg51b169>):
//!   the commands of its test program with their results.
//!
//! These are guesses, as neither says it:
//!
//! - All arithmetic sets N and Z, and additions, subtractions and comparisons also C, which is clear after a
//!   borrow. Moves leave them.
//! - An instruction takes a cycle of its 20 MHz, one that jumps [`JUMP`], and a byte that comes from the
//!   cartridge [`BYTE`].
//! - Opcodes without a known meaning do nothing.
//!
//! # When it runs
//!
//! A program runs to its end at once when the main processor starts it, and the chip is busy for the time that
//! it takes. The main processor waits for that before it looks at the results, so it cannot tell.

#[cfg(feature = "jit")]
mod jit;
mod program;
mod tables;

#[cfg(feature = "jit")]
use alloc::boxed::Box;

#[cfg(feature = "jit")]
use kameno_gba::jit::code::CodeMemory;

use crate::cartridge::repeated;
use program::{Kind, Op, SMALL};
use tables::TABLES;

/// The mask of the chip's numbers.
const WORD: u32 = 0xFF_FFFF;
/// The highest bit of them.
const TOP: u32 = 0x80_0000;

/// Cycles of an instruction that goes somewhere else.
const JUMP: u32 = 3;
/// Cycles of a byte from the cartridge.
const BYTE: u32 = 4;
/// A program that runs longer than this (cycles) never ends. It is a quarter of a second.
const MOST_CYCLES: u32 = if cfg!(test) { 50_000 } else { 5_000_000 };

/// Pages of the program that are kept. Both games' programs have fewer.
const PAGES: usize = 16;

/// The addresses that the RAM's have, of which the last quarter has none.
const RAM_BYTES: usize = 0x1000;

/// Places in the chip that an instruction names.
mod name {
    pub(super) const A: usize = 0x00;
    pub(super) const PRODUCT_HIGH: usize = 0x01;
    pub(super) const PRODUCT_LOW: usize = 0x02;
    /// What moves between the chip and the cartridge, its ROM and its RAM.
    pub(super) const CARTRIDGE_DATA: usize = 0x03;
    pub(super) const ROM_DATA: usize = 0x08;
    pub(super) const RAM_DATA: usize = 0x0C;
    pub(super) const CARTRIDGE_AT: usize = 0x13;
    pub(super) const RAM_AT: usize = 0x1C;
    pub(super) const NUMBERS: usize = 0x50;
    /// The sixteen that the main processor can use too.
    pub(super) const R: usize = 0x60;
}
use name::*;

/// What 50h to 5Fh are.
const CONSTANTS: [u32; 16] = [
    0, 0xFF_FFFF, 0x00_FF00, 0xFF_0000, 0x00_FFFF, 0xFF_FF00, 0x80_0000, 0x7F_FFFF, 0x00_8000, 0x00_7FFF, 0xFF_7FFF,
    0xFF_FF7F, 0x01_0000, 0xFE_FFFF, 0x00_0100, 0x00_FEFF,
];

/// A place in the program: its page, and the word there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Place {
    page: u16,
    at: u8,
}

/// A page of the program, from the ROM.
#[derive(Clone, Debug, PartialEq)]
struct Code {
    /// Where it is there.
    at: usize,
    ops: [Op; 256],
}

/// The chip, without the cartridge's ROM.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Cx4 {
    ram: [u8; RAM_BYTES],
    /// The bytes of $7F40 to $7F7F that only stay as they were written.
    ports: [u8; 0x40],
    /// All that instructions can name, by its [`name`], and the numbers from [`SMALL`] on. What has no name is 0.
    places: [u32; 0x200],
    /// The result that Z and N are for.
    result: u32,
    carry: bool,
    /// The page of far jumps.
    page: u16,
    /// Where calls came from. The oldest is lost when there are too many.
    calls: [Place; 8],
    depth: usize,
    code: [Code; PAGES],
    /// It is busy up to this master clock.
    busy_until: u64,
    #[cfg(feature = "jit")]
    translated: crate::translated::Translated<jit::Jit>,
}

impl Cx4 {
    pub(crate) fn new() -> Self {
        let mut places = [0; 0x200];
        places[NUMBERS..R].copy_from_slice(&CONSTANTS);
        for (place, number) in places[SMALL..].iter_mut().zip(0..) {
            *place = number;
        }
        Self {
            ram: [0; RAM_BYTES],
            ports: [0; 0x40],
            places,
            result: 1,
            carry: false,
            page: 0,
            calls: [Place::default(); 8],
            depth: 0,
            code: [const { Code { at: usize::MAX, ops: [Op::NOTHING; 256] } }; PAGES],
            busy_until: 0,
            #[cfg(feature = "jit")]
            translated: Default::default(),
        }
    }

    /// Translates programs from now on, into the memory that `code` makes for a number of bytes.
    #[cfg(feature = "jit")]
    pub(crate) fn translate(&mut self, code: impl FnOnce(usize) -> Option<Box<dyn CodeMemory>>) {
        if let Some(code) = code(jit::CODE_BYTES) {
            self.translated.set(jit::Jit::new(code));
        }
    }

    /// Whether an address is the chip's.
    pub(crate) const fn answers(address: u32) -> bool {
        address & 0x40_E000 == 0x6000
    }

    #[inline(never)]
    pub(crate) fn read(&self, address: u32, clock: u64) -> u8 {
        let at = (address & 0x1FFF) as usize;
        match at {
            0x1F5E => u8::from(clock < self.busy_until) << 6,
            0x1F40..=0x1F7F => self.ports[at - 0x1F40],
            0x1F80..=0x1FAF => {
                let at = at - 0x1F80;
                self.places[R + at / 3].to_le_bytes()[at % 3]
            }
            _ => self.ram.get(at).copied().unwrap_or(0),
        }
    }

    #[inline(never)]
    pub(crate) fn write(&mut self, address: u32, value: u8, clock: u64, rom: &[u8]) {
        let at = (address & 0x1FFF) as usize;
        match at {
            0x1F40..=0x1F7F => {
                self.ports[at - 0x1F40] = value;
                let cycles = match at {
                    0x1F47 => self.copy(rom),
                    0x1F4F => self.run(rom, Place { page: self.word(0x0D) & 0x7FFF, at: value }),
                    _ => return,
                };
                // Of 20 MHz, as clocks of 21.477 MHz.
                self.busy_until = clock + u64::from(cycles) * 1074 / 1000 + 1;
            }
            0x1F80..=0x1FAF => {
                let at = at - 0x1F80;
                let register = &mut self.places[R + at / 3];
                let mut bytes = register.to_le_bytes();
                bytes[at % 3] = value;
                *register = u32::from_le_bytes(bytes);
            }
            _ => {
                if let Some(byte) = self.ram[..RAM_BYTES / 4 * 3].get_mut(at) {
                    *byte = value;
                }
            }
        }
    }

    /// Two bytes of the ports from $7F40 on.
    fn word(&self, at: usize) -> u16 {
        u16::from_le_bytes([self.ports[at], self.ports[at + 1]])
    }

    /// Copies from the cartridge to the chip's RAM, and says how long that takes.
    fn copy(&mut self, rom: &[u8]) -> u32 {
        let from = u32::from(self.word(0)) | u32::from(self.ports[2]) << 16;
        let (count, to) = (self.word(3), self.word(5));
        for n in 0..count {
            let at = usize::from(to.wrapping_add(n) & 0x1FFF);
            if let Some(byte) = self.ram[..RAM_BYTES / 4 * 3].get_mut(at) {
                *byte = in_cartridge(rom, from.wrapping_add(n.into()));
            }
        }
        u32::from(count) * BYTE
    }

    /// Runs a program to its end, and says how long that takes.
    fn run(&mut self, rom: &[u8], start: Place) -> u32 {
        let base = u32::from(self.word(0x09)) | u32::from(self.ports[0x0B]) << 16;
        let base = lorom(base);
        let find = |page: u16| repeated(base + usize::from(page) * 512, rom.len());
        #[cfg(feature = "jit")]
        if let Some(jit) = self.translated.get() {
            let chip = jit::Chip {
                places: &mut self.places,
                ram: &mut self.ram,
                result: &mut self.result,
                carry: &mut self.carry,
                page: &mut self.page,
                calls: &mut self.calls,
                depth: &mut self.depth,
            };
            return jit.run(chip, rom, base, start, find, |at| in_cartridge(rom, at));
        }
        let mut cycles = 0;
        let mut next = Some(start);
        while let Some(place) = next {
            let kept = usize::from(place.page) % PAGES;
            let at = find(place.page);
            if self.code[kept].at != at {
                self.code[kept].at = at;
                let bytes = rom.get(at..).unwrap_or(&[]).as_chunks().0;
                for (op, bytes) in self.code[kept].ops.iter_mut().zip(bytes) {
                    *op = Op::new(u16::from_le_bytes(*bytes));
                }
            }
            next = self.run_page(kept, rom, place, &mut cycles);
        }
        cycles
    }

    /// Runs until the program goes to another page, and says where it goes on.
    #[inline(never)]
    fn run_page(&mut self, kept: usize, rom: &[u8], start: Place, cycles: &mut u32) -> Option<Place> {
        let Place { page, mut at } = start;
        let mut spent = *cycles;
        let next = loop {
            let Op { kind, by, place } = self.code[kept].ops[usize::from(at)];
            at = at.wrapping_add(1);
            spent += 1;
            macro_rules! place {
                () => {
                    self.places[usize::from(place & 0x1FF)]
                };
            }
            // A, moved to the left first.
            macro_rules! moved {
                () => {
                    (self.places[A] << (by & 31)) & WORD
                };
            }
            macro_rules! jump {
                ($goes:expr) => {
                    if $goes {
                        spent += JUMP - 1;
                        at = place as u8;
                        // Most are loops, and it never waits for anything.
                        if spent > MOST_CYCLES {
                            break None;
                        }
                    }
                };
            }
            match kind {
                Kind::Nothing => {}
                Kind::Jump => jump!(true),
                Kind::JumpZero => jump!(self.result == 0),
                Kind::JumpCarry => jump!(self.carry),
                Kind::JumpNegative => jump!(self.result & TOP != 0),
                Kind::Far => {
                    let goes = match by & 3 {
                        0 => true,
                        1 => self.result == 0,
                        2 => self.carry,
                        _ => self.result & TOP != 0,
                    };
                    if goes {
                        if by & 4 != 0 {
                            self.calls[self.depth % 8] = Place { page, at };
                            self.depth = self.depth.wrapping_add(1);
                        }
                        jump!(true);
                        if by & 8 != 0 && self.page != page {
                            break Some(Place { page: self.page, at });
                        }
                    }
                }
                Kind::Return => {
                    self.depth = self.depth.wrapping_sub(1);
                    let back = self.calls[self.depth % 8];
                    spent += JUMP - 1;
                    at = back.at;
                    if back.page != page || spent > MOST_CYCLES {
                        break (spent <= MOST_CYCLES).then_some(back);
                    }
                }
                Kind::Skip => {
                    let flag = match by {
                        1 => self.carry,
                        2 => self.result == 0,
                        3 => self.result & TOP != 0,
                        _ => false,
                    };
                    if flag == (place != 0) {
                        at = at.wrapping_add(1);
                        spent += 1;
                    }
                }
                Kind::Finish => break None,
                Kind::NextInCartridge => self.places[CARTRIDGE_AT] = (self.places[CARTRIDGE_AT] + 1) & WORD,
                Kind::FromCartridge => {
                    self.places[CARTRIDGE_DATA] = in_cartridge(rom, self.places[CARTRIDGE_AT]).into();
                    spent += BYTE;
                }
                Kind::CompareFrom => {
                    self.subtract(place!(), moved!());
                }
                Kind::Compare => {
                    self.subtract(moved!(), place!());
                }
                Kind::SignByte => self.set_a(self.places[A] as u8 as i8 as u32 & WORD),
                Kind::SignWord => self.set_a(self.places[A] as u16 as i16 as u32 & WORD),
                Kind::Load => self.places[A] = place!(),
                Kind::Move => self.places[usize::from(by)] = place!(),
                Kind::MovePage => self.page = place!() as u16 & 0x7FFF,
                Kind::PageLow => self.page = self.page & 0xFF00 | place!() as u16 & 0xFF,
                Kind::PageHigh => self.page = self.page & 0xFF | (place!() as u16 & 0x7F) << 8,
                Kind::Read => self.read_ram(place!(), by),
                Kind::ReadNear => self.read_ram(self.places[RAM_AT] + u32::from(place), by),
                Kind::Write => self.write_ram(place!(), by),
                Kind::WriteNear => self.write_ram(self.places[RAM_AT] + u32::from(place), by),
                Kind::TableAt => self.places[ROM_DATA] = TABLES[place!() as usize & 0x3FF],
                Kind::Table => self.places[ROM_DATA] = TABLES[usize::from(place & 0x3FF)],
                Kind::Add => {
                    let sum = moved!() + place!();
                    self.carry = sum > WORD;
                    self.set_a(sum & WORD);
                }
                Kind::SubtractFrom => self.places[A] = self.subtract(place!(), moved!()),
                Kind::Subtract => self.places[A] = self.subtract(moved!(), place!()),
                Kind::Multiply => {
                    let product = i64::from(signed(self.places[A])) * i64::from(signed(place!()));
                    self.places[PRODUCT_HIGH] = (product >> 24) as u32 & WORD;
                    self.places[PRODUCT_LOW] = product as u32 & WORD;
                }
                Kind::SameBits => self.set_a(!(moved!() ^ place!()) & WORD),
                Kind::OtherBits => self.set_a(moved!() ^ place!()),
                Kind::And => self.set_a(moved!() & place!()),
                Kind::Or => self.set_a(moved!() | place!()),
                Kind::Right => self.set_a(self.places[A] >> (place!() & 31)),
                Kind::SignedRight => self.set_a((signed(self.places[A]) >> (place!() & 31)) as u32 & WORD),
                Kind::Turn => {
                    let (a, by) = (self.places[A], (place!() & 31) % 24);
                    self.set_a((a >> by | a << (24 - by)) & WORD);
                }
                Kind::Left => self.set_a(self.places[A] << (place!() & 31) & WORD),
                Kind::Store => place!() = self.places[A],
                Kind::Swap => {
                    let other = place!();
                    place!() = self.places[A];
                    self.places[A] = other;
                }
            }
        };
        *cycles = spent;
        next
    }

    #[inline(always)]
    fn set_a(&mut self, value: u32) {
        self.places[A] = value;
        self.result = value;
    }

    #[inline(always)]
    fn subtract(&mut self, from: u32, value: u32) -> u32 {
        self.carry = from >= value;
        self.result = from.wrapping_sub(value) & WORD;
        self.result
    }

    /// One of the three bytes of what moves between the chip and its RAM.
    #[inline(always)]
    fn read_ram(&mut self, at: u32, by: u8) {
        let value = u32::from(self.ram[at as usize % RAM_BYTES]);
        let (data, by) = (&mut self.places[RAM_DATA], by & 31);
        *data = *data & !(0xFF << by) | value << by;
    }

    #[inline(always)]
    fn write_ram(&mut self, at: u32, by: u8) {
        let value = (self.places[RAM_DATA] >> (by & 31)) as u8;
        if let Some(byte) = self.ram[..RAM_BYTES / 4 * 3].get_mut(at as usize % RAM_BYTES) {
            *byte = value;
        }
    }

    /// Up to when a loop that reads the chip gets the same (inclusive).
    pub(crate) const fn still_until(&self) -> u64 {
        self.busy_until.saturating_sub(1)
    }
}

/// A number with its sign.
const fn signed(value: u32) -> i32 {
    (value << 8) as i32 >> 8
}

/// Where an address of the console is in the ROM, before repeats.
const fn lorom(address: u32) -> usize {
    ((address >> 1 & 0x3F_8000) | address & 0x7FFF) as usize
}

/// A byte of the cartridge at an address of the console.
fn in_cartridge(rom: &[u8], address: u32) -> u8 {
    rom.get(repeated(lorom(address), rom.len())).copied().unwrap_or(0)
}

#[cfg(test)]
mod tests;
