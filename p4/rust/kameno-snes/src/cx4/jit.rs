/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Translates the chip's programs to RISC-V, with the GBA translator's assembler: a page of 256 instructions at a
//! time, each of which can be jumped to. It does the same as [`Cx4::run_page`](super::Cx4).
//!
//! The time is only counted where a program does not just go on: a register has it less the place in the page.
//!
//! On a PC, the GBA translator's emulator of a RISC-V runs the pages, for tests.

#![allow(unsafe_code)]

use alloc::{boxed::Box, vec::Vec};
use core::mem::offset_of;

use kameno_gba::jit::code::CodeMemory;
use kameno_gba::jit::rv::{self, Asm, Cond, Label, RA, Reg, S0, S1, SP, T0, T1, T2, ZERO};

use super::name::*;
use super::program::{Kind, Op, SMALL};
use super::tables::TABLES;
use super::{BYTE, CONSTANTS, JUMP, MOST_CYCLES, PAGES, Place, RAM_BYTES, TOP, WORD};

const CTX: Reg = S0;
/// The cycles, less where the program is in the page and less [`MOST_CYCLES`].
const TIME: Reg = S1;
const ACC: Reg = 10;
const RAM: Reg = 11;
const MASK: Reg = 12;
/// 0 or 1.
const CARRY: Reg = 16;
const RESULT: Reg = 17;
/// The places that programs use most.
const PLACES: [(usize, Reg); 17] = [
    (PRODUCT_HIGH, 13),
    (PRODUCT_LOW, 18),
    (CARTRIDGE_DATA, 19),
    (RAM_DATA, 20),
    (CARTRIDGE_AT, 21),
    (RAM_AT, 22),
    (R, 23),
    (R + 1, 24),
    (R + 2, 25),
    (R + 3, 26),
    (R + 4, 27),
    (R + 6, 28),
    (R + 7, 29),
    (R + 8, 30),
    (R + 13, 31),
    (R + 14, 5),
    (R + 15, 6),
];

/// How large the memory for the code is, and what a page never needs.
pub(super) const CODE_BYTES: usize = 512 << 10;
const MARGIN: usize = 24 << 10;

/// Why the code came back.
const EXIT_DONE: u32 = 0;
/// It goes on at a page that is not there.
const EXIT_PAGE: u32 = 1;
/// It needs a byte of the cartridge that is behind the ROM's end, where that repeats.
const EXIT_CARTRIDGE: u32 = 2;

/// What pages have in memory.
#[repr(C)]
struct Context {
    /// Those with a register are only here meanwhile.
    places: [u32; 0x80],
    time: u32,
    result: u32,
    carry: u32,
    ram: u32,
    mask: u32,
    rom: u32,
    rom_bytes: u32,
    page: u32,
    calls: [u32; 8],
    depth: u32,
    /// Which pages `entries` has, and where that is.
    pages: [u32; PAGES],
    entries: u32,
    exit: u32,
    exit_at: u32,
    tables: [u32; 1024],
}

macro_rules! at {
    ($field:ident) => {
        offset_of!(Context, $field) as i32
    };
}

/// Which register is where in the context.
fn state() -> impl Iterator<Item = (Reg, i32)> {
    let others = [(ACC, 0), (TIME, at!(time)), (RESULT, at!(result)), (CARRY, at!(carry)), (RAM, at!(ram)), (MASK, at!(mask))];
    PLACES.into_iter().map(|(place, reg)| (reg, place as i32 * 4)).chain(others)
}

/// A page of the program in the ROM, and where the code of its instructions is.
struct Page {
    at: usize,
    number: u16,
    entries: Box<[u32; 256]>,
}

pub(super) struct Jit {
    code: Box<dyn CodeMemory>,
    context: Box<Context>,
    /// By the low bits of a page's number, and the place in the page.
    entries: Box<[[u32; 256]; PAGES]>,
    /// The program that `entries` are of.
    base: usize,
    used: usize,
    kept: usize,
    enter: u32,
    exit: u32,
    /// Goes on at the place in T0.
    go: u32,
    pages: Vec<Page>,
    asm: Asm,
    words: Vec<u32>,
    #[cfg(not(target_arch = "riscv32"))]
    emu: kameno_gba::jit::emu::Emu,
}

// SAFETY: it has no pointers but the context's numbers.
unsafe impl Send for Jit {}

impl Jit {
    pub(super) fn new(code: Box<dyn CodeMemory>) -> Self {
        // SAFETY: they are numbers.
        let mut context = unsafe { Box::<Context>::new_zeroed().assume_init() };
        context.tables = TABLES;
        context.places[NUMBERS..R].copy_from_slice(&CONSTANTS);
        context.mask = WORD;
        let mut jit = Self {
            code,
            context,
            // SAFETY: as above.
            entries: unsafe { Box::new_zeroed().assume_init() },
            base: usize::MAX,
            used: 0,
            kept: 0,
            enter: 0,
            exit: 0,
            go: 0,
            pages: Vec::new(),
            asm: Asm::new(),
            words: Vec::new(),
            #[cfg(not(target_arch = "riscv32"))]
            emu: kameno_gba::jit::emu::Emu::new(),
        };
        jit.make_routines();
        jit.kept = jit.used;
        jit
    }

    /// Puts what the assembler has into the memory, and says where.
    fn publish(&mut self) -> u32 {
        let at = self.code.exec_address(self.used);
        let is_right = self.asm.finish(at, &mut self.words).is_some() && {
            let calls: Vec<_> = self.asm.call_sites().collect();
            rv::relocate(&mut self.words, &calls, at)
        };
        // No branch is far: they only leave out what one instruction does.
        debug_assert!(is_right);
        self.code.write(self.used, &self.words);
        self.code.publish(self.used, self.words.len() * 4);
        // Pages begin at a line of the processor's cache.
        self.used += (self.words.len() * 4).next_multiple_of(64);
        at
    }

    fn make_routines(&mut self) {
        let saved = [RA, S0, S1].into_iter().chain(18..=27);
        // enter(context, code)
        let asm = &mut self.asm;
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
        self.enter = self.publish();

        // A place in T0, and why in T1.
        let asm = &mut self.asm;
        asm.clear();
        asm.emit(rv::sw(T0, CTX, at!(exit_at)));
        asm.emit(rv::sw(T1, CTX, at!(exit)));
        for (reg, at) in state() {
            asm.emit(rv::sw(reg, CTX, at));
        }
        for (n, reg) in saved.enumerate() {
            asm.emit(rv::lw(reg, SP, n as i32 * 4));
        }
        asm.emit(rv::addi(SP, SP, 64));
        asm.emit(rv::jalr(ZERO, RA, 0));
        self.exit = self.publish();

        let asm = &mut self.asm;
        asm.clear();
        let (missing, over) = (asm.label(), asm.label());
        asm.branch(Cond::Ge, TIME, ZERO, over);
        asm.emit(rv::srli(RA, T0, 8));
        asm.emit(rv::andi(T1, RA, PAGES as i32 - 1));
        asm.emit(rv::sh2add(T1, T1, CTX));
        asm.emit(rv::lw(T1, T1, at!(pages)));
        asm.branch(Cond::Ne, T1, RA, missing);
        const { assert!(PAGES == 16) };
        asm.emit(rv::slli(T1, T0, 20));
        asm.emit(rv::srli(T1, T1, 18));
        asm.emit(rv::lw(T2, CTX, at!(entries)));
        asm.emit(rv::add(T1, T1, T2));
        asm.emit(rv::lw(T2, T1, 0));
        asm.emit(rv::andi(T1, T0, 0xFF));
        asm.emit(rv::sub(TIME, TIME, T1));
        asm.emit(rv::jalr(ZERO, T2, 0));
        for (label, why) in [(missing, EXIT_PAGE), (over, EXIT_DONE)] {
            asm.bind(label);
            asm.li(T1, why);
            asm.near(ZERO, self.exit);
        }
        self.go = self.publish();
    }

    /// Gets a page of the program into `entries`.
    fn need(&mut self, number: u16, at: usize, rom: &[u8]) {
        let known = self.pages.iter().position(|page| page.at == at && page.number == number);
        let known = known.unwrap_or_else(|| {
            if self.used + MARGIN > self.code.capacity() {
                self.used = self.kept;
                self.pages.clear();
                self.context.pages.fill(u32::MAX);
            }
            let mut ops = [Op::NOTHING; 256];
            for (op, bytes) in ops.iter_mut().zip(rom.get(at..).unwrap_or(&[]).as_chunks().0) {
                *op = Op::new(u16::from_le_bytes(*bytes));
            }
            self.asm.clear();
            let labels = core::array::from_fn(|_| self.asm.label());
            Translator { asm: &mut self.asm, ops: &ops, labels, number, exit: self.exit, go: self.go, starts: [0; 256] }.translate();
            let start = self.publish();
            let entries = Box::new(labels.map(|label| start + self.asm.label_offset(label) as u32));
            self.pages.push(Page { at, number, entries });
            self.pages.len() - 1
        });
        let kept = usize::from(number) % PAGES;
        self.entries[kept] = *self.pages[known].entries;
        self.context.pages[kept] = number.into();
    }
}

/// What a program needs of the chip.
pub(super) struct Chip<'a> {
    pub places: &'a mut [u32; 0x200],
    pub ram: &'a mut [u8; RAM_BYTES],
    pub result: &'a mut u32,
    pub carry: &'a mut bool,
    pub page: &'a mut u16,
    pub calls: &'a mut [Place; 8],
    pub depth: &'a mut usize,
}

impl Jit {
    /// Runs a program to its end, and says how long that takes. `find` says where in the ROM a page is, and `read`
    /// reads the cartridge.
    pub(super) fn run(
        &mut self,
        chip: Chip<'_>,
        rom: &[u8],
        base: usize,
        start: Place,
        find: impl Fn(u16) -> usize,
        read: impl Fn(u32) -> u8,
    ) -> u32 {
        let pack = |place: Place| u32::from(place.page) << 8 | u32::from(place.at);
        if self.base != base {
            self.base = base;
            self.context.pages.fill(u32::MAX);
        }
        let context = &mut *self.context;
        context.places.copy_from_slice(&chip.places[..0x80]);
        context.result = *chip.result;
        context.carry = u32::from(*chip.carry);
        context.page = u32::from(*chip.page);
        context.calls = chip.calls.map(pack);
        context.depth = *chip.depth as u32;
        context.time = MOST_CYCLES.wrapping_neg();
        context.exit = EXIT_PAGE;
        context.exit_at = pack(start);
        self.bind(chip.ram, rom);
        loop {
            let place = self.context.exit_at;
            match self.context.exit {
                EXIT_DONE => break,
                EXIT_CARTRIDGE => {
                    self.context.places[CARTRIDGE_DATA] = read(self.context.places[CARTRIDGE_AT]).into();
                }
                _ => {}
            }
            let number = (place >> 8) as u16;
            let kept = usize::from(number) % PAGES;
            if self.context.pages[kept] != u32::from(number) {
                self.need(number, find(number), rom);
            }
            self.context.time = self.context.time.wrapping_sub(place & 0xFF);
            self.enter(self.entries[kept][place as usize & 0xFF]);
        }
        let context = &*self.context;
        chip.places[..0x80].copy_from_slice(&context.places);
        *chip.result = context.result;
        *chip.carry = context.carry != 0;
        *chip.page = context.page as u16;
        *chip.calls = context.calls.map(|call| Place { page: (call >> 8) as u16, at: call as u8 });
        *chip.depth = context.depth as usize;
        context.time.wrapping_add(MOST_CYCLES)
    }

    /// Tells the pages where the memory is.
    fn bind(&mut self, ram: &mut [u8; RAM_BYTES], rom: &[u8]) {
        self.context.rom_bytes = rom.len() as u32;
        #[cfg(target_arch = "riscv32")]
        {
            self.context.ram = ram.as_mut_ptr() as usize as u32;
            self.context.rom = rom.as_ptr() as usize as u32;
            self.context.entries = self.entries.as_ptr() as usize as u32;
        }
        #[cfg(not(target_arch = "riscv32"))]
        {
            use kameno_gba::jit::emu;
            self.context.ram = emu::EWRAM_BASE;
            self.context.rom = emu::ROM_BASE;
            self.context.entries = emu::HASH_BASE;
            self.emu.map(emu::CTX_BASE, (&raw mut *self.context).cast(), size_of::<Context>());
            self.emu.map(emu::HASH_BASE, self.entries.as_mut_ptr().cast(), PAGES * 1024);
            self.emu.map(emu::ROM_BASE, rom.as_ptr().cast_mut(), rom.len());
            self.emu.map(emu::EWRAM_BASE, ram.as_mut_ptr(), ram.len());
            self.emu.map(emu::CODE_BASE, self.code.host_ptr(), self.code.capacity());
        }
    }

    fn enter(&mut self, code: u32) {
        #[cfg(target_arch = "riscv32")]
        {
            self.code.prepare_execute();
            // SAFETY: the routine was made for this, and returns by the other one. Pages only use the context and what
            // `bind` told them there: the ROM and the RAM within their sizes, and the entries.
            unsafe {
                let enter: extern "C" fn(*mut Context, u32) = core::mem::transmute(self.enter as usize);
                enter(&raw mut *self.context, code);
            }
        }
        #[cfg(not(target_arch = "riscv32"))]
        {
            let context = &raw mut *self.context;
            // SAFETY: `bind` has mapped the memory that `run` borrows.
            unsafe { self.emu.call(self.enter, &[kameno_gba::jit::emu::CTX_BASE, code], context.cast(), &[]) };
        }
    }
}

struct Translator<'a> {
    asm: &'a mut Asm,
    ops: &'a [Op; 256],
    labels: [Label; 256],
    /// Where they are, in halves of a word.
    starts: [usize; 256],
    number: u16,
    exit: u32,
    go: u32,
}

/// What a number is that a place always has.
fn number(place: u16) -> Option<u32> {
    match usize::from(place) {
        at @ SMALL.. => Some(at as u32 & 0xFF),
        at @ NUMBERS..R => Some(CONSTANTS[at - NUMBERS]),
        _ => None,
    }
}

fn register(place: usize) -> Option<Reg> {
    if place == A {
        return Some(ACC);
    }
    PLACES.iter().find(|known| known.0 == place).map(|known| known.1)
}

impl Translator<'_> {
    fn emit(&mut self, word: u32) {
        self.asm.emit(word);
    }

    /// The register that has a place's number. It is `free` if the place has none.
    fn value(&mut self, place: u16, free: Reg) -> Reg {
        match (number(place), register(place.into())) {
            (Some(0), _) => ZERO,
            (Some(WORD), _) => MASK,
            (Some(number), _) => {
                self.asm.li(free, number);
                free
            }
            (_, Some(reg)) => reg,
            _ => {
                self.emit(rv::lw(free, CTX, i32::from(place & 0x7F) * 4));
                free
            }
        }
    }

    /// Writes to a place.
    fn set(&mut self, place: usize, from: Reg) {
        match register(place) {
            Some(reg) => self.asm.mv(reg, from),
            None => self.emit(rv::sw(from, CTX, place as i32 * 4)),
        }
    }

    /// The register that has A, moved to the left. It is T0 if it was.
    fn moved(&mut self, by: u8) -> Reg {
        if by == 0 {
            return ACC;
        }
        self.emit(rv::slli(T0, ACC, by.into()));
        self.emit(rv::and(T0, T0, MASK));
        T0
    }

    /// Whether somebody sees the result and the carry that the instruction at a place sets.
    fn is_seen(&self, at: usize) -> (bool, bool) {
        let mut result = true;
        for op in &self.ops[at + 1..] {
            match op.kind {
                Kind::Jump
                | Kind::JumpZero
                | Kind::JumpCarry
                | Kind::JumpNegative
                | Kind::Far
                | Kind::Skip
                | Kind::Return
                | Kind::Finish => return (result, true),
                Kind::Add | Kind::Subtract | Kind::SubtractFrom | Kind::Compare | Kind::CompareFrom => {
                    return (false, false);
                }
                Kind::SignByte
                | Kind::SignWord
                | Kind::SameBits
                | Kind::OtherBits
                | Kind::And
                | Kind::Or
                | Kind::Right
                | Kind::SignedRight
                | Kind::Turn
                | Kind::Left => result = false,
                _ => {}
            }
        }
        (result, true)
    }

    /// A has a result.
    fn set_result(&mut self, at: usize) {
        if self.is_seen(at).0 {
            self.asm.mv(RESULT, ACC);
        }
    }

    /// Jumps past `skipped` if a flag is not as wanted: 1 is the carry, 2 zero, and 3 the sign.
    fn unless(&mut self, flag: u8, wanted: bool, skipped: Label) {
        let cond = match (flag, wanted) {
            (1, _) => {
                self.asm.branch(if wanted { Cond::Eq } else { Cond::Ne }, CARRY, ZERO, skipped);
                return;
            }
            (2, true) => Cond::Ne,
            (2, false) => Cond::Eq,
            _ => {
                self.emit(rv::slli(T0, RESULT, TOP.leading_zeros()));
                self.asm.branch(if wanted { Cond::Ge } else { Cond::Lt }, T0, ZERO, skipped);
                return;
            }
        };
        self.asm.branch(cond, RESULT, ZERO, skipped);
    }

    fn time(&mut self, by: i32) {
        if by != 0 {
            self.emit(rv::addi(TIME, TIME, by));
        }
    }

    fn leave(&mut self, why: u32) {
        self.asm.li(T1, why);
        self.asm.near(ZERO, self.exit);
    }

    /// Goes on in this page. The instruction ends `next`, and takes some cycles more.
    fn jump(&mut self, next: usize, to: usize, more: u32) {
        self.time(next as i32 - to as i32 + more as i32);
        if to < next {
            // It could go on forever.
            if self.asm.pos().1 - self.starts[to] < 2000 {
                self.asm.branch(Cond::Lt, TIME, ZERO, self.labels[to]);
            } else {
                let over = self.asm.label();
                self.asm.branch(Cond::Ge, TIME, ZERO, over);
                self.asm.jump(self.labels[to]);
                self.asm.bind(over);
            }
            self.time(to as i32);
            self.leave(EXIT_DONE);
        } else {
            self.asm.jump(self.labels[to]);
        }
    }

    fn call(&mut self, next: usize) {
        self.emit(rv::lw(T0, CTX, at!(depth)));
        self.emit(rv::andi(T1, T0, 7));
        self.emit(rv::sh2add(T1, T1, CTX));
        self.emit(rv::addi(T0, T0, 1));
        self.emit(rv::sw(T0, CTX, at!(depth)));
        self.asm.li(T0, u32::from(self.number) << 8 | next as u32 & 0xFF);
        self.emit(rv::sw(T0, T1, at!(calls)));
    }

    fn compare(&mut self, at: usize, from: Reg, value: Reg, is_kept: bool) {
        let (result, carry) = self.is_seen(at);
        if carry {
            self.emit(rv::sltu(RA, from, value));
        }
        if is_kept || result {
            let to = if is_kept { ACC } else { RESULT };
            self.emit(rv::sub(to, from, value));
            self.emit(rv::and(to, to, MASK));
        }
        if carry {
            self.emit(rv::xori(CARRY, RA, 1));
        }
        if is_kept && result {
            self.asm.mv(RESULT, ACC);
        }
    }

    /// The address in the RAM that T0 has, as one of the processor.
    fn ram_place(&mut self) {
        self.emit(rv::slli(T0, T0, 20));
        self.emit(rv::srli(T0, T0, 20));
    }

    fn read_ram(&mut self, by: u8) {
        const DATA: Reg = register_of(RAM_DATA);
        self.ram_place();
        self.emit(rv::add(T0, T0, RAM));
        self.emit(rv::lbu(T0, T0, 0));
        match by {
            0 => self.emit(rv::andi(DATA, DATA, !0xFF)),
            8 => {
                self.asm.li(T1, 0xFF_00FF);
                self.emit(rv::and(DATA, DATA, T1));
            }
            _ => {
                self.emit(rv::slli(DATA, DATA, 16));
                self.emit(rv::srli(DATA, DATA, 16));
            }
        }
        if by != 0 {
            self.emit(rv::slli(T0, T0, by.into()));
        }
        self.emit(rv::or(DATA, DATA, T0));
    }

    fn write_ram(&mut self, by: u8) {
        const DATA: Reg = register_of(RAM_DATA);
        self.ram_place();
        let none = self.asm.label();
        self.asm.li(T1, RAM_BYTES as u32 / 4 * 3);
        self.asm.branch(Cond::Geu, T0, T1, none);
        self.emit(rv::add(T0, T0, RAM));
        let from = if by == 0 {
            DATA
        } else {
            self.emit(rv::srli(T1, DATA, by.into()));
            T1
        };
        self.emit(rv::sb(from, T0, 0));
        self.asm.bind(none);
    }

    fn translate(&mut self) {
        for at in 0..256 {
            self.asm.bind(self.labels[at]);
            self.starts[at] = self.asm.pos().1;
            self.instruction(at);
        }
        self.jump(256, 0, 0);
    }

    fn instruction(&mut self, at: usize) {
        let Op { kind, by, place } = self.ops[at];
        let next = at + 1;
        match kind {
            Kind::Nothing => {}
            Kind::Jump => self.jump(next, place.into(), JUMP - 1),
            Kind::JumpZero | Kind::JumpCarry | Kind::JumpNegative => {
                let stays = self.asm.label();
                let flag = match kind {
                    Kind::JumpCarry => 1,
                    Kind::JumpZero => 2,
                    _ => 3,
                };
                self.unless(flag, true, stays);
                self.jump(next, place.into(), JUMP - 1);
                self.asm.bind(stays);
            }
            Kind::Far => {
                let stays = self.asm.label();
                match by & 3 {
                    0 => {}
                    1 => self.unless(2, true, stays),
                    2 => self.unless(1, true, stays),
                    _ => self.unless(3, true, stays),
                }
                if by & 4 != 0 {
                    self.call(next);
                }
                if by & 8 != 0 {
                    self.time((next as u32 + JUMP - 1) as i32);
                    self.emit(rv::lw(T0, CTX, at!(page)));
                    self.emit(rv::slli(T0, T0, 8));
                    self.emit(rv::addi(T0, T0, place.into()));
                    self.asm.near(ZERO, self.go);
                } else {
                    self.jump(next, place.into(), JUMP - 1);
                }
                self.asm.bind(stays);
            }
            Kind::Skip => {
                let stays = self.asm.label();
                let wanted = place != 0;
                match (by, wanted) {
                    (0, true) => return,
                    (0, false) => {}
                    _ => self.unless(by, wanted, stays),
                }
                self.jump(next + 1, (next + 1) & 0xFF, 0);
                self.asm.bind(stays);
            }
            Kind::Return => {
                self.emit(rv::lw(T0, CTX, at!(depth)));
                self.emit(rv::addi(T0, T0, -1));
                self.emit(rv::sw(T0, CTX, at!(depth)));
                self.emit(rv::andi(T0, T0, 7));
                self.emit(rv::sh2add(T0, T0, CTX));
                self.emit(rv::lw(T0, T0, at!(calls)));
                self.time((next as u32 + JUMP - 1) as i32);
                self.asm.near(ZERO, self.go);
            }
            Kind::Finish => {
                self.time(next as i32);
                self.leave(EXIT_DONE);
            }
            Kind::NextInCartridge => {
                const AT: Reg = register_of(CARTRIDGE_AT);
                self.emit(rv::addi(AT, AT, 1));
                self.emit(rv::and(AT, AT, MASK));
            }
            Kind::FromCartridge => self.from_cartridge(next),
            Kind::CompareFrom | Kind::SubtractFrom => {
                let moved = self.moved(by);
                let from = self.value(place, T1);
                self.compare(at, from, moved, kind == Kind::SubtractFrom);
            }
            Kind::Compare | Kind::Subtract => {
                let moved = self.moved(by);
                let value = self.value(place, T1);
                self.compare(at, moved, value, kind == Kind::Subtract);
            }
            Kind::SignByte | Kind::SignWord => {
                self.emit(if kind == Kind::SignByte { rv::sext_b(ACC, ACC) } else { rv::sext_h(ACC, ACC) });
                self.emit(rv::and(ACC, ACC, MASK));
                self.set_result(at);
            }
            Kind::Load => {
                if let Some(number) = number(place).filter(|&number| number != WORD) {
                    self.asm.li(ACC, number);
                } else {
                    let from = self.value(place, ACC);
                    self.asm.mv(ACC, from);
                }
            }
            Kind::Move => {
                let from = self.value(place, T0);
                self.set(by.into(), from);
            }
            Kind::MovePage => {
                let from = self.value(place, T0);
                self.emit(rv::slli(T0, from, 17));
                self.emit(rv::srli(T0, T0, 17));
                self.emit(rv::sw(T0, CTX, at!(page)));
            }
            Kind::PageLow => {
                let from = self.value(place, T0);
                self.emit(rv::sb(from, CTX, at!(page)));
            }
            Kind::PageHigh => {
                let from = self.value(place, T0);
                self.emit(rv::andi(T0, from, 0x7F));
                self.emit(rv::sb(T0, CTX, at!(page) + 1));
            }
            Kind::Read | Kind::Write => {
                let from = self.value(place, T0);
                self.asm.mv(T0, from);
                if kind == Kind::Read { self.read_ram(by) } else { self.write_ram(by) }
            }
            Kind::ReadNear | Kind::WriteNear => {
                self.emit(rv::addi(T0, register_of(RAM_AT), place.into()));
                if kind == Kind::ReadNear { self.read_ram(by) } else { self.write_ram(by) }
            }
            Kind::TableAt => {
                let from = self.value(place, T0);
                self.emit(rv::andi(T0, from, 0x3FF));
                self.emit(rv::sh2add(T0, T0, CTX));
                self.emit(rv::lw(T0, T0, at!(tables)));
                self.set(ROM_DATA, T0);
            }
            Kind::Table => {
                self.asm.li(T0, TABLES[usize::from(place & 0x3FF)]);
                self.set(ROM_DATA, T0);
            }
            Kind::Add => {
                let moved = self.moved(by);
                match number(place).filter(|&number| number < 2048) {
                    Some(number) => self.emit(rv::addi(ACC, moved, number as i32)),
                    None => {
                        let value = self.value(place, T1);
                        self.emit(rv::add(ACC, moved, value));
                    }
                }
                let (result, carry) = self.is_seen(at);
                if carry {
                    self.emit(rv::srli(CARRY, ACC, 24));
                }
                self.emit(rv::and(ACC, ACC, MASK));
                if result {
                    self.asm.mv(RESULT, ACC);
                }
            }
            Kind::Multiply => {
                let value = self.value(place, T1);
                let (high, low) = (register_of(PRODUCT_HIGH), register_of(PRODUCT_LOW));
                self.emit(rv::slli(T0, ACC, 8));
                self.emit(rv::slli(T2, value, 8));
                // One of them can be a factor.
                self.emit(rv::mulh(T0, T0, T2));
                self.emit(rv::mul(low, ACC, value));
                self.emit(rv::and(low, low, MASK));
                self.emit(rv::srli(high, T0, 8));
            }
            Kind::SameBits | Kind::OtherBits | Kind::And | Kind::Or => {
                let moved = self.moved(by);
                match (number(place).filter(|&number| number < 2048), kind) {
                    (Some(number), Kind::And) => self.emit(rv::andi(ACC, moved, number as i32)),
                    (Some(number), Kind::Or) => self.emit(rv::ori(ACC, moved, number as i32)),
                    (Some(number), _) => self.emit(rv::xori(ACC, moved, number as i32)),
                    (None, _) => {
                        let value = self.value(place, T1);
                        self.emit(match kind {
                            Kind::And => rv::and(ACC, moved, value),
                            Kind::Or => rv::or(ACC, moved, value),
                            _ => rv::xor(ACC, moved, value),
                        });
                    }
                }
                if kind == Kind::SameBits {
                    self.emit(rv::xor(ACC, ACC, MASK));
                }
                self.set_result(at);
            }
            Kind::Right | Kind::SignedRight | Kind::Turn | Kind::Left => {
                self.shift(kind, place);
                self.set_result(at);
            }
            Kind::Store => self.set(place.into(), ACC),
            Kind::Swap => {
                let other = self.value(place, T0);
                self.asm.mv(T0, other);
                self.set(place.into(), ACC);
                self.asm.mv(ACC, T0);
            }
        }
    }

    fn shift(&mut self, kind: Kind, place: u16) {
        let by = number(place).map(|by| by & 31);
        // Shifts by a register only use the low 5 bits too.
        match (kind, by) {
            (Kind::Right, Some(by)) => self.emit(rv::srli(ACC, ACC, by)),
            (Kind::Right, None) => {
                let by = self.value(place, T0);
                self.emit(rv::srl(ACC, ACC, by));
            }
            (Kind::SignedRight, Some(by)) => {
                self.emit(rv::slli(ACC, ACC, 8));
                self.emit(rv::srai(ACC, ACC, (by + 8).min(31)));
                self.emit(rv::and(ACC, ACC, MASK));
            }
            (Kind::SignedRight, None) => {
                let by = self.value(place, T0);
                self.asm.mv(T0, by);
                self.emit(rv::slli(ACC, ACC, 8));
                self.emit(rv::srai(ACC, ACC, 8));
                self.emit(rv::sra(ACC, ACC, T0));
                self.emit(rv::and(ACC, ACC, MASK));
            }
            (Kind::Left, Some(by)) => {
                self.emit(rv::slli(ACC, ACC, by));
                self.emit(rv::and(ACC, ACC, MASK));
            }
            (Kind::Left, None) => {
                let by = self.value(place, T0);
                self.emit(rv::sll(ACC, ACC, by));
                self.emit(rv::and(ACC, ACC, MASK));
            }
            (_, Some(by)) => {
                let by = by % 24;
                self.emit(rv::srli(T0, ACC, by));
                self.emit(rv::slli(ACC, ACC, 24 - by));
                self.emit(rv::or(ACC, ACC, T0));
                self.emit(rv::and(ACC, ACC, MASK));
            }
            (_, None) => {
                let by = self.value(place, T0);
                self.emit(rv::andi(T0, by, 31));
                self.asm.li(T1, 24);
                self.emit(rv::remu(T0, T0, T1));
                self.emit(rv::sub(T1, T1, T0));
                self.emit(rv::srl(T0, ACC, T0));
                self.emit(rv::sll(ACC, ACC, T1));
                self.emit(rv::or(ACC, ACC, T0));
                self.emit(rv::and(ACC, ACC, MASK));
            }
        }
    }

    /// Reads a byte at an address of the console, as `lorom` finds it.
    fn from_cartridge(&mut self, next: usize) {
        const AT: Reg = register_of(CARTRIDGE_AT);
        const DATA: Reg = register_of(CARTRIDGE_DATA);
        let is_there = self.asm.label();
        self.time(BYTE as i32);
        self.emit(rv::srli(T0, AT, 1));
        self.emit(rv::lui(T1, 0x3F8));
        self.emit(rv::and(T0, T0, T1));
        self.emit(rv::slli(T1, AT, 17));
        self.emit(rv::srli(T1, T1, 17));
        self.emit(rv::or(T0, T0, T1));
        self.emit(rv::lw(T1, CTX, at!(rom_bytes)));
        self.asm.branch(Cond::Ltu, T0, T1, is_there);
        self.time(next as i32);
        self.asm.li(T0, (u32::from(self.number) << 8) + next as u32);
        self.leave(EXIT_CARTRIDGE);
        self.asm.bind(is_there);
        self.emit(rv::lw(T1, CTX, at!(rom)));
        self.emit(rv::add(T0, T0, T1));
        self.emit(rv::lbu(DATA, T0, 0));
    }
}

/// The register of a place that has one.
const fn register_of(place: usize) -> Reg {
    let mut at = 0;
    while PLACES[at].0 != place {
        at += 1;
    }
    PLACES[at].1
}
