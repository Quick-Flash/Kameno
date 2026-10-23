/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! SM83 instruction execution: opcode dispatch and CB-prefixed operations.

#![allow(unsafe_op_in_unsafe_fn)]

use crate::core::*;
use crate::peripherals::__gb_advance_peripherals;
use crate::lcd::*;
use crate::timing::*;

/// Machine cycles (T-cycles) for each opcode, before branch and interrupt adjustments.
const OP_CYCLES: [u8; 256] = [
        4,
        12,
        8,
        8,
        4,
        4,
        8,
        4,
        20,
        8,
        8,
        8,
        4,
        4,
        8,
        4,
        4,
        12,
        8,
        8,
        4,
        4,
        8,
        4,
        12,
        8,
        8,
        8,
        4,
        4,
        8,
        4,
        8,
        12,
        8,
        8,
        4,
        4,
        8,
        4,
        8,
        8,
        8,
        8,
        4,
        4,
        8,
        4,
        8,
        12,
        8,
        8,
        12,
        12,
        12,
        4,
        8,
        8,
        8,
        8,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        8,
        8,
        8,
        8,
        8,
        8,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        4,
        4,
        4,
        4,
        4,
        4,
        8,
        4,
        8,
        12,
        12,
        16,
        12,
        16,
        8,
        16,
        8,
        16,
        12,
        8,
        12,
        24,
        8,
        16,
        8,
        12,
        12,
        0,
        12,
        16,
        8,
        16,
        8,
        16,
        12,
        0,
        12,
        0,
        8,
        16,
        12,
        12,
        8,
        0,
        0,
        16,
        8,
        16,
        16,
        4,
        16,
        0,
        0,
        0,
        8,
        16,
        12,
        12,
        8,
        4,
        0,
        16,
        8,
        16,
        12,
        8,
        16,
        4,
        0,
        0,
        8,
        16,
    ];

/// CB-prefixed cycles: (HL) operands take 16 (BIT b,(HL) takes 12), register operands 8.
const fn cb_cycles(cbop: usize) -> u8 {
    if cbop & 0x7 != 6 {
        8
    } else if cbop >> 6 == 1 {
        12
    } else {
        16
    }
}

/// Extra T-cycles when a conditional branch is taken (JR/JP +4, CALL/RET +12).
const fn taken_extra(op: usize) -> u8 {
    match op {
        0x20 | 0x28 | 0x30 | 0x38 | 0xC2 | 0xCA | 0xD2 | 0xDA => 4,
        0xC0 | 0xC4 | 0xC8 | 0xCC | 0xD0 | 0xD4 | 0xD8 | 0xDC => 12,
        _ => 0,
    }
}

const fn build_cycles() -> [[u8; 2]; 512] {
    let mut table = [[0u8; 2]; 512];
    let mut op = 0;
    while op < 256 {
        table[op] = [OP_CYCLES[op], OP_CYCLES[op] + taken_extra(op)];
        table[256 + op] = [cb_cycles(op), cb_cycles(op)];
        op += 1;
    }
    table
}

/// Single cycle lookup: `[not taken, taken]` for base opcodes (0..256) and
/// CB-prefixed opcodes (256..512, never conditional).
const CYCLES: [[u8; 2]; 512] = build_cycles();

/// CB-prefixed operations. The operand is read once and written back once.
pub(crate) unsafe fn __gb_execute_cb(gb: &mut gb_s) -> u8 {
    let cbop = __gb_read(gb, gb.cpu_reg.pc.reg);
    gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
    let r = cbop & 0x7;
    let b = (cbop >> 3) & 0x7;
    let val = r8_read(gb, r);
    match cbop >> 6 {
        0 => {
            let result = rot_shift(gb, b, val);
            r8_write(gb, r, result);
        }
        1 => cb_bit(gb, b, val),
        2 => r8_write(gb, r, val & !(1u8 << b)),
        _ => r8_write(gb, r, val | (1u8 << b)),
    }
    CYCLES[256 + cbop as usize][0]
}

/// CB 0x00-0x3F: RLC, RRC, RL, RR, SLA, SRA, SWAP, SRL. `op` is opcode bits 3-5.
unsafe fn rot_shift(gb: &mut gb_s, op: u8, val: u8) -> u8 {
    let carry_in = gb.cpu_reg.f.f_bits.c();
    let (result, carry) = match op {
        0 => (val.rotate_left(1), val >> 7),
        1 => (val.rotate_right(1), val & 1),
        2 => ((val << 1) | carry_in, val >> 7),
        3 => ((val >> 1) | (carry_in << 7), val & 1),
        4 => (val << 1, val >> 7),
        5 => ((val >> 1) | (val & 0x80), val & 1),
        6 => (val.rotate_left(4), 0),
        _ => (val >> 1, val & 1),
    };
    gb.cpu_reg.f.reg = 0;
    gb.cpu_reg.f.f_bits.set_c(carry);
    gb.cpu_reg.f.f_bits.set_z((result == 0) as u8);
    result
}

/// BIT b: Z from the bit, N clear, H set; C unchanged.
unsafe fn cb_bit(gb: &mut gb_s, b: u8, val: u8) {
    gb.cpu_reg.f.f_bits.set_z(((val >> b) & 1 == 0) as u8);
    gb.cpu_reg.f.f_bits.set_n(0);
    gb.cpu_reg.f.f_bits.set_h(1);
}

/// Clears HALT and, when IME allows, services the highest-priority pending interrupt.
/// Returns the extra cycles the service costs.
unsafe fn service_interrupt(gb: &mut gb_s) -> u32 {
    gb.flags.gb_halt = false;
    let mut interrupt_cycles: u32 = 0;
    if gb.flags.gb_ime {
        interrupt_cycles = 20;
        if gb.flags.gb_ime {
            gb.flags.gb_ime = (false_0 != 0) as bool;
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                gb.cpu_reg.sp.reg as u32,
                gb.cpu_reg.pc.bytes.p,
            );
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                gb.cpu_reg.sp.reg as u32,
                gb.cpu_reg.pc.bytes.c,
            );
            if gb.interrupt_flag()
                & gb.interrupt_enable()
                & Interrupt::VBlank.mask()
                != 0
            {
                gb.cpu_reg.pc.reg = VBLANK_INTR_ADDR as u16;
                gb.set_interrupt_flag((gb.interrupt_flag() ^ Interrupt::VBlank.mask()));
            } else if gb.interrupt_flag()
                & gb.interrupt_enable()
                & Interrupt::LcdStat.mask()
                != 0
            {
                gb.cpu_reg.pc.reg = LCDC_INTR_ADDR as u16;
                gb.set_interrupt_flag((gb.interrupt_flag() ^ Interrupt::LcdStat.mask()));
            } else if gb.interrupt_flag()
                & gb.interrupt_enable()
                & Interrupt::Timer.mask()
                != 0
            {
                gb.cpu_reg.pc.reg = TIMER_INTR_ADDR as u16;
                gb.set_interrupt_flag((gb.interrupt_flag() ^ Interrupt::Timer.mask()));
            } else if gb.interrupt_flag()
                & gb.interrupt_enable()
                & Interrupt::Serial.mask()
                != 0
            {
                gb.cpu_reg.pc.reg = SERIAL_INTR_ADDR as u16;
                gb.set_interrupt_flag((gb.interrupt_flag() ^ Interrupt::Serial.mask()));
            } else if gb.interrupt_flag()
                & gb.interrupt_enable()
                & Interrupt::Joypad.mask()
                != 0
            {
                gb.cpu_reg.pc.reg = CONTROL_INTR_ADDR as u16;
                gb.set_interrupt_flag((gb.interrupt_flag() ^ Interrupt::Joypad.mask()));
            }
        }
    }
    interrupt_cycles
}

/// Reads an 8-bit operand in SM83 encoding order: B C D E H L (HL) A.
unsafe fn r8_read(gb: &mut gb_s, index: u8) -> u8 {
    match index & 7 {
        0 => gb.cpu_reg.bc.bytes.b,
        1 => gb.cpu_reg.bc.bytes.c,
        2 => gb.cpu_reg.de.bytes.d,
        3 => gb.cpu_reg.de.bytes.e,
        4 => gb.cpu_reg.hl.bytes.h,
        5 => gb.cpu_reg.hl.bytes.l,
        6 => __gb_read(gb, gb.cpu_reg.hl.reg),
        _ => gb.cpu_reg.a,
    }
}

/// Writes an 8-bit operand in SM83 encoding order: B C D E H L (HL) A.
unsafe fn r8_write(gb: &mut gb_s, index: u8, value: u8) {
    match index & 7 {
        0 => gb.cpu_reg.bc.bytes.b = value,
        1 => gb.cpu_reg.bc.bytes.c = value,
        2 => gb.cpu_reg.de.bytes.d = value,
        3 => gb.cpu_reg.de.bytes.e = value,
        4 => gb.cpu_reg.hl.bytes.h = value,
        5 => gb.cpu_reg.hl.bytes.l = value,
        6 => __gb_write(gb, gb.cpu_reg.hl.reg as u32, value),
        _ => gb.cpu_reg.a = value,
    }
}

/// Condition code from opcode bits 3-4: NZ, Z, NC, C.
unsafe fn cond_met(gb: &gb_s, opcode: u8) -> bool {
    match (opcode >> 3) & 3 {
        0 => gb.cpu_reg.f.f_bits.z() == 0,
        1 => gb.cpu_reg.f.f_bits.z() != 0,
        2 => gb.cpu_reg.f.f_bits.c() == 0,
        _ => gb.cpu_reg.f.f_bits.c() != 0,
    }
}

/// Reads a 16-bit immediate, low byte first.
unsafe fn read_imm16(gb: &mut gb_s) -> (u8, u8) {
    let lo = __gb_read(gb, gb.cpu_reg.pc.reg);
    gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
    let hi = __gb_read(gb, gb.cpu_reg.pc.reg);
    gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
    (lo, hi)
}

unsafe fn set_pc(gb: &mut gb_s, lo: u8, hi: u8) {
    gb.cpu_reg.pc.bytes.c = lo;
    gb.cpu_reg.pc.bytes.p = hi;
}

/// Pushes high byte first, then low byte.
unsafe fn push16(gb: &mut gb_s, hi: u8, lo: u8) {
    gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
    __gb_write(gb, gb.cpu_reg.sp.reg as u32, hi);
    gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
    __gb_write(gb, gb.cpu_reg.sp.reg as u32, lo);
}

/// Pops low byte first, then high byte. Returns (lo, hi).
unsafe fn pop16(gb: &mut gb_s) -> (u8, u8) {
    let lo = __gb_read(gb, gb.cpu_reg.sp.reg);
    gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
    let hi = __gb_read(gb, gb.cpu_reg.sp.reg);
    gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
    (lo, hi)
}

/// Register pair in PUSH/POP encoding: BC, DE, HL, AF. Returns (hi, lo).
unsafe fn r16_pair(gb: &gb_s, index: u8) -> (u8, u8) {
    match index & 3 {
        0 => (gb.cpu_reg.bc.bytes.b, gb.cpu_reg.bc.bytes.c),
        1 => (gb.cpu_reg.de.bytes.d, gb.cpu_reg.de.bytes.e),
        2 => (gb.cpu_reg.hl.bytes.h, gb.cpu_reg.hl.bytes.l),
        _ => {
            let f = ((gb.cpu_reg.f.f_bits.z() << 7)
                | (gb.cpu_reg.f.f_bits.n() << 6)
                | (gb.cpu_reg.f.f_bits.h() << 5)
                | (gb.cpu_reg.f.f_bits.c() << 4)) as u8;
            (gb.cpu_reg.a, f)
        }
    }
}

/// Inverse of `r16_pair`. POP AF takes flags from the low byte's top nibble.
unsafe fn set_r16_pair(gb: &mut gb_s, index: u8, hi: u8, lo: u8) {
    match index & 3 {
        0 => {
            gb.cpu_reg.bc.bytes.b = hi;
            gb.cpu_reg.bc.bytes.c = lo;
        }
        1 => {
            gb.cpu_reg.de.bytes.d = hi;
            gb.cpu_reg.de.bytes.e = lo;
        }
        2 => {
            gb.cpu_reg.hl.bytes.h = hi;
            gb.cpu_reg.hl.bytes.l = lo;
        }
        _ => {
            gb.cpu_reg.f.f_bits.set_z((lo >> 7) & 1);
            gb.cpu_reg.f.f_bits.set_n((lo >> 6) & 1);
            gb.cpu_reg.f.f_bits.set_h((lo >> 5) & 1);
            gb.cpu_reg.f.f_bits.set_c((lo >> 4) & 1);
            gb.cpu_reg.a = hi;
        }
    }
}

/// JR e: relative jump, always taken.
unsafe fn jr(gb: &mut gb_s) {
    let offset = __gb_read(gb, gb.cpu_reg.pc.reg) as i8;
    gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
    gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32 + offset as i32) as u16;
}

/// JR cc, e: operand is always read; taken adds 4 cycles.
unsafe fn jr_cc(gb: &mut gb_s, opcode: u8) -> bool {
    let offset = __gb_read(gb, gb.cpu_reg.pc.reg) as i8;
    gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
    if cond_met(gb, opcode) {
        gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32 + offset as i32) as u16;
        true
    } else {
        false
    }
}

/// JP cc, nn: address always read; taken adds 4 cycles.
unsafe fn jp_cc(gb: &mut gb_s, opcode: u8) -> bool {
    let (lo, hi) = read_imm16(gb);
    if cond_met(gb, opcode) {
        set_pc(gb, lo, hi);
        true
    } else {
        false
    }
}

/// CALL nn.
unsafe fn call_nn(gb: &mut gb_s) {
    let (lo, hi) = read_imm16(gb);
    push16(gb, gb.cpu_reg.pc.bytes.p, gb.cpu_reg.pc.bytes.c);
    set_pc(gb, lo, hi);
}

/// CALL cc, nn: address always read; taken pushes and adds 12 cycles.
unsafe fn call_cc(gb: &mut gb_s, opcode: u8) -> bool {
    let (lo, hi) = read_imm16(gb);
    if cond_met(gb, opcode) {
        push16(gb, gb.cpu_reg.pc.bytes.p, gb.cpu_reg.pc.bytes.c);
        set_pc(gb, lo, hi);
        true
    } else {
        false
    }
}

/// RET.
unsafe fn ret(gb: &mut gb_s) {
    let (lo, hi) = pop16(gb);
    set_pc(gb, lo, hi);
}

/// RET cc: taken adds 12 cycles.
unsafe fn ret_cc(gb: &mut gb_s, opcode: u8) -> bool {
    if cond_met(gb, opcode) {
        ret(gb);
        true
    } else {
        false
    }
}

/// RST: push PC, jump to `target` (0x00-0x38).
unsafe fn rst(gb: &mut gb_s, target: u8) {
    push16(gb, gb.cpu_reg.pc.bytes.p, gb.cpu_reg.pc.bytes.c);
    gb.cpu_reg.pc.reg = target as u16;
}

/// 16-bit register by SM83 encoding: BC, DE, HL, SP.
unsafe fn r16_value(gb: &gb_s, index: u8) -> u16 {
    match index & 3 {
        0 => gb.cpu_reg.bc.reg,
        1 => gb.cpu_reg.de.reg,
        2 => gb.cpu_reg.hl.reg,
        _ => gb.cpu_reg.sp.reg,
    }
}

/// LD rr, nn: BC, DE, HL or SP (index 3).
unsafe fn ld_rr_nn(gb: &mut gb_s, index: u8) {
    let (lo, hi) = read_imm16(gb);
    if index & 3 == 3 {
        gb.cpu_reg.sp.bytes.p = lo;
        gb.cpu_reg.sp.bytes.s = hi;
    } else {
        set_r16_pair(gb, index, hi, lo);
    }
}

unsafe fn inc_rr(gb: &mut gb_s, index: u8) {
    match index & 3 {
        0 => gb.cpu_reg.bc.reg = gb.cpu_reg.bc.reg.wrapping_add(1),
        1 => gb.cpu_reg.de.reg = gb.cpu_reg.de.reg.wrapping_add(1),
        2 => gb.cpu_reg.hl.reg = gb.cpu_reg.hl.reg.wrapping_add(1),
        _ => gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1),
    }
}

unsafe fn dec_rr(gb: &mut gb_s, index: u8) {
    match index & 3 {
        0 => gb.cpu_reg.bc.reg = gb.cpu_reg.bc.reg.wrapping_sub(1),
        1 => gb.cpu_reg.de.reg = gb.cpu_reg.de.reg.wrapping_sub(1),
        2 => gb.cpu_reg.hl.reg = gb.cpu_reg.hl.reg.wrapping_sub(1),
        _ => gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1),
    }
}

/// ADD HL, rr: N=0, H from bit 11 carry, C from bit 15 carry.
unsafe fn add_hl(gb: &mut gb_s, value: u16) {
    let hl = gb.cpu_reg.hl.reg;
    let temp = hl as u32 + value as u32;
    gb.cpu_reg.f.f_bits.set_n(0);
    gb.cpu_reg.f.f_bits.set_h(((hl as u32 ^ value as u32 ^ temp) & 0x1000 != 0) as u8);
    gb.cpu_reg.f.f_bits.set_c((temp & 0xffff0000 != 0) as u8);
    gb.cpu_reg.hl.reg = (temp & 0xffff) as u16;
}

/// ADD HL, HL: H uses bit 12 of the shifted result, as the original arm did.
unsafe fn add_hl_hl(gb: &mut gb_s) {
    gb.cpu_reg.f.f_bits.set_c((gb.cpu_reg.hl.reg as i32 & 0x8000 > 0) as u8);
    gb.cpu_reg.hl.reg = ((gb.cpu_reg.hl.reg as i32) << 1) as u16;
    gb.cpu_reg.f.f_bits.set_n(0);
    gb.cpu_reg.f.f_bits.set_h((gb.cpu_reg.hl.reg as i32 & 0x1000 > 0) as u8);
}

/// LD (BC|DE|HL+|HL-), A. Opcode bits 4-5 select the address register; 0x22/0x32 step HL.
unsafe fn ld_rr_ind_a(gb: &mut gb_s, opcode: u8) {
    let address = if opcode >> 4 & 3 == 0 { gb.cpu_reg.bc.reg } else if opcode >> 4 & 3 == 1 { gb.cpu_reg.de.reg } else { gb.cpu_reg.hl.reg };
    __gb_write(gb, address as u32, gb.cpu_reg.a);
    match opcode {
        0x22 => gb.cpu_reg.hl.reg = gb.cpu_reg.hl.reg.wrapping_add(1),
        0x32 => gb.cpu_reg.hl.reg = gb.cpu_reg.hl.reg.wrapping_sub(1),
        _ => {}
    }
}

/// LD A, (BC|DE|HL+|HL-). Opcode bits 4-5 select the address register; 0x2A/0x3A step HL.
unsafe fn ld_a_rr_ind(gb: &mut gb_s, opcode: u8) {
    let address = if opcode >> 4 & 3 == 0 { gb.cpu_reg.bc.reg } else if opcode >> 4 & 3 == 1 { gb.cpu_reg.de.reg } else { gb.cpu_reg.hl.reg };
    gb.cpu_reg.a = __gb_read(gb, address);
    match opcode {
        0x2A => gb.cpu_reg.hl.reg = gb.cpu_reg.hl.reg.wrapping_add(1),
        0x3A => gb.cpu_reg.hl.reg = gb.cpu_reg.hl.reg.wrapping_sub(1),
        _ => {}
    }
}

/// RLCA: rotate A left, bit 7 into C and bit 0.
unsafe fn rlca(gb: &mut gb_s) {
    gb.cpu_reg.a = ((gb.cpu_reg.a as i32) << 1 | gb.cpu_reg.a as i32 >> 7) as u8;
    gb.cpu_reg.f.reg = 0;
    gb.cpu_reg.f.f_bits.set_c((gb.cpu_reg.a as i32 & 0x1) as u8);
}

/// RRCA: rotate A right, bit 0 into C and bit 7.
unsafe fn rrca(gb: &mut gb_s) {
    gb.cpu_reg.f.reg = 0;
    gb.cpu_reg.f.f_bits.set_c((gb.cpu_reg.a as i32 & 0x1) as u8);
    gb.cpu_reg.a = (gb.cpu_reg.a as i32 >> 1 | (gb.cpu_reg.a as i32) << 7) as u8;
}

/// RLA: rotate A left through C.
unsafe fn rla(gb: &mut gb_s) {
    let old = gb.cpu_reg.a;
    gb.cpu_reg.a = ((gb.cpu_reg.a as i32) << 1 | gb.cpu_reg.f.f_bits.c() as i32) as u8;
    gb.cpu_reg.f.reg = 0;
    gb.cpu_reg.f.f_bits.set_c((old as i32 >> 7 & 0x1) as u8);
}

/// RRA: rotate A right through C.
unsafe fn rra(gb: &mut gb_s) {
    let old = gb.cpu_reg.a;
    gb.cpu_reg.a = (gb.cpu_reg.a as i32 >> 1 | (gb.cpu_reg.f.f_bits.c() as i32) << 7) as u8;
    gb.cpu_reg.f.reg = 0;
    gb.cpu_reg.f.f_bits.set_c((old as i32 & 0x1) as u8);
}

/// DAA: decimal-adjust A after BCD add or subtract.
unsafe fn daa(gb: &mut gb_s) {
    let mut a: i16 = gb.cpu_reg.a as i16;
    if gb.cpu_reg.f.f_bits.n() != 0 {
        if gb.cpu_reg.f.f_bits.h() != 0 {
            a = (a as i32 - 0x6 & 0xff) as i16;
        }
        if gb.cpu_reg.f.f_bits.c() != 0 {
            a = (a as i32 - 0x60) as i16;
        }
    } else {
        if gb.cpu_reg.f.f_bits.h() != 0 || a as i32 & 0xf > 9 {
            a = (a as i32 + 0x6) as i16;
        }
        if gb.cpu_reg.f.f_bits.c() != 0 || a as i32 > 0x9f {
            a = (a as i32 + 0x60) as i16;
        }
    }
    if a as i32 & 0x100 == 0x100 {
        gb.cpu_reg.f.f_bits.set_c(1);
    }
    gb.cpu_reg.a = a as u8;
    gb.cpu_reg.f.f_bits.set_z((gb.cpu_reg.a == 0) as u8);
    gb.cpu_reg.f.f_bits.set_h(0);
}

/// CPL: complement A; sets N and H.
unsafe fn cpl(gb: &mut gb_s) {
    gb.cpu_reg.a = !(gb.cpu_reg.a as i32) as u8;
    gb.cpu_reg.f.f_bits.set_n(1);
    gb.cpu_reg.f.f_bits.set_h(1);
}

/// SCF: set carry; clears N and H.
unsafe fn scf(gb: &mut gb_s) {
    gb.cpu_reg.f.f_bits.set_n(0);
    gb.cpu_reg.f.f_bits.set_h(0);
    gb.cpu_reg.f.f_bits.set_c(1);
}

/// CCF: invert carry; clears N and H.
unsafe fn ccf(gb: &mut gb_s) {
    gb.cpu_reg.f.f_bits.set_n(0);
    gb.cpu_reg.f.f_bits.set_h(0);
    gb.cpu_reg.f.f_bits.set_c(!(gb.cpu_reg.f.f_bits.c() as i32) as u8);
}

/// LD (nn), SP: low byte at nn, high byte at nn+1.
unsafe fn ld_nn_sp(gb: &mut gb_s) {
    let (lo, hi) = read_imm16(gb);
    let address = lo as i32 | (hi as i32) << 8;
    let address = address as u16;
    __gb_write(gb, address as u32, gb.cpu_reg.sp.bytes.p);
    __gb_write(gb, address.wrapping_add(1) as u32, gb.cpu_reg.sp.bytes.s);
}

/// LDH (n), A.
unsafe fn ldh_n_a(gb: &mut gb_s) {
    let addr = 0xff00 | __gb_read(gb, gb.cpu_reg.pc.reg) as u16;
    gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
    __gb_write(gb, addr as u32, gb.cpu_reg.a);
}

/// LDH A, (n).
unsafe fn ldh_a_n(gb: &mut gb_s) {
    let v = __gb_read(gb, gb.cpu_reg.pc.reg);
    gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
    gb.cpu_reg.a = __gb_read(gb, (0xff00 | v as i32) as u16);
}

/// LD (C), A.
unsafe fn ld_c_a(gb: &mut gb_s) {
    __gb_write(gb, (0xff00 | gb.cpu_reg.bc.bytes.c as i32) as u32, gb.cpu_reg.a);
}

/// LD A, (C).
unsafe fn ld_a_c(gb: &mut gb_s) {
    gb.cpu_reg.a = __gb_read(gb, (0xff00 | gb.cpu_reg.bc.bytes.c as i32) as u16);
}

/// LD (nn), A.
unsafe fn ld_nn_a(gb: &mut gb_s) {
    let (lo, hi) = read_imm16(gb);
    __gb_write(gb, (lo as i32 | (hi as i32) << 8) as u32, gb.cpu_reg.a);
}

/// LD A, (nn).
unsafe fn ld_a_nn(gb: &mut gb_s) {
    let (lo, hi) = read_imm16(gb);
    gb.cpu_reg.a = __gb_read(gb, (lo as i32 | (hi as i32) << 8) as u16);
}

/// ADD SP, e: signed offset; H and C come from the low byte; Z and N clear.
unsafe fn add_sp_e(gb: &mut gb_s) {
    let offset = __gb_read(gb, gb.cpu_reg.pc.reg) as i8;
    gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
    gb.cpu_reg.f.reg = 0;
    gb.cpu_reg.f.f_bits.set_h(((gb.cpu_reg.sp.reg as i32 & 0xf) + (offset as i32 & 0xf) > 0xf) as u8);
    gb.cpu_reg.f.f_bits.set_c(((gb.cpu_reg.sp.reg as i32 & 0xff) + (offset as i32 & 0xff) > 0xff) as u8);
    gb.cpu_reg.sp.reg = (gb.cpu_reg.sp.reg as i32 + offset as i32) as u16;
}

/// LD HL, SP+e: same flag rule as ADD SP, e; SP unchanged.
unsafe fn ld_hl_sp_e(gb: &mut gb_s) {
    let offset = __gb_read(gb, gb.cpu_reg.pc.reg) as i8;
    gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
    gb.cpu_reg.hl.reg = (gb.cpu_reg.sp.reg as i32 + offset as i32) as u16;
    gb.cpu_reg.f.reg = 0;
    gb.cpu_reg.f.f_bits.set_h(((gb.cpu_reg.sp.reg as i32 & 0xf) + (offset as i32 & 0xf) > 0xf) as u8);
    gb.cpu_reg.f.f_bits.set_c(((gb.cpu_reg.sp.reg as i32 & 0xff) + (offset as i32 & 0xff) > 0xff) as u8);
}

/// INC r (op 4) and DEC r (op 5) on an 8-bit operand; C is unchanged.
unsafe fn inc_dec_r8(gb: &mut gb_s, index: u8, decrement: bool) {
    let old = r8_read(gb, index);
    let value = if decrement { old.wrapping_sub(1) } else { old.wrapping_add(1) };
    gb.cpu_reg.f.f_bits.set_h(((value & 0xf) == if decrement { 0xf } else { 0 }) as u8);
    gb.cpu_reg.f.f_bits.set_n(decrement as u8);
    gb.cpu_reg.f.f_bits.set_z((value == 0) as u8);
    r8_write(gb, index, value);
}

/// LD dst, src for the 0x40-0x7F block (HALT is matched before this arm).
unsafe fn ld_r8(gb: &mut gb_s, dst: u8, src: u8) {
    let value = r8_read(gb, src);
    r8_write(gb, dst, value);
}

/// Sets Z/N/H/C for ADD, ADC, SUB, SBC and CP from the 9-bit-wide result `temp`.
unsafe fn set_arith_flags(gb: &mut gb_s, a: u8, value: u8, temp: u16, subtract: u8) {
    gb.cpu_reg.f.f_bits.set_c((temp as i32 & 0xff00 != 0) as u8);
    gb.cpu_reg.f.f_bits.set_h(((a as i32 ^ value as i32 ^ temp as i32) & 0x10 > 0) as u8);
    gb.cpu_reg.f.f_bits.set_n(subtract);
    gb.cpu_reg.f.f_bits.set_z((temp as i32 & 0xff == 0) as u8);
}

/// ADD (carry 0) and ADC (carry from flags).
unsafe fn alu_add(gb: &mut gb_s, value: u8, carry: u8) {
    let a = gb.cpu_reg.a;
    let temp = (a as i32 + value as i32 + carry as i32) as u16;
    set_arith_flags(gb, a, value, temp, 0);
    gb.cpu_reg.a = (temp as i32 & 0xff) as u8;
}

/// SUB/SBC store the result in A; CP only sets flags.
unsafe fn alu_sub(gb: &mut gb_s, value: u8, carry: u8, store: bool) {
    let a = gb.cpu_reg.a;
    let temp = (a as i32 - (value as i32 + carry as i32)) as u16;
    set_arith_flags(gb, a, value, temp, 1);
    if store {
        gb.cpu_reg.a = (temp as i32 & 0xff) as u8;
    }
}

/// AND sets H; XOR and OR clear H.
unsafe fn alu_logic(gb: &mut gb_s, result: u8, half: u8) {
    gb.cpu_reg.a = result;
    gb.cpu_reg.f.reg = 0;
    gb.cpu_reg.f.f_bits.set_z((result == 0) as u8);
    gb.cpu_reg.f.f_bits.set_h(half);
}

/// ALU group 0x80-0xBF: op index is opcode bits 3-5, operand is already read.
unsafe fn alu_op(gb: &mut gb_s, op: u8, value: u8) {
    let carry = gb.cpu_reg.f.f_bits.c();
    match op {
        0 => alu_add(gb, value, 0),
        1 => alu_add(gb, value, carry),
        2 => alu_sub(gb, value, 0, true),
        3 => alu_sub(gb, value, carry, true),
        4 => alu_logic(gb, gb.cpu_reg.a & value, 1),
        5 => alu_logic(gb, gb.cpu_reg.a ^ value, 0),
        6 => alu_logic(gb, gb.cpu_reg.a | value, 0),
        _ => alu_sub(gb, value, 0, false),
    }
}

pub unsafe fn __gb_step_cpu_x(gb: &mut gb_s) {
    gb.counter.stop_requested = false;
    let mut opcode: u8 = 0;
    let mut inst_cycles: u32 = 0;
    gb.counter.cpu_bus_timing = 1;
    gb.counter.cpu_bus_cycles = 0;
    gb.counter.cpu_timer_cycles = 0;
    let interrupt_cycles = if gb.flags.gb_halt
        || gb.flags.gb_ime
            && gb.interrupt_flag()
                & gb.interrupt_enable()
                & Interrupt::ALL_MASK
                != 0 {
        service_interrupt(gb)
    } else {
        0
    };
    opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
    gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
    inst_cycles = CYCLES[opcode as usize][0] as u32 + interrupt_cycles;
    match opcode as i32 {
        1 | 17 | 33 | 49 => ld_rr_nn(gb, (opcode >> 4) & 3),
        2 | 18 | 34 | 50 => ld_rr_ind_a(gb, opcode),
        3 | 19 | 35 | 51 => inc_rr(gb, (opcode >> 4) & 3),
        4 | 5 | 12 | 13 | 20 | 21 | 28 | 29 | 36 | 37 | 44 | 45 | 52 | 53 | 60 | 61 => {
            let op = opcode & 7;
            let index = (opcode >> 3) & 7;
            inc_dec_r8(gb, index, op == 5);
        }
        6 | 14 | 22 | 30 | 38 | 46 | 54 | 62 => {
            let value = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            r8_write(gb, (opcode >> 3) & 7, value);
        }
        7 => rlca(gb),
        8 => ld_nn_sp(gb),
        9 | 25 | 57 => add_hl(gb, r16_value(gb, (opcode >> 4) & 3)),
        10 | 26 | 42 | 58 => ld_a_rr_ind(gb, opcode),
        11 | 27 | 43 | 59 => dec_rr(gb, (opcode >> 4) & 3),
        15 => rrca(gb),
        16 => {
            // The CPU requests STOP; the device boundary resolves joypad,
            // KEY1 and interrupt-dependent padding/clock behavior.
            gb.counter.stop_requested = true;
        }
        23 => rla(gb),
        24 => jr(gb),
        31 => rra(gb),
        32 | 40 | 48 | 56 => if jr_cc(gb, opcode) {
            inst_cycles = CYCLES[opcode as usize][1] as u32 + interrupt_cycles;
        }
        39 => daa(gb),
        41 => add_hl_hl(gb),
        47 => cpl(gb),
        55 => scf(gb),
        63 => ccf(gb),
        118 => {
            gb.flags.gb_halt = (true_0 != 0) as bool;
            inst_cycles = __gb_halt_cycles_until_event(gb);
        }
        64..=127 => ld_r8(gb, (opcode >> 3) & 7, opcode & 7),
        0 => {}
        128..=191 => {
            let value = r8_read(gb, opcode & 7);
            alu_op(gb, (opcode >> 3) & 7, value);
        }
        192 | 200 | 208 | 216 => if ret_cc(gb, opcode) {
            inst_cycles = CYCLES[opcode as usize][1] as u32 + interrupt_cycles;
        }
        193 | 209 | 225 | 241 => {
            let (lo, hi) = pop16(gb);
            set_r16_pair(gb, (opcode >> 4) & 3, hi, lo);
        }
        194 | 202 | 210 | 218 => if jp_cc(gb, opcode) {
            inst_cycles = CYCLES[opcode as usize][1] as u32 + interrupt_cycles;
        }
        195 => {
            let (lo, hi) = read_imm16(gb);
            set_pc(gb, lo, hi);
        }
        196 | 204 | 212 | 220 => if call_cc(gb, opcode) {
            inst_cycles = CYCLES[opcode as usize][1] as u32 + interrupt_cycles;
        }
        197 | 213 | 229 | 245 => {
            let (hi, lo) = r16_pair(gb, (opcode >> 4) & 3);
            push16(gb, hi, lo);
        }
        198 | 206 | 214 | 222 | 230 | 238 | 246 | 254 => {
            let value = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            alu_op(gb, (opcode >> 3) & 7, value);
        }
        199 | 207 | 215 | 223 | 231 | 239 | 247 | 255 => rst(gb, opcode & 0x38),
        201 => ret(gb),
        203 => {
            inst_cycles = __gb_execute_cb(gb) as u32;
        }
        205 => call_nn(gb),
        217 => {
            ret(gb);
            gb.flags.gb_ime = true;
            gb.counter.ime_enable_delay = 0;
        }
        224 => ldh_n_a(gb),
        226 => ld_c_a(gb),
        232 => add_sp_e(gb),
        233 => gb.cpu_reg.pc.reg = gb.cpu_reg.hl.reg,
        234 => ld_nn_a(gb),
        240 => ldh_a_n(gb),
        242 => ld_a_c(gb),
        243 => {
            gb.flags.gb_ime = false;
            gb.counter.ime_enable_delay = 0;
        }
        248 => ld_hl_sp_e(gb),
        249 => gb.cpu_reg.sp.reg = gb.cpu_reg.hl.reg,
        250 => ld_a_nn(gb),
        251 => gb.counter.ime_enable_delay = 2,
        _ => {
            gb.gb_error.expect("non-null function pointer")(
                gb,
                GB_INVALID_OPCODE,
                (gb.cpu_reg.pc.reg as i32 - 1) as u16,
            );
            unreachable!();
        }
    }
    if gb.counter.ime_enable_delay != 0 {
        gb.counter.ime_enable_delay -= 1;
        if gb.counter.ime_enable_delay == 0 {
            gb.flags.gb_ime = (true_0 != 0) as bool;
        }
    }
    #[cfg(test)]
    if opcode == 0x76 && crate::sm83_test_bus::active() {
        // The flat-memory instruction oracle leaves HALT elapsed time undefined.
        // Keep its register/memory/bus effects, but stop at the instruction
        // boundary instead of clocking INT_FAST16_MAX peripheral wait cycles.
        // Mapped-bus tests and production execution retain the normal scheduler.
        inst_cycles = 4;
    }
    __gb_advance_peripherals(gb, inst_cycles);
}
