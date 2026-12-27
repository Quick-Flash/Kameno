/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Translates the chip's programs in the ROM to RISC-V, with the GBA translator's assembler.
//!
//! A block begins where the program came to, and goes on up to a jump that is always done. Where it leaves it
//! before, the rest of that way is behind the block. All registers, flags and times are in registers of the
//! processor ([`REGS`] and what follows), so that blocks go on in others without more. What is seldom, or not
//! translated, goes back to [`Jit::run`]: [`Core::step`](super::run::Core::step) does it then.
//!
//! What a block does also depends on some of the chip's settings ([`Setting`]). There is another one for others.
//!
//! On a PC, the GBA translator's emulator of a RISC-V runs the blocks, for tests.

#![allow(unsafe_code)]

use alloc::{boxed::Box, collections::BTreeMap, vec::Vec};
use core::mem::offset_of;

use kameno_gba::jit::code::CodeMemory;
use kameno_gba::jit::rv::{self, Asm, Cond, Label, RA, Reg, S0, S1, SP, Section, T0, T1, T2, ZERO};

use super::program::{Kind, NUMBERS, Op, Prefix};
use super::run::{CACHE, Core, LINE, Memory, Shape, write_pixels};

/// Where the chip's registers are, without R15.
const REGS: [Reg; 15] = [10, 11, 12, 13, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 16];
const CTX: Reg = S0;
/// The clock in this slice, less its length: it is over at 0.
const CLOCK: Reg = S1;
/// Z is that it is 0, and S is bit 15. All above is 0.
const RESULT: Reg = 17;
/// 0 or 1.
const CARRY: Reg = 28;
/// Only bit 15 counts.
const OVERFLOW: Reg = 29;
/// Where the RAM's bank is, and when the RAM is free.
const RAM: Reg = 30;
const RAM_FREE: Reg = 31;
/// Which lines the cache has.
const LINES: Reg = 5;
/// The byte at R14.
const ROM_DATA: Reg = 6;

/// How many instructions a block has at most, and how large the memory for blocks is.
const LONGEST: usize = 48;
pub(super) const CODE_BYTES: usize = 1 << 20;
/// Bytes that a block never needs.
const MARGIN: usize = 32 << 10;
const TABLE: usize = 1024;
/// How often the core does what is at a place before it is translated. That takes as long as doing it about 40 times.
const VISITS: u32 = 7;
const MOST_SETTINGS: usize = 250;

/// The flags, as sets.
const F_ZERO: u8 = 1;
const F_SIGN: u8 = 2;
/// Both are of [`RESULT`]. Only MERGE can have it that no number has them.
const F_RESULT: u8 = F_ZERO | F_SIGN;
const F_CARRY: u8 = 4;
const F_OVERFLOW: u8 = 8;
const F_ALL: u8 = 15;

/// Why a block came back, in the low byte. Above it is the link's number, or the prefixes.
const EXIT_LINK: u32 = 0;
const EXIT_SLICE: u32 = 1;
const EXIT_ELSEWHERE: u32 = 2;
const EXIT_STEP: u32 = 3;

/// What blocks have in memory.
#[repr(C)]
struct Context {
    r: [u32; 15],
    clock: u32,
    result: u32,
    carry: u32,
    overflow: u32,
    ram: u32,
    ram_free: u32,
    lines: u32,
    rom_data: u32,
    rom_free: u32,
    /// Where the ROM's bank is, and how far R14 is moved to get its place there.
    rom_at: u32,
    rom_shift: u32,
    rom_bank: u32,
    ram_bank: u32,
    rams: [u32; 2],
    last_ram: u32,
    color: u32,
    drawn: u32,
    /// The line, and the column of 8 pixels, times 8.
    place: u32,
    pixels: [u8; 8],
    setting: u32,
    exit: u32,
    exit_at: u32,
    table: u32,
    helpers: [u32; 2],
    back: u32,
    back_plot: u32,
    /// The ROM's banks.
    banks: [u32; 128],
    // Only for the helpers.
    bank: u8,
    byte: u32,
    shape: Shape,
    memory: (*const u8, usize, *mut u8, usize),
    cache: *mut [u8; CACHE as usize],
}

macro_rules! at {
    ($($field:tt)*) => { offset_of!(Context, $($field)*) as i32 };
}

/// Which register is where in the context.
fn state() -> impl Iterator<Item = (Reg, i32)> {
    let others = [
        (CLOCK, at!(clock)),
        (RESULT, at!(result)),
        (CARRY, at!(carry)),
        (OVERFLOW, at!(overflow)),
        (RAM, at!(ram)),
        (RAM_FREE, at!(ram_free)),
        (LINES, at!(lines)),
        (ROM_DATA, at!(rom_data)),
    ];
    REGS.into_iter().enumerate().map(|(n, reg)| (reg, at!(r) + n as i32 * 4)).chain(others)
}

/// What a helper of Rust can change, or what it needs.
fn for_helpers() -> impl Iterator<Item = (Reg, i32)> {
    state().filter(|&(reg, _)| !matches!(reg, 18..=27))
}

type Helper = unsafe extern "C" fn(*mut Context, u32);
const HELPER_DRAW: usize = 0;
const HELPER_LINE: usize = 1;

/// Writes the pixels that were drawn. The next ones are at another place.
unsafe extern "C" fn draw(context: *mut Context, place: u32) {
    // SAFETY: `Jit::run` gives the context to the blocks, and nobody else uses it or the memory meanwhile.
    let (context, ram) = unsafe {
        let context = &mut *context;
        let (_, _, ram, size) = context.memory;
        (context, core::slice::from_raw_parts_mut(ram, size))
    };
    let drawn = core::mem::take(&mut context.drawn) as u8;
    let from = ((context.place & 0xFF) as u8, (context.place >> 8) as u8);
    context.place = place;
    if drawn != 0 {
        let clock = (context.clock as i32).max(context.ram_free as i32);
        context.clock = clock as u32;
        context.ram_free = (clock + write_pixels(ram, context.shape, from, &context.pixels, drawn, context.byte) as i32) as u32;
    }
}

/// Reads a line of the program into the cache.
unsafe extern "C" fn read_line(context: *mut Context, at: u32) {
    // SAFETY: as in `draw`. The cache is the core's, which `Jit::run` has.
    let (context, rom, cache) = unsafe {
        let context = &mut *context;
        let ((rom, size, ..), cache) = (context.memory, context.cache);
        (context, core::slice::from_raw_parts(rom, size), &mut *cache)
    };
    let start = at as u16 & !(LINE - 1);
    let memory = Memory { rom, ram: &mut [], byte: context.byte };
    for at in start..=start | (LINE - 1) {
        cache[usize::from(at % CACHE)] = memory.code(context.bank, at);
    }
    context.lines |= 1 << (start % CACHE / LINE);
    context.clock = context.clock.wrapping_add(u32::from(LINE) * context.byte);
}

const HELPERS: [Helper; 2] = [draw, read_line];

/// What the chip was set to, as far as blocks depend on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Setting {
    bank: u8,
    cache_base: u16,
    options: u8,
    mode: u8,
    is_fast: bool,
    multiplies_fast: bool,
    /// Which bits of an address the RAM has.
    ram_mask: u16,
}

impl Setting {
    fn cycle(self) -> u32 {
        if self.is_fast { 1 } else { 2 }
    }

    fn byte(self) -> u32 {
        if self.is_fast { 5 } else { 6 }
    }

    const fn has_line(self, at: u16) -> bool {
        at.wrapping_sub(self.cache_base) < CACHE
    }

    /// How long the program's bytes take there.
    fn code_byte(self, at: u16) -> u32 {
        if self.has_line(at) { self.cycle() } else { self.byte() }
    }

    fn multiply(self, slow: u32, fast: u32) -> u32 {
        self.cycle() * if self.multiplies_fast || self.is_fast { fast } else { slow }
    }
}

/// A jump from one block to another one.
struct Link {
    /// Where it is in the code's memory.
    offset: usize,
    target: u32,
}

/// The routines that all blocks have.
#[derive(Clone, Copy, Default)]
struct Routines {
    enter: u32,
    exit: u32,
    call: u32,
    elsewhere: u32,
}

pub(crate) struct Jit {
    code: Box<dyn CodeMemory>,
    context: Box<Context>,
    /// How much of the code's memory is used, and how much of it stays when all blocks go.
    used: usize,
    kept: usize,
    routines: Routines,
    /// Where the blocks begin, by the number of their setting and their address, or how often the program came there
    /// before it has one.
    blocks: BTreeMap<u32, u32>,
    /// The same for jumps to an address in a register: a key, and where that block is.
    table: Box<[[u32; 2]; TABLE]>,
    links: Vec<Link>,
    /// The settings, and where their routines to draw a pixel are.
    settings: Vec<(Setting, u32)>,
    /// The number of the last one. The next is mostly the same.
    last: usize,
    asm: Asm,
    words: Vec<u32>,
    #[cfg(not(target_arch = "riscv32"))]
    emu: kameno_gba::jit::emu::Emu,
    /// How many blocks were made since [`Jit::take_made`].
    made: u32,
}

// SAFETY: its pointers are only used while `run` has what they point to.
unsafe impl Send for Jit {}

impl core::fmt::Debug for Jit {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{} blocks", self.blocks.len())
    }
}

const NO_BLOCK: [u32; 2] = [u32::MAX, 0];

const fn key(setting: usize, at: u16) -> u32 {
    (setting as u32) << 16 | at as u32
}

impl Jit {
    pub(crate) fn new(code: Box<dyn CodeMemory>) -> Self {
        // SAFETY: numbers, and pointers that are not used before they are set.
        let context = unsafe { Box::<Context>::new_zeroed().assume_init() };
        let mut jit = Self {
            code,
            context,
            used: 0,
            kept: 0,
            routines: Routines::default(),
            blocks: BTreeMap::new(),
            table: Box::new([NO_BLOCK; TABLE]),
            links: Vec::new(),
            settings: Vec::new(),
            last: 0,
            made: 0,
            asm: Asm::new(),
            words: Vec::new(),
            #[cfg(not(target_arch = "riscv32"))]
            emu: kameno_gba::jit::emu::Emu::new(),
        };
        jit.make_routines();
        jit.kept = jit.used;
        jit
    }

    /// How many blocks there are.
    #[cfg(test)]
    pub(super) fn count(&self) -> usize {
        self.blocks.values().filter(|&&block| block > VISITS).count()
    }

    fn forget_blocks(&mut self) {
        self.used = self.kept;
        self.blocks.clear();
        self.table.fill(NO_BLOCK);
        self.links.clear();
        self.settings.clear();
    }

    /// Puts what the assembler has into the memory. Gives where it is, or `None` if a branch was too far.
    fn place(&mut self) -> Option<u32> {
        let at = self.code.exec_address(self.used);
        self.asm.finish(at, &mut self.words)?;
        let calls: Vec<_> = self.asm.call_sites().collect();
        if !rv::relocate(&mut self.words, &calls, at) {
            return None;
        }
        Some(at)
    }

    /// Makes what was placed run.
    fn publish(&mut self) {
        self.code.write(self.used, &self.words);
        self.code.publish(self.used, self.words.len() * 4);
        // Blocks begin at a line of the processor's cache.
        self.used += (self.words.len() * 4).next_multiple_of(64);
    }

    fn make_routines(&mut self) {
        let mut make = |build: &dyn Fn(&mut Asm)| {
            self.asm.clear();
            build(&mut self.asm);
            let at = self.place().unwrap_or(0);
            self.publish();
            at
        };
        let saved = [RA, S0, S1].into_iter().chain(18..=27);
        // enter(context, block)
        let enter = make(&|asm| {
            asm.emit(rv::addi(SP, SP, -64));
            for (n, reg) in saved.clone().enumerate() {
                asm.emit(rv::sw(reg, SP, n as i32 * 4));
            }
            asm.mv(CTX, rv::A0);
            asm.mv(T0, rv::A1);
            for (reg, at) in state() {
                asm.emit(rv::lw(reg, CTX, at));
            }
            asm.emit(rv::jalr(ZERO, T0, 0));
        });
        // An address in T0, and why in T1.
        let exit = make(&|asm| {
            asm.emit(rv::sw(T0, CTX, at!(exit_at)));
            asm.emit(rv::sw(T1, CTX, at!(exit)));
            for (reg, at) in state() {
                asm.emit(rv::sw(reg, CTX, at));
            }
            for (n, reg) in saved.clone().enumerate() {
                asm.emit(rv::lw(reg, SP, n as i32 * 4));
            }
            asm.emit(rv::addi(SP, SP, 64));
            asm.emit(rv::jalr(ZERO, RA, 0));
        });
        // A helper in T2, and its number in T0.
        let call = make(&|asm| {
            for (reg, at) in for_helpers() {
                asm.emit(rv::sw(reg, CTX, at));
            }
            asm.emit(rv::sw(RA, CTX, at!(back)));
            asm.mv(rv::A0, CTX);
            asm.mv(rv::A1, T0);
            asm.emit(rv::jalr(RA, T2, 0));
            asm.emit(rv::lw(RA, CTX, at!(back)));
            for (reg, at) in for_helpers() {
                asm.emit(rv::lw(reg, CTX, at));
            }
            asm.emit(rv::jalr(ZERO, RA, 0));
        });
        // Goes to the block at the address in T0.
        let elsewhere = make(&|asm| {
            let (over, missing) = (asm.label(), asm.label());
            asm.branch(Cond::Ge, CLOCK, ZERO, over);
            asm.emit(rv::lw(T1, CTX, at!(setting)));
            asm.emit(rv::slli(T1, T1, 16));
            asm.emit(rv::or(T1, T1, T0));
            asm.emit(rv::andi(T2, T0, TABLE as i32 - 1));
            asm.emit(rv::slli(T2, T2, 3));
            asm.emit(rv::lw(RA, CTX, at!(table)));
            asm.emit(rv::add(T2, T2, RA));
            asm.emit(rv::lw(RA, T2, 0));
            asm.branch(Cond::Ne, RA, T1, missing);
            asm.emit(rv::lw(T2, T2, 4));
            asm.emit(rv::jalr(ZERO, T2, 0));
            asm.bind(over);
            asm.li(T1, EXIT_SLICE);
            asm.near(ZERO, exit);
            asm.bind(missing);
            asm.li(T1, EXIT_ELSEWHERE);
            asm.near(ZERO, exit);
        });
        self.routines = Routines { enter, exit, call, elsewhere };
    }

    /// Whether a place has no block yet and the program was seldom there. Much of it only runs a few times.
    fn is_new(&mut self, key: u32) -> bool {
        let visits = self.blocks.entry(key).or_insert(0);
        let is_new = *visits < VISITS;
        if is_new {
            *visits += 1;
        }
        is_new
    }

    /// How many blocks were made since the last time.
    pub(super) fn take_made(&mut self) -> u32 {
        core::mem::take(&mut self.made)
    }

    /// Where a block is, if there is one.
    fn known(&self, key: u32) -> Option<u32> {
        self.blocks.get(&key).copied().filter(|&block| block > VISITS)
    }

    /// The number of a setting.
    fn setting(&mut self, setting: Setting) -> usize {
        if self.settings.get(self.last).is_some_and(|last| last.0 == setting) {
            return self.last;
        }
        if let Some(number) = self.settings.iter().position(|known| known.0 == setting) {
            self.last = number;
            return number;
        }
        let same = |known: &(Setting, u32)| known.0 == Setting { cache_base: known.0.cache_base, ..setting };
        if let Some(other) = self.settings.iter().position(same) {
            return self.setting_like(setting, other);
        }
        self.asm.clear();
        emit_plot(&mut self.asm, setting, self.routines.call);
        let at = self.place().unwrap_or(0);
        self.publish();
        self.settings.push((setting, at));
        self.settings.len() - 1
    }

    /// The number of a setting that only has another cache than the one with this number.
    fn setting_like(&mut self, setting: Setting, other: usize) -> usize {
        if let Some(number) = self.settings.iter().position(|known| known.0 == setting) {
            return number;
        }
        self.settings.push((setting, self.settings[other].1));
        self.settings.len() - 1
    }

    /// The block at an address.
    fn block(&mut self, number: usize, at: u16, memory: &Memory<'_>, r: &[u32; 15]) -> u32 {
        let key = key(number, at);
        if let Some(block) = self.known(key) {
            return block;
        }
        let mut longest = LONGEST;
        let (block, links) = loop {
            let links = Translator::new(self, number, memory, r).translate(at, longest);
            match self.place() {
                Some(block) => break (block, links),
                None => longest /= 2,
            }
        };
        self.made += 1;
        self.blocks.insert(key, block);
        self.table[usize::from(at) % TABLE] = [key, block];
        for (word, link) in links.into_iter().zip(self.links.len()..) {
            let word = word.map_position(&self.asm);
            let offset = self.used + word.offset * 4;
            // The others are made when the program comes there.
            if let Some(target) = self.known(word.target) {
                let distance = target.wrapping_sub(self.code.exec_address(offset)) as i32;
                self.words[word.offset] = rv::jal(ZERO, distance);
            }
            debug_assert_eq!(link, self.links.len());
            self.links.push(Link { offset, target: word.target });
        }
        self.publish();
        block
    }

    /// Runs the program from an address where an instruction begins, up to about `slice` clocks, or up to an instruction
    /// that the core has to do. The core goes on there. `true` is that it is best to do so up to a jump, as the program
    /// was seldom there.
    pub(super) fn run(
        &mut self,
        core: &mut Core,
        result: u32,
        memory: &mut Memory<'_>,
        slice: u32,
        multiplies_fast: bool,
    ) -> bool {
        if self.used + MARGIN * 2 > self.code.capacity() || self.settings.len() > MOST_SETTINGS {
            self.forget_blocks();
        }
        let size = memory.ram.len();
        let mut number = self.setting(Setting {
            bank: core.bank,
            cache_base: core.cache_base,
            options: core.options,
            mode: core.mode,
            is_fast: core.fast,
            multiplies_fast,
            ram_mask: (size - 1).min(0xFFFF) as u16,
        });
        let mut at = core.r[15].wrapping_sub(1);
        if self.is_new(key(number, at)) {
            return true;
        }
        let context = &mut *self.context;
        for (to, from) in context.r.iter_mut().zip(core.r) {
            *to = from.into();
        }
        context.clock = core.clock.wrapping_sub(slice);
        context.ram_free = core.ram_free.wrapping_sub(slice);
        context.rom_free = core.rom_free.wrapping_sub(slice);
        context.result = result;
        context.carry = core.carry.into();
        context.overflow = u32::from(core.overflow) << 15;
        context.lines = core.lines;
        context.rom_data = core.rom_data.into();
        context.color = core.color.into();
        context.drawn = core.drawn.into();
        context.place = u32::from(core.place.1) << 8 | u32::from(core.place.0);
        context.pixels = core.pixels;
        context.bank = core.bank;
        context.byte = memory.byte;
        context.shape = core.shape();
        context.cache = &raw mut core.cache;
        self.bind(memory);
        let (rom, ram) = self.addresses(memory);
        let context = &mut *self.context;
        for (bank, to) in context.rams.iter_mut().enumerate() {
            *to = ram + ((bank << 16) % size) as u32;
        }
        if context.banks[0] != rom {
            for (bank, to) in context.banks.iter_mut().enumerate() {
                let at = if bank < 0x40 { bank << 15 } else { (bank & 0x1F) << 16 };
                *to = rom + (at % memory.rom.len()) as u32;
            }
        }
        context.ram_bank = core.ram_bank.into();
        context.ram = context.rams[usize::from(core.ram_bank & 1)];
        context.last_ram = ram + core.last_ram % size as u32;
        context.rom_bank = core.rom_bank.into();
        context.rom_at = context.banks[usize::from(core.rom_bank & 0x7F)];
        context.rom_shift = if core.rom_bank & 0x40 == 0 { 17 } else { 16 };

        let mut is_new = false;
        let prefix = loop {
            let r = self.context.r;
            let block = self.block(number, at, memory, &r);
            self.context.setting = number as u32;
            self.enter(block);
            let exit = self.context.exit;
            at = self.context.exit_at as u16;
            number = self.context.setting as usize;
            if self.used + MARGIN > self.code.capacity() || self.settings.len() > MOST_SETTINGS {
                break if exit & 0xFF == EXIT_STEP { exit >> 8 } else { 0 };
            }
            match exit & 0xFF {
                EXIT_LINK | EXIT_ELSEWHERE if self.is_new(key(number, at)) => {
                    is_new = true;
                    break 0;
                }
                EXIT_LINK => {
                    let r = self.context.r;
                    let block = self.block(number, at, memory, &r);
                    if let Some(link) = self.links.get(exit as usize >> 8) {
                        debug_assert_eq!(link.target, key(number, at));
                        let distance = block.wrapping_sub(self.code.exec_address(link.offset)) as i32;
                        self.code.write(link.offset, &[rv::jal(ZERO, distance)]);
                        self.code.publish(link.offset, 4);
                    }
                }
                EXIT_ELSEWHERE => {
                    let known = self.known(key(number, at));
                    if let Some(block) = known {
                        self.table[usize::from(at) % TABLE] = [key(number, at), block];
                    }
                }
                EXIT_SLICE => break 0,
                _ => break exit >> 8,
            }
        };

        self.last = number;
        let context = &*self.context;
        for (to, from) in core.r.iter_mut().zip(context.r) {
            *to = from as u16;
        }
        core.r[15] = at.wrapping_add(1);
        core.clock = context.clock.wrapping_add(slice);
        core.ram_free = context.ram_free.wrapping_add(slice);
        core.rom_free = context.rom_free.wrapping_add(slice);
        core.set_result(context.result);
        core.carry = context.carry != 0;
        core.overflow = context.overflow & 0x8000 != 0;
        core.lines = context.lines;
        core.rom_data = context.rom_data as u8;
        core.color = context.color as u8;
        core.drawn = context.drawn as u8;
        core.place = (context.place as u8, (context.place >> 8) as u8);
        core.pixels = context.pixels;
        core.cache_base = self.settings.get(number).map_or(core.cache_base, |setting| setting.0.cache_base);
        core.rom_bank = context.rom_bank as u8;
        core.ram_bank = context.ram_bank as u8;
        core.last_ram = context.last_ram - ram;
        core.go_on_at(memory, at, Prefix::unpacked(prefix));
        is_new
    }

    /// Tells the helpers and the blocks where the memory is.
    fn bind(&mut self, memory: &mut Memory<'_>) {
        self.context.memory = (memory.rom.as_ptr(), memory.rom.len(), memory.ram.as_mut_ptr(), memory.ram.len());
        #[cfg(target_arch = "riscv32")]
        {
            self.context.table = self.table.as_ptr() as u32;
            self.context.helpers = HELPERS.map(|helper| helper as usize as u32);
        }
        #[cfg(not(target_arch = "riscv32"))]
        {
            use kameno_gba::jit::emu;
            self.context.table = emu::HASH_BASE;
            self.context.helpers = core::array::from_fn(|n| emu::HELPER_BASE + n as u32 * 16);
            let (rom, rom_size, ram, ram_size) = self.context.memory;
            self.emu.map(emu::CTX_BASE, (&raw mut *self.context).cast(), size_of::<Context>());
            self.emu.map(emu::HASH_BASE, self.table.as_mut_ptr().cast(), TABLE * 8);
            self.emu.map(emu::ROM_BASE, rom.cast_mut(), rom_size);
            self.emu.map(emu::EWRAM_BASE, ram, ram_size);
            self.emu.map(emu::CODE_BASE, self.code.host_ptr(), self.code.capacity());
        }
    }

    /// Where the ROM and the RAM are for the blocks.
    fn addresses(&self, memory: &Memory<'_>) -> (u32, u32) {
        if cfg!(target_arch = "riscv32") {
            (memory.rom.as_ptr() as usize as u32, memory.ram.as_ptr() as usize as u32)
        } else {
            // What the emulator has there.
            (0x4000_0000, 0x3000_0000)
        }
    }

    fn enter(&mut self, block: u32) {
        #[cfg(target_arch = "riscv32")]
        {
            self.code.prepare_execute();
            // SAFETY: the routine was made for this, and returns by EXIT. Blocks only use the context and what `run`
            // told them there: the ROM, the RAM within its size, and the table.
            unsafe {
                let enter: extern "C" fn(*mut Context, u32) = core::mem::transmute(self.routines.enter as usize);
                enter(&raw mut *self.context, block);
            }
        }
        #[cfg(not(target_arch = "riscv32"))]
        {
            use kameno_gba::jit::{JitCtx, emu, runtime};
            /// The helpers get the context that `call` has, whatever it is.
            unsafe extern "C" fn pass<const N: usize>(context: *mut JitCtx, number: u32, _: u32, _: u32) -> u64 {
                // SAFETY: it is `enter`'s.
                unsafe { HELPERS[N](context.cast(), number) };
                0
            }
            const PASSED: [runtime::Helper; 2] = [pass::<HELPER_DRAW>, pass::<HELPER_LINE>];
            let context = &raw mut *self.context;
            // SAFETY: `bind` has mapped the memory that `run` borrows.
            unsafe { self.emu.call(self.routines.enter, &[emu::CTX_BASE, block], context.cast(), &PASSED) };
        }
    }
}

/// Calls a helper with the number in T0.
fn emit_call(asm: &mut Asm, helper: usize, call: u32) {
    asm.emit(rv::lw(T2, CTX, at!(helpers) + helper as i32 * 4));
    asm.near(RA, call);
}

/// The routine that draws a pixel at R1 and R2, and moves R1 on.
fn emit_plot(asm: &mut Asm, setting: Setting, call: u32) {
    const PLACE: i32 = at!(place);
    let (x, y) = (REGS[1], REGS[2]);
    let is_deep = setting.mode & 3 == 3;
    let (end, moved, drawn, full) = (asm.label(), asm.label(), asm.label(), asm.label());
    let color = |asm: &mut Asm| {
        asm.emit(rv::lw(T0, CTX, at!(color)));
        if !is_deep {
            if setting.options & 2 != 0 {
                // The other half of the colour in every second pixel, as on a chessboard.
                asm.emit(rv::xor(T1, x, y));
                asm.emit(rv::andi(T1, T1, 1));
                asm.emit(rv::slli(T1, T1, 2));
                asm.emit(rv::srl(T0, T0, T1));
            }
            asm.emit(rv::andi(T0, T0, 0x0F));
        }
    };
    if setting.options & 1 == 0 {
        // Not a colour that is not seen.
        let seen = match setting.mode & 3 {
            0 => 0x03,
            3 if setting.options & 8 == 0 => 0xFF,
            _ => 0x0F,
        };
        color(asm);
        asm.emit(rv::andi(T0, T0, seen));
        asm.branch(Cond::Eq, T0, ZERO, end);
    }
    asm.emit(rv::andi(T0, x, 0xF8));
    asm.emit(rv::slli(T1, y, 24));
    asm.emit(rv::srli(T1, T1, 16));
    asm.emit(rv::or(T0, T0, T1));
    asm.emit(rv::lw(T1, CTX, PLACE));
    asm.branch(Cond::Ne, T0, T1, moved);
    asm.bind(drawn);
    color(asm);
    asm.emit(rv::andi(T1, x, 7));
    asm.emit(rv::add(T2, CTX, T1));
    asm.emit(rv::sb(T0, T2, at!(pixels)));
    asm.li(T0, 0x80);
    asm.emit(rv::srl(T0, T0, T1));
    asm.emit(rv::lw(T1, CTX, at!(drawn)));
    asm.emit(rv::or(T1, T1, T0));
    asm.emit(rv::sw(T1, CTX, at!(drawn)));
    asm.li(T0, 0xFF);
    asm.branch(Cond::Eq, T1, T0, full);
    asm.bind(end);
    asm.emit(rv::addi(x, x, 1));
    asm.emit(rv::zext_h(x, x));
    asm.emit(rv::jalr(ZERO, RA, 0));
    for (label, back) in [(moved, drawn), (full, end)] {
        asm.bind(label);
        if label == full {
            asm.emit(rv::lw(T0, CTX, PLACE));
        } else {
            // Mostly nothing is there after 8 pixels.
            let waiting = asm.label();
            asm.emit(rv::lw(T1, CTX, at!(drawn)));
            asm.branch(Cond::Ne, T1, ZERO, waiting);
            asm.emit(rv::sw(T0, CTX, PLACE));
            asm.jump(back);
            asm.bind(waiting);
        }
        asm.emit(rv::sw(RA, CTX, at!(back_plot)));
        emit_call(asm, HELPER_DRAW, call);
        asm.emit(rv::lw(RA, CTX, at!(back_plot)));
        asm.jump(back);
    }
}

/// An instruction of a block.
struct Step {
    at: u16,
    op: Op,
    /// The prefixes that it began with, and those that it leaves.
    before: Prefix,
    after: Prefix,
    /// The flags that somebody needs after it.
    live: u8,
}

/// What a jump does when it is done.
#[derive(Clone, Copy, Debug)]
struct Taken {
    /// The instruction behind it.
    slot: Option<Op>,
    /// The first one at its target, if it has prefixes from here, or what is left of the one behind the jump.
    then: Option<Op>,
    /// Where it goes on, but for jumps to an address in a register.
    to: u16,
    /// The prefixes that it takes there. If there is no `then`, only the core can go on.
    prefix: Prefix,
}

/// Code behind the block.
enum Later {
    /// Reads the cache's line of an address.
    Line { at: u16, back: Label },
    OddLoad { to: Reg, back: Label },
    OddStore { from: Reg, back: Label },
    Taken { taken: Taken, pending: u32, setting: usize, register: Option<Reg> },
    Exit { at: u16, why: u32 },
}

/// A jump to a block that may not be there: where it is, and the key of that.
struct Site {
    section: Section,
    index: usize,
    target: u32,
}

struct Placed {
    /// In words.
    offset: usize,
    target: u32,
}

impl Site {
    fn map_position(&self, asm: &Asm) -> Placed {
        Placed { offset: asm.placed(self.section, self.index), target: self.target }
    }
}

struct Translator<'a, 'm> {
    jit: &'a mut Jit,
    memory: &'a Memory<'m>,
    /// The registers as they are at the start.
    r: &'a [u32; 15],
    number: usize,
    setting: Setting,
    /// Clocks that are not in [`CLOCK`].
    pending: u32,
    later: Vec<(Label, Later)>,
    sites: Vec<Site>,
}

impl<'a, 'm> Translator<'a, 'm> {
    fn new(jit: &'a mut Jit, number: usize, memory: &'a Memory<'m>, r: &'a [u32; 15]) -> Self {
        let setting = jit.settings[number].0;
        jit.asm.clear();
        Self { jit, memory, r, number, setting, pending: 0, later: Vec::new(), sites: Vec::new() }
    }

    /// Gives the bytes from an address on.
    fn code(&self) -> impl Fn(u16) -> [u8; 8] + use<'a, 'm> {
        let (memory, bank) = (self.memory, self.setting.bank);
        move |at| memory.codes(bank, at)
    }

    fn emit(&mut self, word: u32) {
        self.jit.asm.emit(word);
    }

    fn later(&mut self, later: Later) -> Label {
        let label = self.jit.asm.label();
        self.later.push((label, later));
        label
    }

    fn translate(mut self, at: u16, longest: usize) -> Vec<Site> {
        let mut steps = self.steps(at, longest);
        // From the end, which flags are needed.
        let mut live = F_ALL;
        for step in steps.iter_mut().rev() {
            if !step.op.kind.is_jump() {
                // Nothing changes for others.
            } else if let Some(taken) = self.taken(step, Some(self.r[13] as u16)) {
                let is_known = !matches!(step.op.kind, Kind::JumpTo | Kind::Loop);
                let there = if is_known { self.live_in(&taken, false) } else { F_ALL };
                live = if matches!(step.op.kind, Kind::Jump | Kind::JumpTo) { there } else { live | there };
            } else {
                live = F_ALL;
            }
            step.live = live;
            live = live & !sets(step.op.kind) | needs(step.op.kind);
        }

        let mut line = None;
        let mut next = at;
        let mut goes_on = true;
        for step in &steps {
            // The lines of the cache that it is in.
            for at in [step.at, step.at.wrapping_add(u16::from(step.op.bytes) - 1)] {
                if self.setting.has_line(at) && line != Some(at / LINE) {
                    line = Some(at / LINE);
                    self.sync();
                    self.emit(rv::bexti(T0, LINES, u32::from(at % CACHE / LINE)));
                    let back = self.jit.asm.label();
                    let missing = self.later(Later::Line { at, back });
                    self.jit.asm.branch(Cond::Eq, T0, ZERO, missing);
                    self.jit.asm.bind(back);
                }
            }
            next = step.at.wrapping_add(step.op.bytes.into());
            let is_done = if step.op.kind.is_jump() {
                self.jump(step)
            } else {
                let is_other =
                    step.op.kind == Kind::Other || step.op.kind == Kind::Merge && step.live & F_RESULT == F_RESULT;
                if !is_other {
                    self.pending += u32::from(step.op.bytes) * self.setting.code_byte(step.at);
                    self.plain(&step.op, step.live);
                    if step.op.kind == Kind::Cache {
                        line = None;
                    }
                }
                !is_other
            };
            if !is_done {
                self.sync();
                let exit = self.later(Later::Exit { at: step.at, why: EXIT_STEP | step.before.packed() << 8 });
                self.jit.asm.jump(exit);
                goes_on = false;
                break;
            }
            goes_on = !matches!(step.op.kind, Kind::Jump | Kind::JumpTo);
        }
        if goes_on {
            self.link(next);
        }

        self.jit.asm.section = Section::Cold;
        while let Some((label, later)) = self.later.pop() {
            self.jit.asm.bind(label);
            self.behind(later);
        }
        self.sites
    }

    /// The instructions of a block.
    fn steps(&self, at: u16, longest: usize) -> Vec<Step> {
        let code = self.code();
        let mut steps: Vec<Step> = Vec::with_capacity(longest);
        let (mut at, mut before) = (at, Prefix::default());
        while steps.len() < longest || before != Prefix::default() {
            let (op, after) = Op::new(at, before, code(at));
            steps.push(Step { at, op, before, after, live: 0 });
            if matches!(op.kind, Kind::Other | Kind::Jump | Kind::JumpTo) {
                break;
            }
            at = at.wrapping_add(op.bytes.into());
            before = after;
        }
        steps
    }

    /// What happens when a jump is done. `loops_to` is where a loop most likely goes. `None` is that only the core can
    /// do it.
    fn taken(&self, step: &Step, loops_to: Option<u16>) -> Option<Taken> {
        let code = self.code();
        let behind = step.at.wrapping_add(step.op.bytes.into());
        let to = match step.op.kind {
            Kind::Loop | Kind::JumpTo => loops_to.unwrap_or(0),
            _ => step.op.value,
        };
        let is_known = step.op.kind != Kind::JumpTo;
        let mut taken = Taken { slot: None, then: None, to, prefix: Prefix::default() };
        let mut prefix = step.after;
        if prefix.take(code(behind)[0]) {
            let (op, _) = Op::new(to, prefix, code(to));
            if is_known && op.kind == Kind::Loop && op.bytes == 1 {
                // It does the same without them, and nothing is left of them.
                return Some(taken);
            }
            if is_known && !op.kind.is_jump() && !matches!(op.kind, Kind::Other | Kind::Cache | Kind::Merge) {
                taken.then = Some(op);
                taken.to = to.wrapping_add(op.bytes.into());
            }
            taken.prefix = prefix;
            return Some(taken);
        }
        let (op, _) = Op::new(behind, prefix, code(behind));
        // IBT and IWT take their number from where the jump goes.
        if prefix == Prefix::default()
            && op.kind == Kind::Number
            && matches!(code(behind)[0], 0xA0..=0xAF | 0xF0..=0xFF)
            && !matches!(step.op.kind, Kind::Loop | Kind::JumpTo)
        {
            let there = code(to);
            let is_word = op.bytes == 3;
            let value = if is_word { u16::from_le_bytes([there[0], there[1]]) } else { there[0] as i8 as u16 };
            taken.then = Some(Op { value, bytes: op.bytes - 1, ..op });
            taken.to = to.wrapping_add(u16::from(op.bytes) - 1);
            return Some(taken);
        }
        let is_simple = op.bytes == 1
            && !op.kind.is_jump()
            && !matches!(op.kind, Kind::Other | Kind::Cache | Kind::Merge | Kind::Number)
            // It would change where a jump goes that was already done.
            && !(step.op.kind == Kind::Loop && op.to == 13 || step.op.kind == Kind::JumpTo && op.to == step.op.n);
        if op.kind != Kind::Nothing {
            taken.slot = Some(op);
        }
        is_simple.then_some(taken)
    }

    /// The flags that somebody needs after a jump, or after the instruction behind it.
    fn live_in(&self, taken: &Taken, is_after_slot: bool) -> u8 {
        if taken.prefix != Prefix::default() && taken.then.is_none() {
            return F_ALL;
        }
        let code = self.code();
        let (mut needed, mut set) = (0, 0);
        let mut look = |kind| {
            needed |= needs(kind) & !set;
            set |= sets(kind);
            // Whether later ones cannot matter.
            needed | set == F_ALL
        };
        for op in [taken.slot.filter(|_| !is_after_slot), taken.then].into_iter().flatten() {
            look(op.kind);
        }
        let mut at = taken.to;
        for _ in 0..12 {
            let (op, after) = Op::new(at, Prefix::default(), code(at));
            if look(op.kind) {
                break;
            }
            at = match op.kind {
                Kind::Jump if after == Prefix::default() && code(at.wrapping_add(op.bytes.into()))[0] == 0x01 => op.value,
                kind if kind.is_jump() || kind == Kind::Other => break,
                _ => at.wrapping_add(op.bytes.into()),
            };
        }
        needed | F_ALL & !set
    }

    /// Puts all clocks into the register.
    fn sync(&mut self) {
        let clocks = core::mem::take(&mut self.pending);
        self.jit.asm.addi_any(CLOCK, CLOCK, clocks as i32, T0);
    }

    /// Goes on at an address, in this setting.
    fn link(&mut self, to: u16) {
        self.sync();
        let over = self.later(Later::Exit { at: to, why: EXIT_SLICE });
        self.jit.asm.branch(Cond::Ge, CLOCK, ZERO, over);
        let number = (self.jit.links.len() + self.sites.len()) as u32;
        let missing = self.later(Later::Exit { at: to, why: EXIT_LINK | number << 8 });
        self.jit.asm.align();
        let (section, index) = self.jit.asm.pos();
        self.sites.push(Site { section, index, target: key(self.number, to) });
        self.jit.asm.jump(missing);
    }

    fn jump(&mut self, step: &Step) -> bool {
        let op = step.op;
        let guess = (op.kind == Kind::Loop).then_some(self.r[13] as u16);
        let Some(taken) = self.taken(step, guess) else { return false };
        self.pending += u32::from(op.bytes) * self.setting.code_byte(step.at);
        // For the byte behind it.
        let behind = self.setting.code_byte(step.at.wrapping_add(op.bytes.into()));
        let later = |this: &Self, register| Later::Taken {
            taken,
            pending: this.pending + behind,
            setting: this.number,
            register,
        };
        let (cond, value) = match op.kind {
            Kind::Jump => {
                self.pending += behind;
                self.go(&taken, None);
                return true;
            }
            Kind::JumpTo => {
                self.pending += behind;
                self.go(&taken, Some(REGS[usize::from(op.n)]));
                return true;
            }
            Kind::Loop => {
                let left = REGS[12];
                self.emit(rv::addi(left, left, -1));
                self.emit(rv::zext_h(left, left));
                if step.live & F_RESULT != 0 {
                    self.jit.asm.mv(RESULT, left);
                }
                (Cond::Ne, left)
            }
            Kind::NotZero => (Cond::Ne, RESULT),
            Kind::Zero => (Cond::Eq, RESULT),
            Kind::Carry => (Cond::Ne, CARRY),
            Kind::NoCarry => (Cond::Eq, CARRY),
            Kind::Minus | Kind::Plus => {
                self.emit(rv::bexti(T0, RESULT, 15));
                (if op.kind == Kind::Minus { Cond::Ne } else { Cond::Eq }, T0)
            }
            Kind::Overflow | Kind::NoOverflow => {
                self.emit(rv::bexti(T0, OVERFLOW, 15));
                (if op.kind == Kind::Overflow { Cond::Ne } else { Cond::Eq }, T0)
            }
            _ => {
                self.emit(rv::xor(T0, RESULT, OVERFLOW));
                self.emit(rv::bexti(T0, T0, 15));
                (if op.kind == Kind::OtherSigns { Cond::Ne } else { Cond::Eq }, T0)
            }
        };
        let register = (op.kind == Kind::Loop).then_some(REGS[13]);
        let later = later(self, register);
        let label = self.later(later);
        self.jit.asm.branch(cond, value, ZERO, label);
        true
    }

    /// The way of a jump that is done. With a register, that has the address.
    fn go(&mut self, taken: &Taken, register: Option<Reg>) {
        let live = if register.is_some() { F_ALL } else { self.live_in(taken, true) };
        if let Some(slot) = &taken.slot {
            self.plain(slot, live);
        }
        let why = EXIT_STEP | taken.prefix.packed() << 8;
        let has_prefix = taken.prefix != Prefix::default();
        if let Some(register) = register {
            self.sync();
            self.jit.asm.mv(T0, register);
            if has_prefix {
                self.jit.asm.li(T1, why);
                self.jit.asm.near(ZERO, self.jit.routines.exit);
            } else {
                self.jit.asm.near(ZERO, self.jit.routines.elsewhere);
            }
        } else if let Some(then) = &taken.then {
            self.pending += u32::from(then.bytes) * self.setting.code_byte(taken.to);
            self.plain(then, F_ALL);
            self.link(taken.to);
        } else if has_prefix {
            self.sync();
            let exit = self.later(Later::Exit { at: taken.to, why });
            self.jit.asm.jump(exit);
        } else {
            self.link(taken.to);
        }
    }

    fn behind(&mut self, later: Later) {
        let asm = &mut self.jit.asm;
        match later {
            Later::Line { at, back } => {
                asm.li(T0, at.into());
                emit_call(asm, HELPER_LINE, self.jit.routines.call);
                asm.jump(back);
            }
            Later::OddLoad { to, back } => {
                asm.emit(rv::lbu(T1, T0, 0));
                asm.emit(rv::xori(T0, T0, 1));
                asm.emit(rv::lbu(T0, T0, 0));
                asm.emit(rv::slli(T0, T0, 8));
                asm.emit(rv::or(to, T0, T1));
                asm.jump(back);
            }
            Later::OddStore { from, back } => {
                asm.emit(rv::sb(from, T0, 0));
                asm.emit(rv::xori(T0, T0, 1));
                asm.emit(rv::srli(T1, from, 8));
                asm.emit(rv::sb(T1, T0, 0));
                asm.jump(back);
            }
            Later::Exit { at, why } => {
                asm.li(T0, at.into());
                asm.li(T1, why);
                asm.near(ZERO, self.jit.routines.exit);
            }
            Later::Taken { taken, pending, setting, register } => {
                (self.pending, self.number, self.setting) = (pending, setting, self.jit.settings[setting].0);
                if let Some(register) = register {
                    let likely = self.r[13];
                    self.jit.asm.li(T0, likely);
                    let there = self.jit.asm.label();
                    self.jit.asm.branch(Cond::Eq, register, T0, there);
                    self.go(&taken, Some(register));
                    self.jit.asm.bind(there);
                    self.pending = pending;
                }
                self.go(&taken, None);
            }
        }
    }

    /// Where the RAM is at an address, in T0. SBK writes there again.
    fn ram_at(&mut self, register: Option<Reg>, value: u16) {
        let mask = self.setting.ram_mask;
        if let Some(register) = register {
            let mut from = register;
            if mask != 0xFFFF {
                let by = (mask as u32).leading_zeros();
                self.emit(rv::slli(T0, register, by));
                self.emit(rv::srli(T0, T0, by));
                from = T0;
            }
            self.emit(rv::add(T0, RAM, from));
        } else {
            self.jit.asm.addi_any(T0, RAM, i32::from(value & mask), T0);
        }
        self.emit(rv::sw(T0, CTX, at!(last_ram)));
    }

    /// Waits until the RAM is free.
    fn wait_for_ram(&mut self) {
        self.sync();
        self.emit(rv::max(CLOCK, CLOCK, RAM_FREE));
    }

    /// A word at an odd address is the other way round. Is this one? `None` is that the program has to look.
    fn if_odd(&mut self, register: Option<Reg>, value: u16, later: impl FnOnce(Label) -> Later) -> Option<Label> {
        if register.is_none() && value & 1 == 0 {
            return None;
        }
        let back = self.jit.asm.label();
        let odd = self.later(later(back));
        self.emit(rv::andi(T1, T0, 1));
        self.jit.asm.branch(Cond::Ne, T1, ZERO, odd);
        Some(back)
    }

    fn load(&mut self, to: u8, register: Option<Reg>, value: u16, is_wide: bool) {
        let to = REGS[usize::from(to)];
        self.ram_at(register, value);
        self.wait_for_ram();
        self.pending += self.setting.byte() * (1 + u32::from(is_wide));
        if is_wide {
            let back = self.if_odd(register, value, |back| Later::OddLoad { to, back });
            self.emit(rv::lhu(to, T0, 0));
            if let Some(back) = back {
                self.jit.asm.bind(back);
            }
        } else {
            self.emit(rv::lbu(to, T0, 0));
        }
    }

    fn store(&mut self, from: Reg, register: Option<Reg>, value: u16, is_wide: bool) {
        self.wait_for_ram();
        self.emit(rv::addi(RAM_FREE, CLOCK, (self.setting.byte() * (1 + u32::from(is_wide))) as i32));
        if is_wide {
            let back = self.if_odd(register, value, |back| Later::OddStore { from, back });
            self.emit(rv::sh(from, T0, 0));
            if let Some(back) = back {
                self.jit.asm.bind(back);
            }
        } else {
            self.emit(rv::sb(from, T0, 0));
        }
    }

    /// Takes the colour in T0.
    fn color(&mut self) {
        let options = self.setting.options;
        if options & 4 != 0 {
            self.emit(rv::srli(T1, T0, 4));
            self.emit(rv::andi(T0, T0, 0xF0));
            self.emit(rv::or(T0, T0, T1));
        }
        if options & 8 != 0 {
            self.emit(rv::lw(T1, CTX, at!(color)));
            self.emit(rv::andi(T1, T1, 0xF0));
            self.emit(rv::andi(T0, T0, 0x0F));
            self.emit(rv::or(T0, T0, T1));
        }
        self.emit(rv::sw(T0, CTX, at!(color)));
    }

    /// Waits until the byte at R14 is there.
    fn wait_for_rom(&mut self) {
        self.sync();
        self.emit(rv::lw(T1, CTX, at!(rom_free)));
        self.emit(rv::max(CLOCK, CLOCK, T1));
    }

    /// Does an instruction that is not a jump. `live` has the flags that somebody needs after it.
    #[allow(clippy::too_many_lines)]
    fn plain(&mut self, op: &Op, live: u8) {
        let Op { kind, from, to, n, value, .. } = *op;
        let register = |n: u8| REGS.get(usize::from(n)).copied();
        let (a, rd) = (register(from).unwrap_or(ZERO), register(to).unwrap_or(ZERO));
        let small = n.checked_sub(NUMBERS).map(i32::from);
        let (has_result, has_carry, has_overflow) =
            (live & F_RESULT != 0, live & F_CARRY != 0, live & F_OVERFLOW != 0);
        // Its other number, in a register.
        macro_rules! b {
            () => {
                if let Some(small) = small {
                    self.emit(rv::addi(T1, ZERO, small));
                    T1
                } else {
                    register(n).unwrap_or(ZERO)
                }
            };
        }
        // After these, the target has the result.
        let mut has_flags = false;
        match kind {
            Kind::Move => self.jit.asm.mv(rd, a),
            Kind::MoveFlags => {
                if has_overflow {
                    self.emit(rv::slli(OVERFLOW, a, 8));
                }
                self.jit.asm.mv(rd, a);
                has_flags = true;
            }
            Kind::Number => self.jit.asm.li(rd, value.into()),
            Kind::Add | Kind::AddCarry => {
                match small {
                    Some(small) if !has_overflow => self.emit(rv::addi(T0, a, small)),
                    _ => {
                        let b = b!();
                        self.emit(rv::add(T0, a, b));
                        if has_overflow {
                            self.emit(rv::xor(T2, a, b));
                        }
                    }
                }
                if kind == Kind::AddCarry {
                    self.emit(rv::add(T0, T0, CARRY));
                }
                if has_overflow {
                    self.emit(rv::xor(OVERFLOW, a, T0));
                    self.emit(rv::andn(OVERFLOW, OVERFLOW, T2));
                }
                if has_carry {
                    self.emit(rv::srli(CARRY, T0, 16));
                }
                self.emit(rv::zext_h(rd, T0));
                has_flags = true;
            }
            Kind::Subtract | Kind::SubtractCarry | Kind::Compare => {
                match small {
                    Some(small) if !has_overflow => self.emit(rv::addi(T0, a, -small)),
                    _ => {
                        let b = b!();
                        self.emit(rv::sub(T0, a, b));
                        if has_overflow {
                            self.emit(rv::xor(T2, a, b));
                        }
                    }
                }
                if kind == Kind::SubtractCarry {
                    self.emit(rv::add(T0, T0, CARRY));
                    self.emit(rv::addi(T0, T0, -1));
                }
                if has_overflow {
                    self.emit(rv::xor(OVERFLOW, a, T0));
                    self.emit(rv::and(OVERFLOW, OVERFLOW, T2));
                }
                if has_carry {
                    self.emit(rv::srli(CARRY, T0, 31));
                    self.emit(rv::xori(CARRY, CARRY, 1));
                }
                if kind == Kind::Compare {
                    if has_result {
                        self.emit(rv::zext_h(RESULT, T0));
                    }
                } else {
                    self.emit(rv::zext_h(rd, T0));
                    has_flags = true;
                }
            }
            Kind::And | Kind::ClearBits | Kind::Or | Kind::OtherBits => {
                self.emit(match (kind, small) {
                    (Kind::And, Some(small)) => rv::andi(rd, a, small),
                    (Kind::ClearBits, Some(small)) => rv::andi(rd, a, !small),
                    (Kind::Or, Some(small)) => rv::ori(rd, a, small),
                    (_, Some(small)) => rv::xori(rd, a, small),
                    (Kind::And, _) => rv::and(rd, a, register(n).unwrap_or(ZERO)),
                    (Kind::ClearBits, _) => rv::andn(rd, a, register(n).unwrap_or(ZERO)),
                    (Kind::Or, _) => rv::or(rd, a, register(n).unwrap_or(ZERO)),
                    (..) => rv::xor(rd, a, register(n).unwrap_or(ZERO)),
                });
                has_flags = true;
            }
            Kind::Not => {
                self.emit(rv::xori(T0, a, -1));
                self.emit(rv::zext_h(rd, T0));
                has_flags = true;
            }
            Kind::Multiply | Kind::MultiplyPlain => {
                self.pending += self.setting.multiply(1, 0);
                let b = b!();
                if kind == Kind::Multiply {
                    self.emit(rv::sext_b(T0, a));
                    self.emit(rv::sext_b(T1, b));
                } else {
                    self.emit(rv::andi(T0, a, 0xFF));
                    self.emit(rv::andi(T1, b, 0xFF));
                }
                self.emit(rv::mul(T0, T0, T1));
                self.emit(rv::zext_h(rd, T0));
                has_flags = true;
            }
            Kind::MultiplyHigh | Kind::MultiplyLong => {
                self.pending += self.setting.multiply(7, 3);
                self.emit(rv::sext_h(T0, a));
                self.emit(rv::sext_h(T1, REGS[6]));
                self.emit(rv::mul(T0, T0, T1));
                if kind == Kind::MultiplyLong {
                    self.emit(rv::zext_h(REGS[4], T0));
                }
                if has_carry {
                    self.emit(rv::bexti(CARRY, T0, 15));
                }
                self.emit(rv::srli(rd, T0, 16));
                has_flags = true;
            }
            Kind::Right | Kind::SignedRight | Kind::Halve => {
                if has_carry {
                    self.emit(rv::andi(CARRY, a, 1));
                }
                if kind == Kind::Right {
                    self.emit(rv::srli(rd, a, 1));
                } else {
                    self.emit(rv::sext_h(T0, a));
                    if kind == Kind::Halve {
                        // -1 gives 0.
                        self.emit(rv::xori(T1, T0, -1));
                        self.emit(rv::sltiu(T1, T1, 1));
                        self.emit(rv::add(T0, T0, T1));
                    }
                    self.emit(rv::srai(T0, T0, 1));
                    self.emit(rv::zext_h(rd, T0));
                }
                has_flags = true;
            }
            Kind::TurnLeft => {
                self.emit(rv::slli(T0, a, 1));
                self.emit(rv::or(T0, T0, CARRY));
                if has_carry {
                    self.emit(rv::srli(CARRY, T0, 16));
                }
                self.emit(rv::zext_h(rd, T0));
                has_flags = true;
            }
            Kind::TurnRight => {
                self.emit(rv::slli(T0, CARRY, 16));
                self.emit(rv::or(T0, T0, a));
                if has_carry {
                    self.emit(rv::andi(CARRY, a, 1));
                }
                self.emit(rv::srli(rd, T0, 1));
                has_flags = true;
            }
            Kind::Swap => {
                self.emit(rv::rev8(T0, a));
                self.emit(rv::srli(rd, T0, 16));
                has_flags = true;
            }
            Kind::SignByte => {
                self.emit(rv::sext_b(T0, a));
                self.emit(rv::zext_h(rd, T0));
                has_flags = true;
            }
            Kind::LowByte | Kind::HighByte => {
                self.emit(if kind == Kind::LowByte { rv::andi(rd, a, 0xFF) } else { rv::srli(rd, a, 8) });
                if has_result {
                    // Its sign is bit 7.
                    self.emit(rv::slli(T0, rd, 8));
                    self.emit(rv::or(RESULT, T0, rd));
                }
            }
            Kind::Merge => {
                self.emit(rv::andi(T0, REGS[7], -256));
                self.emit(rv::srli(T1, REGS[8], 8));
                self.emit(rv::or(rd, T0, T1));
                // Each flag is whether some of the high bits of both bytes are set.
                let any = |this: &mut Self, to: Reg, bits: u32| {
                    this.jit.asm.li(T0, bits);
                    this.emit(rv::and(T0, T0, rd));
                    this.emit(rv::sltu(to, ZERO, T0));
                };
                if live & F_SIGN != 0 {
                    any(self, T1, 0x8080);
                    self.emit(rv::slli(T1, T1, 15));
                    self.emit(rv::ori(RESULT, T1, 1));
                } else if live & F_ZERO != 0 {
                    any(self, RESULT, 0xF0F0);
                    self.emit(rv::xori(RESULT, RESULT, 1));
                }
                if has_carry {
                    any(self, CARRY, 0xE0E0);
                }
                if has_overflow {
                    any(self, OVERFLOW, 0xC0C0);
                    self.emit(rv::slli(OVERFLOW, OVERFLOW, 15));
                }
            }
            Kind::Up | Kind::Down => {
                self.emit(rv::addi(rd, rd, if kind == Kind::Up { 1 } else { -1 }));
                self.emit(rv::zext_h(rd, rd));
                has_flags = true;
            }
            Kind::LoadWord | Kind::LoadByte => self.load(to, register(n), 0, kind == Kind::LoadWord),
            Kind::LoadAt => self.load(to, None, value, true),
            Kind::StoreWord | Kind::StoreByte => {
                self.ram_at(register(n), 0);
                self.store(a, register(n), 0, kind == Kind::StoreWord);
            }
            Kind::StoreAt => {
                self.ram_at(None, value);
                self.store(a, None, value, true);
            }
            Kind::StoreAgain => {
                self.emit(rv::lw(T0, CTX, at!(last_ram)));
                self.store(a, Some(T0), 0, true);
            }
            Kind::Plot => {
                self.sync();
                let plot = self.jit.settings[self.number].1;
                self.jit.asm.near(RA, plot);
            }
            Kind::Color => {
                self.emit(rv::andi(T0, a, 0xFF));
                self.color();
            }
            Kind::ColorFromRom => {
                self.wait_for_rom();
                self.jit.asm.mv(T0, ROM_DATA);
                self.color();
            }
            Kind::RomByte | Kind::RomHigh | Kind::RomLow | Kind::RomSigned => {
                self.wait_for_rom();
                match kind {
                    Kind::RomByte => self.jit.asm.mv(rd, ROM_DATA),
                    Kind::RomHigh => {
                        self.emit(rv::andi(T0, a, 0xFF));
                        self.emit(rv::slli(T1, ROM_DATA, 8));
                        self.emit(rv::or(rd, T0, T1));
                    }
                    Kind::RomLow => {
                        self.emit(rv::andi(T0, a, -256));
                        self.emit(rv::or(rd, T0, ROM_DATA));
                    }
                    _ => {
                        self.emit(rv::sext_b(T0, ROM_DATA));
                        self.emit(rv::zext_h(rd, T0));
                    }
                }
            }
            Kind::RomBank => {
                self.emit(rv::andi(T0, a, 0x7F));
                self.emit(rv::sw(T0, CTX, at!(rom_bank)));
                self.emit(rv::sh2add(T1, T0, CTX));
                self.emit(rv::lw(T1, T1, at!(banks)));
                self.emit(rv::sw(T1, CTX, at!(rom_at)));
                self.emit(rv::srli(T0, T0, 6));
                self.emit(rv::xori(T0, T0, 17));
                self.emit(rv::sw(T0, CTX, at!(rom_shift)));
            }
            Kind::RamBank => {
                self.wait_for_ram();
                self.emit(rv::andi(T0, a, 1));
                self.emit(rv::sw(T0, CTX, at!(ram_bank)));
                self.emit(rv::sh2add(T0, T0, CTX));
                self.emit(rv::lw(RAM, T0, at!(rams)));
            }
            Kind::Cache => {
                let base = value & !(LINE - 1);
                if base != self.setting.cache_base {
                    // The rest of the block is for another setting.
                    self.setting.cache_base = base;
                    self.number = self.jit.setting_like(self.setting, self.number);
                    self.jit.asm.li(LINES, 0);
                    self.jit.asm.li(T0, self.number as u32);
                    self.emit(rv::sw(T0, CTX, at!(setting)));
                }
            }
            _ => {}
        }
        if has_flags && has_result {
            self.jit.asm.mv(RESULT, rd);
        }
        if to == 14 && writes(kind) {
            // The chip reads what is there, with the bank of now.
            self.emit(rv::lw(T0, CTX, at!(rom_shift)));
            self.emit(rv::sll(T1, REGS[14], T0));
            self.emit(rv::srl(T1, T1, T0));
            self.emit(rv::lw(T0, CTX, at!(rom_at)));
            self.emit(rv::add(T0, T0, T1));
            self.emit(rv::lbu(ROM_DATA, T0, 0));
            self.emit(rv::addi(T0, CLOCK, (self.pending + self.setting.byte()) as i32));
            self.emit(rv::sw(T0, CTX, at!(rom_free)));
        }
    }
}

/// The flags that an instruction needs, and those that it sets.
const fn needs(kind: Kind) -> u8 {
    match kind {
        Kind::Other => F_ALL,
        Kind::AddCarry | Kind::SubtractCarry | Kind::TurnLeft | Kind::TurnRight | Kind::Carry | Kind::NoCarry => F_CARRY,
        Kind::NotZero | Kind::Zero => F_ZERO,
        Kind::Plus | Kind::Minus => F_SIGN,
        Kind::Overflow | Kind::NoOverflow => F_OVERFLOW,
        Kind::SameSigns | Kind::OtherSigns => F_SIGN | F_OVERFLOW,
        _ => 0,
    }
}

const fn sets(kind: Kind) -> u8 {
    match kind {
        Kind::Add | Kind::AddCarry | Kind::Subtract | Kind::SubtractCarry | Kind::Compare | Kind::Merge => F_ALL,
        Kind::MoveFlags => F_RESULT | F_OVERFLOW,
        Kind::MultiplyHigh
        | Kind::MultiplyLong
        | Kind::Right
        | Kind::SignedRight
        | Kind::Halve
        | Kind::TurnLeft
        | Kind::TurnRight => F_RESULT | F_CARRY,
        Kind::And
        | Kind::ClearBits
        | Kind::Or
        | Kind::OtherBits
        | Kind::Not
        | Kind::Multiply
        | Kind::MultiplyPlain
        | Kind::Swap
        | Kind::SignByte
        | Kind::LowByte
        | Kind::HighByte
        | Kind::Up
        | Kind::Down
        | Kind::Loop => F_RESULT,
        _ => 0,
    }
}

/// Whether it changes its target.
const fn writes(kind: Kind) -> bool {
    !kind.is_jump()
        && !matches!(
            kind,
            Kind::Nothing
                | Kind::Compare
                | Kind::StoreWord
                | Kind::StoreByte
                | Kind::StoreAt
                | Kind::StoreAgain
                | Kind::Plot
                | Kind::Color
                | Kind::ColorFromRom
                | Kind::RomBank
                | Kind::RamBank
                | Kind::Cache
        )
}
