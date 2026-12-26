/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Common instructions of the sound processor in a row.
//!
//! This is the same as [`Spc700::instruction`] again and again, with the registers in local variables. The
//! sources of what the instructions do are there. **Each use of memory still has its cycle:** plain memory does
//! not need it, and everything else gets it with the slow functions of the bus. What is not here ends the
//! stretch before it: rare instructions, and programs in pages that the S-DSP could change.

use super::{Rest, wait::Wait};
use crate::spc::{Spc700, flag};

const C: u32 = flag::C as u32;
const Z: u32 = flag::Z as u32;
const H: u32 = flag::H as u32;
const P: u32 = flag::P as u32;
const V: u32 = flag::V as u32;
const N: u32 = flag::N as u32;

/// Far from any address.
const NOWHERE: u32 = 1 << 31;
/// The offset in its page up to which an instruction can start. Its bytes are read as four.
const LAST: u32 = 0xFC;
/// The same in page 0, before the registers.
const LAST_IN_PAGE_0: u32 = 0xEC;

/// The time of a stretch.
struct Span {
    /// The cycle in which it began.
    base: u64,
    end: u64,
    room: u64,
    /// The last [`Rest::limit`].
    limit: u32,
}

impl Rest {
    /// How many cycles after the start an instruction can start at most, plus 1: it has to leave `room` cycles
    /// before `end`, and the pages have to be known for the longest one.
    fn limit(&self, span: &Span) -> u32 {
        if self.has_ended {
            return 0;
        }
        let most = u64::from(Spc700::MOST_CYCLES);
        let before_end = (span.end + 1).saturating_sub(span.base + span.room);
        let known = (self.late.until() + 1).saturating_sub(span.base + most);
        before_end.min(known) as u32
    }

    /// Reads anything but plain memory, that many cycles after the start. Gives the new limit too.
    #[inline(never)]
    fn read_after(&mut self, span: &mut Span, cycles: u32, address: u32) -> (u32, u32) {
        if let 0xF4..=0xF7 = address {
            // The ports are not in the memory, and reading them changes nothing.
            return (self.to_sound[(address & 3) as usize].into(), span.limit);
        }
        self.now = span.base + u64::from(cycles);
        let value = self.read_slow(address as u16);
        span.limit = self.limit(span);
        (u32::from(value), span.limit)
    }

    /// The same for a write. Gives the new limit.
    #[inline(never)]
    fn write_after(&mut self, span: &mut Span, cycles: u32, address: u32, value: u32) -> u32 {
        self.now = span.base + u64::from(cycles);
        self.write_slow(address as u16, value as u8);
        span.limit = self.limit(span);
        span.limit
    }
}

/// Runs common instructions from `rest.now` on. The last one starts at least `room` cycles before `end`. False
/// if it did none.
#[inline(never)]
pub(super) fn stretch(cpu: &mut Spc700, rest: &mut Rest, wait: &mut Wait, end: u64, room: u64) -> bool {
    let base = rest.now;
    let mut span = Span { base, end, room, limit: 0 };
    let mut limit = rest.limit(&span);
    span.limit = limit;
    let mut cycles = 0;
    let (mut a, mut x, mut y) = (u32::from(cpu.a), u32::from(cpu.x), u32::from(cpu.y));
    let (mut sp, mut pc) = (u32::from(cpu.sp), u32::from(cpu.pc));
    let mut psw = u32::from(cpu.psw);
    // Z is set if `zero` is 0, N is bit 7 of `sign`, and C is `carry`. Those in `psw` are old.
    let (mut zero, mut sign, mut carry) = (!psw & Z, psw, psw & C);
    macro_rules! psw {
        () => {
            psw & !(C | Z | N) | carry | if zero == 0 { Z } else { 0 } | sign & N
        };
    }
    let mut page = (psw & P) << 3;
    // Where instructions can start: at `code`, and up to `last` bytes after it. That is nowhere at first, and
    // when something else than plain memory was used, as that can change which pages the S-DSP uses.
    let (mut code, mut last) = (NOWHERE, 0);

    while cycles < limit {
        if pc.wrapping_sub(code) > last {
            code = pc & 0xFF00;
            last = if code == 0 { LAST_IN_PAGE_0 } else { LAST };
            if !rest.read_flags.is_plain(pc) || pc - code > last {
                break;
            }
        }
        let at = pc as u16 as usize;
        let Some(bytes) = rest.ram.get(at..at + 4).and_then(|bytes| bytes.first_chunk()) else { break };
        let bytes = u32::from_le_bytes(*bytes);
        let first = bytes >> 8 & 0xFF;
        let second = bytes >> 16 & 0xFF;
        let word = bytes >> 8 & 0xFFFF;
        let begun = pc;

        // Each use is in the cycle `$after` of the instruction.
        macro_rules! read {
            ($address:expr, $after:expr) => {{
                let address: u32 = $address & 0xFFFF;
                if rest.read_flags.is_plain(address) && address & 0xFFF0 != 0x00F0 {
                    u32::from(rest.ram[usize::from(address as u16)])
                } else {
                    let value;
                    (value, limit) = rest.read_after(&mut span, cycles + $after, address);
                    code = NOWHERE;
                    value
                }
            }};
        }
        macro_rules! write {
            ($address:expr, $value:expr, $after:expr) => {{
                let (address, value): (u32, u32) = ($address & 0xFFFF, $value & 0xFF);
                if rest.write_flags.is_plain(address) && address & 0xFFF0 != 0x00F0 {
                    let byte = &mut rest.ram[usize::from(address as u16)];
                    if u32::from(*byte) != value {
                        *byte = value as u8;
                        rest.changed = true;
                    }
                } else {
                    limit = rest.write_after(&mut span, cycles + $after, address, value);
                    code = NOWHERE;
                }
            }};
        }
        // A write after a read that is not used. Only the registers can tell that there is one.
        macro_rules! store {
            ($address:expr, $value:expr, $after:expr) => {{
                let address: u32 = $address & 0xFFFF;
                if address & 0xFFF0 == 0x00F0 {
                    let _ = rest.read_after(&mut span, cycles + $after - 1, address);
                }
                write!(address, $value, $after);
            }};
        }
        macro_rules! nz {
            ($value:expr) => {{
                let value: u32 = $value;
                (zero, sign) = (value & 0xFF, value);
            }};
        }
        macro_rules! nz_word {
            ($word:expr) => {{
                let word: u32 = $word & 0xFFFF;
                (zero, sign) = (word, word >> 8);
            }};
        }
        macro_rules! done {
            ($bytes:expr, $cycles:expr) => {{
                pc += $bytes;
                cycles += $cycles;
            }};
        }
        // The address of an operand of the instruction. The numbers after it are its bytes and cycles.
        macro_rules! address {
            (direct) => { page | first };
            (direct_second) => { page | second };
            (direct_x) => { page | (first + x) & 0xFF };
            (direct_y) => { page | (first + y) & 0xFF };
            (absolute) => { word };
            (absolute_x) => { word + x };
            (absolute_y) => { word + y };
            (at_x) => { page | x };
            (pointer_x) => {{
                let low = read!(page | (first + x) & 0xFF, 3);
                low | read!(page | (first + x + 1) & 0xFF, 4) << 8
            }};
            (pointer_y) => {{
                let low = read!(page | first, 2);
                (low | read!(page | (first + 1) & 0xFF, 3) << 8) + y
            }};
        }
        // Reads the operand, whose read is in the last cycle.
        macro_rules! operand {
            (immediate) => {{ done!(2, 2); first }};
            ($mode:ident, $bytes:expr, $cycles:expr) => {{
                let value = read!(address!($mode), $cycles - 1);
                done!($bytes, $cycles);
                value
            }};
        }
        macro_rules! add {
            ($left:expr, $right:expr) => {{
                let (left, right): (u32, u32) = ($left, $right);
                let sum = left + right + carry;
                let result = sum & 0xFF;
                carry = sum >> 8;
                let half = (left ^ right ^ sum) >> 1 & H;
                let overflow = ((left ^ sum) & (right ^ sum)) >> 1 & V;
                psw = psw & !(H | V) | half | overflow;
                result
            }};
        }
        macro_rules! compare {
            ($left:expr, $right:expr) => {{
                let (left, right): (u32, u32) = ($left, $right);
                carry = u32::from(left >= right);
                nz!(left.wrapping_sub(right));
            }};
        }
        macro_rules! with_a {
            (cmp, $($mode:tt)+) => {{ let value = operand!($($mode)+); compare!(a, value); }};
            (mov, $($mode:tt)+) => {{ a = operand!($($mode)+); nz!(a); }};
        }
        // OR, AND, EOR, ADC or SBC, by the highest three bits of the opcode.
        macro_rules! alu {
            ($left:expr, $right:expr) => {{
                let (left, right): (u32, u32) = ($left, $right);
                let value = match bytes >> 5 & 7 {
                    0 => left | right,
                    1 => left & right,
                    2 => left ^ right,
                    4 => add!(left, right),
                    _ => add!(left, right ^ 0xFF),
                };
                nz!(value);
                value
            }};
        }
        macro_rules! save {
            ($register:expr, $mode:ident, $bytes:expr, $cycles:expr) => {{
                let to = address!($mode);
                store!(to, $register, $cycles - 1);
                done!($bytes, $cycles);
            }};
        }
        // ASL, ROL, LSR, ROR, DEC or INC, by the highest three bits of the opcode.
        macro_rules! shift {
            ($value:expr) => {{
                let value: u32 = $value;
                let result = match bytes >> 5 & 7 {
                    0 => { carry = value >> 7; value << 1 }
                    1 => { let result = value << 1 | carry; carry = value >> 7; result }
                    2 => { carry = value & 1; value >> 1 }
                    3 => { let result = value >> 1 | carry << 7; carry = value & 1; result }
                    4 => value.wrapping_sub(1),
                    _ => value + 1,
                } & 0xFF;
                nz!(result);
                result
            }};
        }
        macro_rules! step {
            ($register:ident, $by:expr) => {{
                $register = $register.wrapping_add($by) & 0xFF;
                nz!($register);
                done!(1, 2);
            }};
        }
        macro_rules! change {
            ($mode:ident, $bytes:expr, $cycles:expr) => {{
                let at = address!($mode);
                let value = read!(at, $cycles - 2);
                let value = shift!(value);
                write!(at, value, $cycles - 1);
                done!($bytes, $cycles);
            }};
        }
        macro_rules! bit {
            ($set:expr) => {{
                let bit = 1 << (bytes >> 5 & 7);
                let at = page | first;
                let value = read!(at, 2);
                write!(at, if $set { value | bit } else { value & !bit }, 3);
                done!(2, 4);
            }};
        }
        // The offset is the instruction's last byte.
        macro_rules! branch {
            ($taken:expr, $offset:expr, $bytes:expr, $cycles:expr) => {{
                let taken: bool = $taken;
                done!($bytes, $cycles);
                if taken {
                    pc = pc.wrapping_add_signed(i32::from($offset as u8 as i8)) & 0xFFFF;
                    cycles += 2;
                }
            }};
        }
        macro_rules! branch_on_bit {
            ($set:expr) => {{
                let value = read!(page | first, 2);
                branch!((value >> (bytes >> 5 & 7) & 1 != 0) == $set, second, 3, 5);
            }};
        }
        macro_rules! push {
            ($value:expr, $after:expr) => {{
                write!(0x100 | sp, $value, $after);
                sp = sp.wrapping_sub(1) & 0xFF;
            }};
        }
        macro_rules! pop {
            ($after:expr) => {{
                sp = (sp + 1) & 0xFF;
                read!(0x100 | sp, $after)
            }};
        }

        let mut right = NOWHERE;
        match bytes as u8 {
            // These get what they do with A below.
            0x04 | 0x24 | 0x44 | 0x84 | 0xA4 => right = operand!(direct, 2, 3),
            0x05 | 0x25 | 0x45 | 0x85 | 0xA5 => right = operand!(absolute, 3, 4),
            0x06 | 0x26 | 0x46 | 0x86 | 0xA6 => right = operand!(at_x, 1, 3),
            0x07 | 0x27 | 0x47 | 0x87 | 0xA7 => right = operand!(pointer_x, 2, 6),
            0x08 | 0x28 | 0x48 | 0x88 | 0xA8 => right = operand!(immediate),
            0x14 | 0x34 | 0x54 | 0x94 | 0xB4 => right = operand!(direct_x, 2, 4),
            0x15 | 0x35 | 0x55 | 0x95 | 0xB5 => right = operand!(absolute_x, 3, 5),
            0x16 | 0x36 | 0x56 | 0x96 | 0xB6 => right = operand!(absolute_y, 3, 5),
            0x17 | 0x37 | 0x57 | 0x97 | 0xB7 => right = operand!(pointer_y, 2, 6),
            0x64 => with_a!(cmp, direct, 2, 3),
            0x65 => with_a!(cmp, absolute, 3, 4),
            0x66 => with_a!(cmp, at_x, 1, 3),
            0x67 => with_a!(cmp, pointer_x, 2, 6),
            0x68 => with_a!(cmp, immediate),
            0x74 => with_a!(cmp, direct_x, 2, 4),
            0x75 => with_a!(cmp, absolute_x, 3, 5),
            0x76 => with_a!(cmp, absolute_y, 3, 5),
            0x77 => with_a!(cmp, pointer_y, 2, 6),
            0xE4 => with_a!(mov, direct, 2, 3),
            0xE5 => with_a!(mov, absolute, 3, 4),
            0xE6 => with_a!(mov, at_x, 1, 3),
            0xE7 => with_a!(mov, pointer_x, 2, 6),
            0xE8 => with_a!(mov, immediate),
            0xF4 => with_a!(mov, direct_x, 2, 4),
            0xF5 => with_a!(mov, absolute_x, 3, 5),
            0xF6 => with_a!(mov, absolute_y, 3, 5),
            0xF7 => with_a!(mov, pointer_y, 2, 6),
            // MOV A,(X)+: a cycle without the bus comes after the read.
            0xBF => {
                a = read!(page | x, 2);
                nz!(a);
                x = (x + 1) & 0xFF;
                done!(1, 4);
            }

            0xCD => { x = operand!(immediate); nz!(x); }
            0xF8 => { x = operand!(direct, 2, 3); nz!(x); }
            0xF9 => { x = operand!(direct_y, 2, 4); nz!(x); }
            0xE9 => { x = operand!(absolute, 3, 4); nz!(x); }
            0x8D => { y = operand!(immediate); nz!(y); }
            0xEB => { y = operand!(direct, 2, 3); nz!(y); }
            0xFB => { y = operand!(direct_x, 2, 4); nz!(y); }
            0xEC => { y = operand!(absolute, 3, 4); nz!(y); }
            0xC8 => { let value = operand!(immediate); compare!(x, value); }
            0x3E => { let value = operand!(direct, 2, 3); compare!(x, value); }
            0x1E => { let value = operand!(absolute, 3, 4); compare!(x, value); }
            0xAD => { let value = operand!(immediate); compare!(y, value); }
            0x7E => { let value = operand!(direct, 2, 3); compare!(y, value); }
            0x5E => { let value = operand!(absolute, 3, 4); compare!(y, value); }

            0xC4 => save!(a, direct, 2, 4),
            0xD8 => save!(x, direct, 2, 4),
            0xCB => save!(y, direct, 2, 4),
            0xD4 => save!(a, direct_x, 2, 5),
            0xDB => save!(y, direct_x, 2, 5),
            0xD9 => save!(x, direct_y, 2, 5),
            0xC5 => save!(a, absolute, 3, 5),
            0xC9 => save!(x, absolute, 3, 5),
            0xCC => save!(y, absolute, 3, 5),
            0xD5 => save!(a, absolute_x, 3, 6),
            0xD6 => save!(a, absolute_y, 3, 6),
            0xC6 => save!(a, at_x, 1, 4),
            0xC7 => save!(a, pointer_x, 2, 7),
            0xD7 => save!(a, pointer_y, 2, 7),
            0x8F => save!(first, direct_second, 3, 5),
            0xAF => {
                write!(page | x, a, 3);
                x = (x + 1) & 0xFF;
                done!(1, 4);
            }
            0xFA => {
                let value = read!(page | first, 2);
                write!(page | second, value, 4);
                done!(3, 5);
            }

            0x09 | 0x29 | 0x49 | 0x89 | 0xA9 => {
                let right = read!(page | first, 2);
                let left = read!(page | second, 4);
                let value = alu!(left, right);
                write!(page | second, value, 5);
                done!(3, 6);
            }
            0x18 | 0x38 | 0x58 | 0x98 | 0xB8 => {
                let left = read!(page | second, 3);
                let value = alu!(left, first);
                write!(page | second, value, 4);
                done!(3, 5);
            }
            0x69 => {
                let right = read!(page | first, 2);
                let left = read!(page | second, 4);
                compare!(left, right);
                done!(3, 6);
            }
            0x78 => {
                let left = read!(page | second, 3);
                compare!(left, first);
                done!(3, 5);
            }

            0x0B | 0x2B | 0x4B | 0x6B | 0x8B | 0xAB => change!(direct, 2, 4),
            0x1B | 0x3B | 0x5B | 0x7B | 0x9B | 0xBB => change!(direct_x, 2, 5),
            0x0C | 0x2C | 0x4C | 0x6C | 0x8C | 0xAC => change!(absolute, 3, 5),
            0x1C | 0x3C | 0x5C | 0x7C | 0x9C | 0xBC => { a = shift!(a); done!(1, 2); }
            0x1D => step!(x, u32::MAX),
            0x3D => step!(x, 1),
            0xDC => step!(y, u32::MAX),
            0xFC => step!(y, 1),

            0x02 | 0x22 | 0x42 | 0x62 | 0x82 | 0xA2 | 0xC2 | 0xE2 => bit!(true),
            0x12 | 0x32 | 0x52 | 0x72 | 0x92 | 0xB2 | 0xD2 | 0xF2 => bit!(false),
            0x03 | 0x23 | 0x43 | 0x63 | 0x83 | 0xA3 | 0xC3 | 0xE3 => branch_on_bit!(true),
            0x13 | 0x33 | 0x53 | 0x73 | 0x93 | 0xB3 | 0xD3 | 0xF3 => branch_on_bit!(false),

            0x5D => { x = a; nz!(x); done!(1, 2); }
            0x7D => { a = x; nz!(a); done!(1, 2); }
            0x9D => { x = sp; nz!(x); done!(1, 2); }
            0xBD => { sp = x; done!(1, 2); }
            0xDD => { a = y; nz!(a); done!(1, 2); }
            0xFD => { y = a; nz!(y); done!(1, 2); }
            0x00 => done!(1, 2),
            0x20 => { psw &= !P; page = 0; done!(1, 2); }
            0x40 => { psw |= P; page = 0x100; done!(1, 2); }
            0x60 => { carry = 0; done!(1, 2); }
            0x80 => { carry = 1; done!(1, 2); }
            0xED => { carry ^= 1; done!(1, 3); }
            0xE0 => { psw &= !(V | H); done!(1, 2); }
            0x9F => { a = (a << 4 | a >> 4) & 0xFF; nz!(a); done!(1, 5); }
            0xCF => {
                let product = y * a;
                (a, y) = (product & 0xFF, product >> 8);
                nz!(y);
                done!(1, 9);
            }

            0x7A | 0x9A => {
                let low = read!(page | first, 2);
                let high = read!(page | (first + 1) & 0xFF, 4);
                let is_minus = bytes & 0x80 != 0;
                let invert = if is_minus { 0xFF } else { 0 };
                carry = u32::from(is_minus);
                a = add!(a, low ^ invert);
                y = add!(y, high ^ invert);
                nz_word!(y << 8 | a);
                done!(2, 5);
            }
            0xBA => {
                a = read!(page | first, 2);
                y = read!(page | (first + 1) & 0xFF, 4);
                nz_word!(y << 8 | a);
                done!(2, 5);
            }
            0x5A => {
                let low = read!(page | first, 2);
                let right = low | read!(page | (first + 1) & 0xFF, 3) << 8;
                let left = y << 8 | a;
                carry = u32::from(left >= right);
                nz_word!(left.wrapping_sub(right));
                done!(2, 4);
            }
            0xDA => {
                store!(page | first, a, 3);
                write!(page | (first + 1) & 0xFF, y, 4);
                done!(2, 5);
            }
            0x1A | 0x3A => {
                let by = if bytes & 0x20 != 0 { 1 } else { 0xFFFF };
                let (low_at, high_at) = (page | first, page | (first + 1) & 0xFF);
                let low = read!(low_at, 2);
                write!(low_at, low + by, 3);
                let high = read!(high_at, 4);
                let word = ((high << 8 | low) + by) & 0xFFFF;
                write!(high_at, word >> 8, 5);
                nz_word!(word);
                done!(2, 6);
            }

            0x10 => branch!(sign & N == 0, first, 2, 2),
            0x30 => branch!(sign & N != 0, first, 2, 2),
            0x50 => branch!(psw & V == 0, first, 2, 2),
            0x70 => branch!(psw & V != 0, first, 2, 2),
            0x90 => branch!(carry == 0, first, 2, 2),
            0xB0 => branch!(carry != 0, first, 2, 2),
            0xD0 => branch!(zero != 0, first, 2, 2),
            0xF0 => branch!(zero == 0, first, 2, 2),
            0x2F => branch!(true, first, 2, 2),
            0x2E => { let value = read!(page | first, 2); branch!(a != value, second, 3, 5); }
            0xDE => { let value = read!(address!(direct_x), 3); branch!(a != value, second, 3, 6); }
            0x6E => {
                let value = read!(page | first, 2).wrapping_sub(1) & 0xFF;
                write!(page | first, value, 3);
                branch!(value != 0, second, 3, 5);
            }
            0xFE => { y = y.wrapping_sub(1) & 0xFF; branch!(y != 0, first, 2, 4); }

            0x5F => { pc = word; cycles += 3; }
            0x1F => {
                let at = word + x;
                let low = read!(at, 4);
                pc = low | read!(at + 1, 5) << 8;
                cycles += 6;
            }
            0x3F => {
                let next = pc + 3;
                push!(next >> 8, 4);
                push!(next, 5);
                pc = word;
                cycles += 8;
            }
            0x6F => {
                let low = pop!(3);
                pc = low | pop!(4) << 8;
                cycles += 5;
            }
            0x0D => { push!(psw!(), 2); done!(1, 4); }
            0x2D => { push!(a, 2); done!(1, 4); }
            0x4D => { push!(x, 2); done!(1, 4); }
            0x6D => { push!(y, 2); done!(1, 4); }
            0x8E => {
                psw = pop!(3);
                (zero, sign, carry) = (!psw & Z, psw, psw & C);
                page = (psw & P) << 3;
                done!(1, 4);
            }
            0xAE => { a = pop!(3); done!(1, 4); }
            0xCE => { x = pop!(3); done!(1, 4); }
            0xEE => { y = pop!(3); done!(1, 4); }
            _ => break,
        }
        if right != NOWHERE {
            a = alu!(a, right);
        }

        // Every loop goes back somewhere.
        if pc <= begun && !wait.passes_by(pc, rest.changed) {
            rest.now = base + u64::from(cycles);
            wait.look([pc | a << 16 | x << 24, y | sp << 8 | psw!() << 16], rest, end);
            cycles = (rest.now - base) as u32;
        }
    }

    [cpu.a, cpu.x, cpu.y, cpu.sp] = [a, x, y, sp].map(|register| register as u8);
    cpu.psw = psw!() as u8;
    cpu.pc = pc as u16;
    rest.now = base + u64::from(cycles);
    cycles != 0
}
