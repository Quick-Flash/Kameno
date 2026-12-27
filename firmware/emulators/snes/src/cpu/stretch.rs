/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Common instructions in a row, without the bus.
//!
//! Most of what games run only uses registers and plain memory. **While nothing is due and no interrupt
//! is there, no such instruction can be told apart from its cycles on the bus.** So they run here with
//! the registers in local variables, and the bus gets their time at the end. Anything else ends the
//! stretch before it: other instructions, registers of the hardware, decimal mode, the end of the
//! program's page, or the time at which something is due. **Its last instruction can end after that,**
//! so what is due then comes up to one instruction late.

use super::{Cpu, Next, flag, scan};

/// Where a program is.
pub(crate) struct Page<'a> {
    /// The address in its bank at which the page starts.
    pub start: u16,
    /// Its bytes. It is empty if they can change, and then [`Memory::code`] has them.
    pub code: &'a [u8],
    /// What a cycle that reads the program takes, in clocks.
    pub fetch: u32,
}

/// The memory of a processor. All of it takes the clocks that are left, and gives those that are left then. A value of
/// [`NOWHERE`] is that this is not for here, and that nothing happened. It ends the stretch.
pub(crate) trait Memory {
    /// An internal cycle, in clocks.
    const IDLE: u32;
    /// The page of the program at an address, if it can run here.
    fn page<'a>(&mut self, address: u32, rom: &'a [u8]) -> Option<Page<'a>>;
    /// Four bytes of the program's page, if it does not have them. A number is given in a register, and an array in
    /// memory.
    fn code(&self, at: u32) -> Option<u32>;
    /// Reads a byte or two at any address.
    fn read(&mut self, address: u32, wide: bool, left: i32) -> (u32, i32);
    fn write(&mut self, address: u32, value: u32, wide: bool, left: i32) -> (u32, i32);
    /// The same in bank 0, where the direct page and the stack are. These are in the loop itself.
    fn read_low(&mut self, address: u32, wide: bool, left: i32) -> (u32, i32);
    fn write_low(&mut self, address: u32, value: u32, wide: bool, left: i32) -> (u32, i32);
    /// Does what is due when no clocks are left, before a cycle of `clocks`. Gives those until something is due again,
    /// if it can go on. It cannot if there is an interrupt and `irq` says that one of those comes too.
    fn go_on(&mut self, _left: i32, _clocks: u32, _irq: bool) -> Option<i32> {
        None
    }
    /// Whether it read what others change. A short loop that did most likely waits for that.
    fn polls(&self) -> bool {
        false
    }
    /// `len` bytes that the program can read from an address on, and the clocks for reading two of them. None of that
    /// can be seen, or stops the program.
    fn table(&self, _address: u32, _len: usize) -> Option<(&[u8], i32)> {
        None
    }
    /// The clocks of a word in bank 0, if the program can write there and nobody sees when it does.
    fn low(&self, _address: u32) -> Option<i32> {
        None
    }
    /// Copies up to `count` bytes, one after the other, for a block move whose bytes take `each` clocks and
    /// the two memories' own. It does not start one after `room` clocks. Gives how many it did, and the clocks.
    fn copy(&mut self, _from: u32, _to: u32, _count: u32, _each: u32, _room: u32) -> (u32, u32) {
        (0, 0)
    }
}

pub(crate) const NOWHERE: u32 = u32::MAX;

/// What a stretch did.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Stretched {
    /// The clocks that are left, or how many it took too many.
    pub left: i32,
    /// It went back somewhere, so it can be in a loop that only waits.
    pub went_back: bool,
}

/// How often it can go back before the caller looks for longer loops that wait.
const MOST_BACK: u32 = 16;

const C: u32 = flag::C as u32;
const Z: u32 = flag::Z as u32;
const D: u32 = flag::D as u32;
const I: u32 = flag::I as u32;
const X: u32 = flag::X as u32;
const M: u32 = flag::M as u32;
const V: u32 = flag::V as u32;
const N: u32 = flag::N as u32;

impl Cpu {
    /// Runs as many common instructions as it can, in native mode, that start while there are clocks `left`.
    /// The cartridge has the `rom`.
    #[inline(never)]
    pub(crate) fn stretch<T: Memory>(&mut self, memory: &mut T, rom: &[u8], mut left: i32) -> Stretched {
        let mut done = Stretched { left, went_back: false };
        if self.e || self.next != Next::Instruction {
            return done;
        }
        let Some(mut page) = memory.page(self.location(), rom) else { return done };
        let idle = T::IDLE as i32;
        let (mut a, mut x, mut y) = (u32::from(self.a), u32::from(self.x), u32::from(self.y));
        let (mut s, mut d) = (u32::from(self.s), u32::from(self.d));
        let mut bank = u32::from(self.dbr) << 16;
        let mut at = u32::from(self.pc.wrapping_sub(page.start));
        let mut p = u32::from(self.p);
        // Z is set if `zero` is 0, N is bit 15 of `sign`, and C is `carry`.
        let (mut zero, mut sign, mut carry) = (!p & Z, p << 8, p & C);
        // Few values that live from one instruction to the next: what does not fit in registers costs time in all.
        macro_rules! wide {
            (a) => { p & M == 0 };
            (x) => { p & X == 0 };
        }
        // The clocks that were given up for an earlier end.
        let mut unused = 0;
        // Where it last went back to, with the registers that loops count in. When others look the same, it only stops
        // earlier, and all in one place in memory is faster.
        let (mut seen, mut backs) = ((u32::MAX, 0), 0);
        // It may be at the loop of `scan`, and with how many clocks it was the last time.
        let (mut is_scan, mut tried) = (false, 0);

        loop {
        let Page { start, code, fetch } = page;
        let fetch = fetch as i32;
        // Before here, an address has the four bytes of an instruction behind it.
        let within = code.len().saturating_sub(3);
        // The clocks of an instruction's two bytes, and of another cycle when the direct page is not at the start of
        // a page.
        macro_rules! direct_clocks {
            () => { 2 * fetch + if d & 0xFF != 0 { idle } else { 0 } };
        }
        let mut direct = direct_clocks!();
        let (entered, mut left_page) = (left, false);
        'stretch: while left > 0 {
            // An instruction that ends the stretch did nothing.
            let begun = (at, left);
            let bytes = if (at as usize) < within {
                // SAFETY: `within` leaves room for four bytes. This is where all of the time goes: safe ways to say
                // it take two or three more instructions for each one of the game.
                #[allow(unsafe_code)]
                u32::from_le(unsafe { code.as_ptr().add(at as usize).cast::<u32>().read_unaligned() })
            } else if let Some(bytes) = memory.code(at) {
                bytes
            } else {
                left_page = true;
                break 'stretch;
            };
            let opcode = bytes as u8;
            // Worked out where they are needed, as not all instructions have them.
            macro_rules! first {
                () => { (bytes >> 8 & 0xFF) };
            }
            macro_rules! operand {
                () => { (bytes >> 8 & 0xFFFF) };
            }

            macro_rules! nz {
                ($value:expr, $wide:expr) => {{
                    let value: u32 = $value;
                    (zero, sign) = if $wide { (value, value) } else { (value & 0xFF, value << 8) };
                }};
            }
            macro_rules! set_a {
                ($value:expr) => {{
                    let value: u32 = $value;
                    a = if wide!(a) { value & 0xFFFF } else { a & 0xFF00 | value & 0xFF };
                    nz!(value & 0xFFFF, wide!(a));
                }};
            }
            macro_rules! set_index {
                ($register:ident, $value:expr) => {{
                    $register = $value & if wide!(x) { 0xFFFF } else { 0xFF };
                    nz!($register, wide!(x));
                }};
            }
            // The value, after its clocks were added. What is not there ends the stretch.
            macro_rules! got {
                ($got:expr) => {{
                    let got: (u32, i32) = $got;
                    if got.0 == NOWHERE {
                        (at, left) = begun;
                        break 'stretch;
                    }
                    left = got.1;
                    got.0
                }};
            }
            macro_rules! read {
                (low $address:expr, $wide:expr) => { got!(memory.read_low($address, $wide, left)) };
                ($address:expr, $wide:expr) => {{
                    let address: u32 = $address;
                    got!(memory.read(address & 0xFF_FFFF, $wide, left))
                }};
            }
            macro_rules! write {
                (low $address:expr, $value:expr, $wide:expr) => {{
                    let _ = got!(memory.write_low($address, $value, $wide, left));
                }};
                ($address:expr, $value:expr, $wide:expr) => {{
                    let address: u32 = $address;
                    let _ = got!(memory.write(address & 0xFF_FFFF, $value, $wide, left));
                }};
            }
            // Where the operand of an instruction is.
            macro_rules! address {
                (direct) => {{
                    at += 2;
                    left -= direct;
                    (d + first!()) & 0xFFFF
                }};
                (direct $index:ident) => {{
                    at += 2;
                    left -= direct + idle;
                    (d + first!() + $index) & 0xFFFF
                }};
                (absolute) => {{
                    at += 3;
                    left -= 3 * fetch;
                    bank | operand!()
                }};
                (absolute $index:ident $access:ident) => {{
                    at += 3;
                    left -= 3 * fetch;
                    address!(indexed (operand!()) $index $access)
                }};
                // It takes another cycle for a write, for a 16-bit index, and when it crosses a page.
                (indexed ($base:expr) $index:ident read) => {{
                    let base: u32 = $base;
                    if wide!(x) || (base & 0xFF) + $index > 0xFF {
                        left -= idle;
                    }
                    bank + base + $index
                }};
                (indexed ($base:expr) $index:ident write) => {{
                    left -= idle;
                    bank + $base + $index
                }};
                (long $index:expr) => {{
                    at += 4;
                    left -= 4 * fetch;
                    (bytes >> 8) + $index
                }};
                (pointer) => {{
                    let from = address!(direct);
                    read!(low from, true)
                }};
                (indirect) => {
                    bank | address!(pointer)
                };
                (indirect y $access:ident) => {{
                    let base = address!(pointer);
                    address!(indexed (base) y $access)
                }};
                (indirect_long $index:expr) => {{
                    let from = address!(direct);
                    let word = read!(low from, true);
                    (word | read!(low (from + 2) & 0xFFFF, false) << 16) + $index
                }};
                (stack) => {{
                    at += 2;
                    left -= 2 * fetch + idle;
                    (s + first!()) & 0xFFFF
                }};
            }
            macro_rules! immediate {
                ($wide:expr) => {{
                    if $wide {
                        at += 3;
                        left -= 3 * fetch;
                        operand!()
                    } else {
                        at += 2;
                        left -= 2 * fetch;
                        first!()
                    }
                }};
            }
            // Reads the operand of an instruction for A, or for X and Y.
            macro_rules! with_a {
                (direct $($index:ident)?) => {{
                    let from = address!(direct $($index)?);
                    read!(low from, wide!(a))
                }};
                (stack) => {{
                    let from = address!(stack);
                    read!(low from, wide!(a))
                }};
                ($($mode:tt)+) => {{
                    let from = address!($($mode)+);
                    read!(from, wide!(a))
                }};
            }
            macro_rules! with_index {
                (direct $($index:ident)?) => {{
                    let from = address!(direct $($index)?);
                    read!(low from, wide!(x))
                }};
                ($($mode:tt)+) => {{
                    let from = address!($($mode)+);
                    read!(from, wide!(x))
                }};
            }
            macro_rules! store {
                ($value:expr, $wide:expr, direct $($index:ident)?) => {{
                    let to = address!(direct $($index)?);
                    write!(low to, $value, $wide);
                }};
                ($value:expr, $wide:expr, $($mode:tt)+) => {{
                    let to = address!($($mode)+);
                    write!(to, $value, $wide);
                }};
            }
            macro_rules! implied {
                () => {{
                    at += 1;
                    left -= fetch + idle;
                }};
            }
            macro_rules! back {
                () => {{
                    let now = (at, a ^ x << 8 ^ y << 16);
                    backs += 1;
                    if now == seen || backs == MOST_BACK {
                        break 'stretch;
                    }
                    seen = now;
                }};
            }
            macro_rules! branch {
                ($taken:expr) => {{
                    at += 2;
                    left -= 2 * fetch;
                    if $taken {
                        left -= idle;
                        let to = at.wrapping_add_signed(i32::from(first!() as u8 as i8));
                        at = to;
                        if first!() >= 0x80 {
                            back!();
                            if first!() >= 0xEE && memory.polls() {
                                break 'stretch;
                            }
                        }
                    }
                }};
            }
            macro_rules! compare {
                ($register:expr, $value:expr, $wide:expr) => {{
                    let value: u32 = $value;
                    let register = if $wide { $register } else { $register & 0xFF };
                    carry = u32::from(register >= value);
                    nz!(register.wrapping_sub(value) & 0xFFFF, $wide);
                }};
            }
            // Subtracting is adding with all bits of the value inverted. Decimal mode is not for here.
            macro_rules! add {
                ($value:expr, $inverted:expr) => {{
                    if p & D != 0 {
                        break 'stretch;
                    }
                    let (mask, top) = if wide!(a) { (0xFFFF, 0x8000) } else { (0xFF, 0x80) };
                    let (register, value) = (a & mask, ($value ^ $inverted) & mask);
                    let sum = register + value + carry;
                    carry = u32::from(sum > mask);
                    let overflow = (register ^ sum) & (value ^ sum) & top != 0;
                    p = p & !V | if overflow { V } else { 0 };
                    set_a!(sum & mask);
                }};
            }
            macro_rules! bit {
                ($value:expr) => {{
                    let value: u32 = $value;
                    zero = value & a;
                    sign = if wide!(a) { value } else { value << 8 };
                    p = p & !V | (sign >> 8) & V;
                }};
            }
            // Changes A or a byte or word of the lowest memory.
            macro_rules! shift {
                ($value:expr, left, $carry:expr) => {{
                    let (value, bit): (u32, u32) = ($value, $carry);
                    carry = value >> if wide!(a) { 15 } else { 7 } & 1;
                    (value << 1 | bit) & if wide!(a) { 0xFFFF } else { 0xFF }
                }};
                ($value:expr, right, $carry:expr) => {{
                    let (value, bit): (u32, u32) = ($value, $carry);
                    carry = value & 1;
                    value >> 1 | bit << if wide!(a) { 15 } else { 7 }
                }};
            }
            macro_rules! modify {
                (|$value:ident| $change:expr, direct $($index:ident)?) => {{
                    let to = address!(direct $($index)?);
                    modify!(to, |$value| $change, read_low, write_low);
                }};
                (|$value:ident| $change:expr, $($mode:tt)+) => {{
                    let to = address!($($mode)+) & 0xFF_FFFF;
                    modify!(to, |$value| $change, read, write);
                }};
                ($to:ident, |$value:ident| $change:expr, $read:ident, $write:ident) => {{
                    let $value = got!(memory.$read($to, wide!(a), left));
                    let before = carry;
                    let value: u32 = $change;
                    let took = memory.$write($to, value, wide!(a), left - idle);
                    if took.0 == NOWHERE {
                        carry = before;
                        (at, left) = begun;
                        break 'stretch;
                    }
                    nz!(value & 0xFFFF, wide!(a));
                    left = took.1;
                }};
            }
            macro_rules! masked_a {
                () => {
                    if wide!(a) { a } else { a & 0xFF }
                };
            }
            // TSB and TRB only change Z.
            macro_rules! test {
                (|$value:ident| $change:expr, direct) => {{
                    let to = address!(direct);
                    test!(to, |$value| $change, read_low, write_low);
                }};
                (|$value:ident| $change:expr, absolute) => {{
                    let to = address!(absolute);
                    test!(to, |$value| $change, read, write);
                }};
                ($to:ident, |$value:ident| $change:expr, $read:ident, $write:ident) => {{
                    let $value = got!(memory.$read($to, wide!(a), left));
                    let _ = got!(memory.$write($to, $change, wide!(a), left - idle));
                    zero = $value & masked_a!();
                }};
            }
            macro_rules! push {
                ($value:expr, $wide:expr) => {{
                    let to = if $wide { s.wrapping_sub(1) & 0xFFFF } else { s };
                    write!(low to, $value, $wide);
                    s = to.wrapping_sub(1) & 0xFFFF;
                }};
            }
            macro_rules! pull {
                ($wide:expr) => {{
                    let value = read!(low (s + 1) & 0xFFFF, $wide);
                    s = (s + if $wide { 2 } else { 1 }) & 0xFFFF;
                    value
                }};
            }
            // Puts the flags together, and takes them apart.
            macro_rules! flags {
                () => {
                    p & !(N | Z | C) | sign >> 8 & N | if zero == 0 { Z } else { 0 } | carry
                };
            }
            macro_rules! set_flags {
                ($value:expr) => {{
                    let masked = p & I != 0;
                    p = $value;
                    if masked && p & I == 0 {
                        // An interrupt can be waiting for this, so this is the last instruction.
                        unused += left;
                        left = 0;
                    }
                    (zero, sign, carry) = (!p & Z, p << 8, p & C);
                    if !wide!(x) {
                        (x, y) = (x & 0xFF, y & 0xFF);
                    }
                }};
            }

            match opcode {
                0xE8 => { set_index!(x, x + 1); implied!() }
                0xC8 => { set_index!(y, y + 1); implied!() }
                0xCA => { set_index!(x, x.wrapping_sub(1)); implied!() }
                0x88 => { set_index!(y, y.wrapping_sub(1)); implied!() }
                0xAA => { set_index!(x, a); implied!() }
                0xA8 => { set_index!(y, a); implied!() }
                0x9B => { set_index!(y, x); implied!() }
                0xBB => { set_index!(x, y); implied!() }
                0xBA => { set_index!(x, s); implied!() }
                0x8A => { set_a!(x); implied!() }
                0x98 => { set_a!(y); implied!() }
                0x1A => { set_a!(masked_a!() + 1); implied!() }
                0x3A => { set_a!(masked_a!().wrapping_sub(1)); implied!() }
                0x0A => { set_a!(shift!(masked_a!(), left, 0)); implied!() }
                0x2A => { set_a!(shift!(masked_a!(), left, carry)); implied!() }
                0x4A => { set_a!(shift!(masked_a!(), right, 0)); implied!() }
                0x6A => { set_a!(shift!(masked_a!(), right, carry)); implied!() }
                0x18 => { carry = 0; implied!() }
                0x38 => { carry = 1; implied!() }
                0xEA => implied!(),
                0xEB => {
                    a = (a << 8 | a >> 8) & 0xFFFF;
                    nz!(a, false);
                    implied!();
                    left -= idle;
                }
                // Mostly only the sizes change.
                0xC2 if first!() & !(M | X) == 0 => {
                    p &= !first!();
                    at += 2;
                    left -= 2 * fetch + idle;
                }
                0xE2 if first!() & !(M | X) == 0 => {
                    p |= first!();
                    if !wide!(x) {
                        (x, y) = (x & 0xFF, y & 0xFF);
                    }
                    at += 2;
                    left -= 2 * fetch + idle;
                }
                0xC2 | 0xE2 => {
                    let before = flags!();
                    set_flags!(if opcode == 0xC2 { before & !first!() } else { before | first!() });
                    at += 2;
                    left -= 2 * fetch + idle;
                }
                0x5B => { d = a; direct = direct_clocks!(); nz!(d, true); implied!() }
                0x7B => { a = d; nz!(a, true); implied!() }

                0x10 => branch!(sign & 0x8000 == 0),
                0x30 => branch!(sign & 0x8000 != 0),
                0x90 => branch!(carry == 0),
                0xB0 => branch!(carry != 0),
                0xD0 => branch!(zero != 0),
                0xF0 => branch!(zero == 0),
                0x50 => branch!(p & V == 0),
                0x70 => branch!(p & V != 0),
                0x80 => branch!(true),
                0x4C => {
                    left -= 3 * fetch;
                    let is_back = operand!() <= at + u32::from(start);
                    at = operand!().wrapping_sub(start.into()) & 0xFFFF;
                    if is_back {
                        back!();
                    }
                }
                0x82 => {
                    at = (at + 3 + operand!()) & 0xFFFF;
                    left -= 3 * fetch + idle;
                    if operand!() & 0x8000 != 0 {
                        back!();
                    }
                }
                0x20 => {
                    push!(at + 2 + u32::from(start), true);
                    at = operand!().wrapping_sub(start.into()) & 0xFFFF;
                    left -= 3 * fetch + idle;
                }
                0x60 => {
                    at = (pull!(true) + 1).wrapping_sub(start.into()) & 0xFFFF;
                    left -= fetch + 3 * idle;
                }
                0x6C => {
                    at = read!(operand!(), true).wrapping_sub(start.into()) & 0xFFFF;
                    left -= 3 * fetch;
                    back!();
                }
                0x7C => {
                    let from = u32::from(self.pbr) << 16 | (operand!() + x) & 0xFFFF;
                    at = read!(from, true).wrapping_sub(start.into()) & 0xFFFF;
                    left -= 3 * fetch + idle;
                    back!();
                }
                0xFC => {
                    let from = u32::from(self.pbr) << 16 | (operand!() + x) & 0xFFFF;
                    let to = read!(from, true);
                    push!(at + 2 + u32::from(start), true);
                    at = to.wrapping_sub(start.into()) & 0xFFFF;
                    left -= 3 * fetch + idle;
                }
                // These mostly go to another page of the program. In the same bank, the page is as good as before.
                0xDC => {
                    let from = self.pbr;
                    let to = read!(operand!(), true);
                    self.pbr = read!((operand!() + 2) & 0xFFFF, false) as u8;
                    at = to.wrapping_sub(start.into()) & 0xFFFF;
                    left -= 3 * fetch;
                    if self.pbr != from {
                        left_page = true;
                        break 'stretch;
                    }
                }
                0x5C => {
                    let from = self.pbr;
                    self.pbr = (bytes >> 24) as u8;
                    at = operand!().wrapping_sub(start.into()) & 0xFFFF;
                    left -= 4 * fetch;
                    if self.pbr != from {
                        left_page = true;
                        break 'stretch;
                    }
                }
                0x22 => {
                    let from = self.pbr;
                    // The program's bank, and then the address of the last byte.
                    let last = at + 3 + u32::from(start);
                    let top = s;
                    write!(low top, u32::from(self.pbr), false);
                    write!(low top.wrapping_sub(2) & 0xFFFF, last, true);
                    s = top.wrapping_sub(3) & 0xFFFF;
                    self.pbr = (bytes >> 24) as u8;
                    at = operand!().wrapping_sub(start.into()) & 0xFFFF;
                    left -= 4 * fetch + idle;
                    if self.pbr != from {
                        left_page = true;
                        break 'stretch;
                    }
                }
                0x6B => {
                    let from = self.pbr;
                    let to = read!(low (s + 1) & 0xFFFF, true);
                    self.pbr = read!(low (s + 3) & 0xFFFF, false) as u8;
                    s = (s + 3) & 0xFFFF;
                    at = (to + 1).wrapping_sub(start.into()) & 0xFFFF;
                    left -= fetch + 2 * idle;
                    if self.pbr != from {
                        left_page = true;
                        break 'stretch;
                    }
                }
                0x54 | 0x44 => {
                    let to = first!() << 16;
                    // All but the last byte at once.
                    if opcode == 0x54 && wide!(x) && a > 1 {
                        let each = (3 * fetch + 2 * idle) as u32;
                        let (count, took) = memory.copy((bytes & 0xFF_0000) | x, to | y, a, each, left as u32);
                        if count != 0 {
                            (x, y, a) = ((x + count) & 0xFFFF, (y + count) & 0xFFFF, a - count);
                            bank = to;
                            left -= took as i32;
                            // From the caller it goes on in the same place. In here, the compiler would make
                            // this path a part of every instruction.
                            left_page = true;
                            break 'stretch;
                        }
                    }
                    let value = read!((bytes & 0xFF_0000) | x, false);
                    write!(to | y, value, false);
                    bank = to;
                    let mask = if wide!(x) { 0xFFFF } else { 0xFF };
                    let step = if opcode == 0x54 { 1 } else { u32::MAX };
                    (x, y) = (x.wrapping_add(step) & mask, y.wrapping_add(step) & mask);
                    a = a.wrapping_sub(1) & 0xFFFF;
                    left -= 3 * fetch + 2 * idle;
                    if a == 0xFFFF {
                        at += 3;
                    }
                }

                0x48 => { push!(a, wide!(a)); implied!() }
                0xDA => { push!(x, wide!(x)); implied!() }
                0x5A => { push!(y, wide!(x)); implied!() }
                0x08 => { push!(flags!(), false); implied!() }
                0x8B => { push!(bank >> 16, false); implied!() }
                0x4B => { push!(u32::from(self.pbr), false); implied!() }
                0x0B => { push!(d, true); implied!() }
                0x2B => {
                    d = pull!(true);
                    direct = direct_clocks!();
                    nz!(d, true);
                    implied!();
                    left -= idle;
                }
                0xF4 => { push!(operand!(), true); at += 3; left -= 3 * fetch }
                0xD4 => {
                    let value = read!(low (d + first!()) & 0xFFFF, true);
                    push!(value, true);
                    at += 2;
                    left -= direct;
                }
                0x62 => {
                    push!((at + 3 + u32::from(start) + operand!()) & 0xFFFF, true);
                    at += 3;
                    left -= 3 * fetch + idle;
                }
                0x3B => { a = s; nz!(a, true); implied!() }
                0x1B => { s = a; implied!() }
                0x9A => { s = x; implied!() }
                0x68 => { set_a!(pull!(wide!(a))); implied!(); left -= idle }
                0xFA => { set_index!(x, pull!(wide!(x))); implied!(); left -= idle }
                0x7A => { set_index!(y, pull!(wide!(x))); implied!(); left -= idle }
                0x28 => { set_flags!(pull!(false)); implied!(); left -= idle }
                0xAB => { bank = pull!(false) << 16; nz!(bank >> 16, false); implied!(); left -= idle }

                0xA9 => set_a!(immediate!(wide!(a))),
                0xA5 => set_a!(with_a!(direct)),
                0xB5 => set_a!(with_a!(direct x)),
                0xAD => set_a!(with_a!(absolute)),
                0xBD => set_a!(with_a!(absolute x read)),
                0xB9 => set_a!(with_a!(absolute y read)),
                0xAF => set_a!(with_a!(long 0)),
                0xBF => set_a!(with_a!(long x)),
                0xB2 => set_a!(with_a!(indirect)),
                0xB1 => set_a!(with_a!(indirect y read)),
                0xA7 => set_a!(with_a!(indirect_long 0)),
                0xB7 => set_a!(with_a!(indirect_long y)),
                0xA3 => set_a!(with_a!(stack)),
                0xA2 => set_index!(x, immediate!(wide!(x))),
                0xA6 => set_index!(x, with_index!(direct)),
                0xB6 => set_index!(x, with_index!(direct y)),
                0xAE => set_index!(x, with_index!(absolute)),
                0xBE => set_index!(x, with_index!(absolute y read)),
                0xA0 => set_index!(y, immediate!(wide!(x))),
                0xA4 => set_index!(y, with_index!(direct)),
                0xB4 => set_index!(y, with_index!(direct x)),
                0xAC => set_index!(y, with_index!(absolute)),
                0xBC => set_index!(y, with_index!(absolute x read)),

                0x29 => set_a!(a & immediate!(wide!(a))),
                0x25 => set_a!(a & with_a!(direct)),
                0x35 => set_a!(a & with_a!(direct x)),
                0x31 => set_a!(a & with_a!(indirect y read)),
                0x37 => set_a!(a & with_a!(indirect_long y)),
                0x2D => set_a!(a & with_a!(absolute)),
                0x3D => set_a!(a & with_a!(absolute x read)),
                0x39 => set_a!(a & with_a!(absolute y read)),
                0x3F => set_a!(a & with_a!(long x)),
                0x09 => set_a!(a | immediate!(wide!(a))),
                0x05 => set_a!(a | with_a!(direct)),
                0x15 => set_a!(a | with_a!(direct x)),
                0x11 => set_a!(a | with_a!(indirect y read)),
                0x17 => set_a!(a | with_a!(indirect_long y)),
                0x0D => set_a!(a | with_a!(absolute)),
                0x1D => set_a!(a | with_a!(absolute x read)),
                0x19 => set_a!(a | with_a!(absolute y read)),
                0x49 => set_a!(a ^ immediate!(wide!(a))),
                0x45 => set_a!(a ^ with_a!(direct)),
                0x55 => set_a!(a ^ with_a!(direct x)),
                0x4D => set_a!(a ^ with_a!(absolute)),
                0x5D => set_a!(a ^ with_a!(absolute x read)),
                0x59 => set_a!(a ^ with_a!(absolute y read)),
                0x89 => zero = a & immediate!(wide!(a)),
                0x24 => bit!(with_a!(direct)),
                0x34 => bit!(with_a!(direct x)),
                0x2C => bit!(with_a!(absolute)),
                0x3C => {
                    // BMI after it, as in the loop of `scan`.
                    if bytes >> 24 == 0x30 && left != tried {
                        (is_scan, tried) = (true, left);
                        break 'stretch;
                    }
                    bit!(with_a!(absolute x read));
                }

                0xC9 => compare!(a, immediate!(wide!(a)), wide!(a)),
                0xC5 => compare!(a, with_a!(direct), wide!(a)),
                0xD5 => compare!(a, with_a!(direct x), wide!(a)),
                0xD1 => compare!(a, with_a!(indirect y read), wide!(a)),
                0xD7 => compare!(a, with_a!(indirect_long y), wide!(a)),
                0xCD => compare!(a, with_a!(absolute), wide!(a)),
                0xDD => compare!(a, with_a!(absolute x read), wide!(a)),
                0xD9 => compare!(a, with_a!(absolute y read), wide!(a)),
                0xCF => compare!(a, with_a!(long 0), wide!(a)),
                0xDF => compare!(a, with_a!(long x), wide!(a)),
                0xE0 => compare!(x, immediate!(wide!(x)), wide!(x)),
                0xE4 => compare!(x, with_index!(direct), wide!(x)),
                0xEC => compare!(x, with_index!(absolute), wide!(x)),
                0xC0 => compare!(y, immediate!(wide!(x)), wide!(x)),
                0xC4 => compare!(y, with_index!(direct), wide!(x)),
                0xCC => compare!(y, with_index!(absolute), wide!(x)),

                // ADC and SBC.
                0x69 => add!(immediate!(wide!(a)), 0),
                0x65 => add!(with_a!(direct), 0),
                0x75 => add!(with_a!(direct x), 0),
                0x71 => add!(with_a!(indirect y read), 0),
                0x77 => add!(with_a!(indirect_long y), 0),
                0x6D => add!(with_a!(absolute), 0),
                0x7D => add!(with_a!(absolute x read), 0),
                0x79 => add!(with_a!(absolute y read), 0),
                0x6F => add!(with_a!(long 0), 0),
                0x7F => add!(with_a!(long x), 0),
                0xE9 => add!(immediate!(wide!(a)), 0xFFFF),
                0xE5 => add!(with_a!(direct), 0xFFFF),
                0xF5 => add!(with_a!(direct x), 0xFFFF),
                0xF1 => add!(with_a!(indirect y read), 0xFFFF),
                0xF7 => add!(with_a!(indirect_long y), 0xFFFF),
                0xED => add!(with_a!(absolute), 0xFFFF),
                0xFD => add!(with_a!(absolute x read), 0xFFFF),
                0xF9 => add!(with_a!(absolute y read), 0xFFFF),
                0xEF => add!(with_a!(long 0), 0xFFFF),

                0x85 => store!(a, wide!(a), direct),
                0x95 => store!(a, wide!(a), direct x),
                0x8D => store!(a, wide!(a), absolute),
                0x9D => store!(a, wide!(a), absolute x write),
                0x99 => store!(a, wide!(a), absolute y write),
                0x8F => store!(a, wide!(a), long 0),
                0x9F => store!(a, wide!(a), long x),
                0x92 => store!(a, wide!(a), indirect),
                0x91 => store!(a, wide!(a), indirect y write),
                0x87 => store!(a, wide!(a), indirect_long 0),
                0x97 => store!(a, wide!(a), indirect_long y),
                0x86 => store!(x, wide!(x), direct),
                0x96 => store!(x, wide!(x), direct y),
                0x8E => store!(x, wide!(x), absolute),
                0x84 => store!(y, wide!(x), direct),
                0x94 => store!(y, wide!(x), direct x),
                0x8C => store!(y, wide!(x), absolute),
                0x64 => store!(0, wide!(a), direct),
                0x74 => store!(0, wide!(a), direct x),
                0x9C => store!(0, wide!(a), absolute),
                0x9E => store!(0, wide!(a), absolute x write),

                0xE6 => modify!(|value| value + 1, direct),
                0xF6 => modify!(|value| value + 1, direct x),
                0xEE => modify!(|value| value + 1, absolute),
                0xFE => modify!(|value| value + 1, absolute x write),
                0xC6 => modify!(|value| value.wrapping_sub(1), direct),
                0xD6 => modify!(|value| value.wrapping_sub(1), direct x),
                0xCE => modify!(|value| value.wrapping_sub(1), absolute),
                0xDE => modify!(|value| value.wrapping_sub(1), absolute x write),
                0x06 => modify!(|value| shift!(value, left, 0), direct),
                0x26 => modify!(|value| shift!(value, left, carry), direct),
                0x46 => modify!(|value| shift!(value, right, 0), direct),
                0x66 => modify!(|value| shift!(value, right, carry), direct),
                0x0E => modify!(|value| shift!(value, left, 0), absolute),
                0x2E => modify!(|value| shift!(value, left, carry), absolute),
                0x4E => modify!(|value| shift!(value, right, 0), absolute),
                0x6E => modify!(|value| shift!(value, right, carry), absolute),
                0x04 => test!(|value| value | masked_a!(), direct),
                0x0C => test!(|value| value | masked_a!(), absolute),
                0x14 => test!(|value| value & !masked_a!(), direct),
                0x1C => test!(|value| value & !masked_a!(), absolute),
                // All of them by name, so that the compiler does not check whether an opcode is in its table.
                0x00 | 0x01 | 0x02 | 0x03 | 0x07 | 0x0F | 0x12 | 0x13 | 0x16 | 0x1E | 0x1F | 0x21 | 0x23
                | 0x27 | 0x2F | 0x32 | 0x33 | 0x36 | 0x3E | 0x40 | 0x41 | 0x42 | 0x43 | 0x47 | 0x4F | 0x51
                | 0x52 | 0x53 | 0x56 | 0x57 | 0x58 | 0x5E | 0x5F | 0x61 | 0x63 | 0x67 | 0x72 | 0x73 | 0x76
                | 0x78 | 0x7E | 0x81 | 0x83 | 0x93 | 0xA1 | 0xB3 | 0xB8 | 0xC1 | 0xC3 | 0xC7 | 0xCB | 0xD2
                | 0xD3 | 0xD8 | 0xDB | 0xE1 | 0xE3 | 0xE7 | 0xF2 | 0xF3 | 0xF8 | 0xFB | 0xFF => break 'stretch,
            }
        }
            // Not in the loop, so that this does not take registers from it.
            if is_scan {
                is_scan = false;
                if p & (M | X) == 0
                    && let Some(code) = code.get((at & 0xFFFF) as usize..)
                    && let Some(rounds) = scan::rounds(memory, code, bank, [a, x, y], (d, direct), fetch, left)
                {
                    (a, x, y, left) = (rounds.a, rounds.x, rounds.y, rounds.left);
                    // There is no other round for now.
                    tried = left;
                    p = p & !V | if rounds.overflow { V } else { 0 };
                    (zero, sign, carry) = (rounds.compared, rounds.compared, u32::from(rounds.is_over));
                    at += if rounds.is_over { scan::LEN as u32 } else { 0 };
                }
                continue;
            }
            // The values of a page are only worked out for each page.
            self.pc = start.wrapping_add(at as u16);
            if left_page {
                // An instruction can be in two pages, and is not for here then.
                if left == entered {
                    break;
                }
                let Some(next) = memory.page(self.location(), rom) else { break };
                page = next;
                at = u32::from(self.pc.wrapping_sub(page.start));
            } else if left <= 0 && unused == 0 && let Some(more) = memory.go_on(left, page.fetch, p & I == 0) {
                left = more;
            } else {
                break;
            }
        }
        done.left = left + unused;
        done.went_back = backs != 0;

        p = p & !(N | Z | C) | sign >> 8 & N | if zero == 0 { Z } else { 0 } | carry;
        (self.d, self.dbr) = (d as u16, (bank >> 16) as u8);
        (self.p, self.a, self.x, self.y, self.s) = (p as u8, a as u16, x as u16, y as u16, s as u16);
        done
    }
}
