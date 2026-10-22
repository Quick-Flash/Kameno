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

pub(crate) unsafe fn __gb_execute_cb(gb: &mut gb_s) -> u8 {
    let mut inst_cycles: u8 = 0;
    let mut cbop: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
    gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
    let mut r: u8 = (cbop as i32 & 0x7) as u8;
    let mut b: u8 = (cbop as i32 >> 3
        & 0x7) as u8;
    let mut d: u8 = (cbop as i32 >> 3
        & 0x1) as u8;
    let mut val: u8 = 0;
    let mut writeback: u8 = 1;
    inst_cycles = 8;
    match cbop as i32 & 0xc7 {
        6 | 134 | 198 => {
            inst_cycles = (inst_cycles as i32 + 8) as u8;
        }
        70 => {
            inst_cycles = (inst_cycles as i32 + 4) as u8;
        }
        _ => {}
    }
    match r as i32 {
        0 => {
            val = gb.cpu_reg.bc.bytes.b;
        }
        1 => {
            val = gb.cpu_reg.bc.bytes.c;
        }
        2 => {
            val = gb.cpu_reg.de.bytes.d;
        }
        3 => {
            val = gb.cpu_reg.de.bytes.e;
        }
        4 => {
            val = gb.cpu_reg.hl.bytes.h;
        }
        5 => {
            val = gb.cpu_reg.hl.bytes.l;
        }
        6 => {
            val = __gb_read(gb, gb.cpu_reg.hl.reg);
        }
        _ => {
            val = gb.cpu_reg.a;
        }
    }
    match cbop as i32 >> 6 {
        0 => {
            cbop = (cbop as i32 >> 4
                & 0x3) as u8;
            match cbop as i32 {
                0 | 1 => {
                    if d != 0 {
                        let mut temp: u8 = val;
                        val = (val as i32 >> 1) as u8;
                        val = (val as i32
                            | if cbop != 0 {
                                (gb.cpu_reg.f.f_bits.c() as i32)
                                    << 7
                            } else {
                                (temp as i32) << 7
                            }) as u8;
                        gb.cpu_reg.f.reg = 0;
                        gb.cpu_reg.f.f_bits.set_z(
                            (val == 0)
                                as i32 as u8
                                as u8,
                        );
                        gb.cpu_reg.f.f_bits.set_c(
                            (temp as i32 & 0x1) as u8
                                as u8,
                        );
                    } else {
                        let mut temp_0: u8 = val;
                        val = ((val as i32) << 1) as u8;
                        val = (val as i32
                            | if cbop != 0 {
                                gb.cpu_reg.f.f_bits.c() as i32
                            } else {
                                temp_0 as i32 >> 7
                            }) as u8;
                        gb.cpu_reg.f.reg = 0;
                        gb.cpu_reg.f.f_bits.set_z(
                            (val == 0)
                                as i32 as u8
                                as u8,
                        );
                        gb.cpu_reg.f.f_bits.set_c(
                            (temp_0 as i32 >> 7) as u8
                                as u8,
                        );
                    }
                }
                2 => {
                    if d != 0 {
                        gb.cpu_reg.f.reg = 0;
                        gb.cpu_reg.f.f_bits.set_c(
                            (val as i32 & 0x1) as u8
                                as u8,
                        );
                        val = (val as i32 >> 1
                            | val as i32 & 0x80)
                            as u8;
                        gb.cpu_reg.f.f_bits.set_z(
                            (val == 0)
                                as i32 as u8
                                as u8,
                        );
                    } else {
                        gb.cpu_reg.f.reg = 0;
                        gb.cpu_reg.f.f_bits.set_c(
                            (val as i32 >> 7) as u8
                                as u8,
                        );
                        val = ((val as i32) << 1) as u8;
                        gb.cpu_reg.f.f_bits.set_z(
                            (val == 0)
                                as i32 as u8
                                as u8,
                        );
                    }
                }
                3 => {
                    if d != 0 {
                        gb.cpu_reg.f.reg = 0;
                        gb.cpu_reg.f.f_bits.set_c(
                            (val as i32 & 0x1) as u8
                                as u8,
                        );
                        val = (val as i32 >> 1) as u8;
                        gb.cpu_reg.f.f_bits.set_z(
                            (val == 0)
                                as i32 as u8
                                as u8,
                        );
                    } else {
                        let mut temp_1: u8 =
                            (val as i32 >> 4
                                & 0xf) as u8;
                        temp_1 = (temp_1 as i32
                            | (val as i32) << 4
                                & 0xf0)
                            as u8;
                        val = temp_1;
                        gb.cpu_reg.f.reg = 0;
                        gb.cpu_reg.f.f_bits.set_z(
                            (val == 0)
                                as i32 as u8
                                as u8,
                        );
                    }
                }
                _ => {}
            }
        }
        1 => {
            gb.cpu_reg.f.f_bits.set_z(
                (val as i32 >> b as i32 & 0x1
                    == 0) as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_h(1);
            writeback = 0;
        }
        2 => {
            val = (val as i32
                & ((0xfe) << b as i32
                    | 0xff
                        >> 8 - b as i32))
                as u8;
        }
        3 => {
            val = (val as i32
                | (0x1) << b as i32)
                as u8;
        }
        _ => {}
    }
    if writeback != 0 {
        match r as i32 {
            0 => {
                gb.cpu_reg.bc.bytes.b = val;
            }
            1 => {
                gb.cpu_reg.bc.bytes.c = val;
            }
            2 => {
                gb.cpu_reg.de.bytes.d = val;
            }
            3 => {
                gb.cpu_reg.de.bytes.e = val;
            }
            4 => {
                gb.cpu_reg.hl.bytes.h = val;
            }
            5 => {
                gb.cpu_reg.hl.bytes.l = val;
            }
            6 => {
                __gb_write(gb, gb.cpu_reg.hl.reg as u32, val);
            }
            7 => {
                gb.cpu_reg.a = val;
            }
            _ => {}
        }
    }
    return inst_cycles;
}

#[inline]
pub(crate) unsafe fn __gb_step_cpu(gb: &mut gb_s) {
    let mut oppair: u16 = 0;
    let mut opcode: u8 = 0;
    let mut inst_cycles: u32 = 0;
    if gb.flags.gb_halt
        || gb.flags.gb_ime
            && gb.interrupt_flag()
                & gb.interrupt_enable()
                & Interrupt::ALL_MASK
                != 0
    {
        gb.flags.gb_halt = (false_0 != 0) as bool;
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
    oppair = __gb_read16(gb, gb.cpu_reg.pc.reg);
    gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
    opcode = oppair as u8;
    inst_cycles = OP_CYCLES[opcode as usize] as u32;
    match opcode as i32 {
        0 => {
            opcode = (oppair as i32 >> 8) as u8;
        }
        1 => {
            gb.cpu_reg.bc.bytes.c =
                (oppair as i32 >> 8) as u8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.bc.bytes.b = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        2 => {
            __gb_write(gb, gb.cpu_reg.bc.reg as u32, gb.cpu_reg.a);
            opcode = (oppair as i32 >> 8) as u8;
        }
        3 => {
            gb.cpu_reg.bc.reg = gb.cpu_reg.bc.reg.wrapping_add(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        4 => {
            gb.cpu_reg.bc.bytes.b = gb.cpu_reg.bc.bytes.b.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.bc.bytes.b as i32 & 0xf
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.bc.bytes.b == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        5 => {
            gb.cpu_reg.bc.bytes.b = gb.cpu_reg.bc.bytes.b.wrapping_sub(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.bc.bytes.b as i32 & 0xf
                    == 0xf) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.bc.bytes.b == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        6 => {
            gb.cpu_reg.bc.bytes.b =
                (oppair as i32 >> 8) as u8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        7 => {
            gb.cpu_reg.a = ((gb.cpu_reg.a as i32) << 1
                | gb.cpu_reg.a as i32 >> 7)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_c(
                (gb.cpu_reg.a as i32 & 0x1) as u8
                    as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        8 => {
            let mut l: u8 =
                (oppair as i32 >> 8) as u8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut h: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut temp: u16 = (l as i32
                | (h as i32) << 8)
                as u16;
            __gb_write(gb, temp as u32, gb.cpu_reg.sp.bytes.p);
            temp = temp.wrapping_add(1);
            __gb_write(gb, temp as u32, gb.cpu_reg.sp.bytes.s);
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        9 => {
            let mut temp_0: u32 = (gb.cpu_reg.hl.reg as i32
                + gb.cpu_reg.bc.reg as i32)
                as u32;
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_h(
                (if (temp_0
                    ^ gb.cpu_reg.hl.reg as u32
                    ^ gb.cpu_reg.bc.reg as u32)
                    & 0x1000
                    != 0
                {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_0 & 0xffff0000 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.hl.reg = (temp_0 & 0xffff) as u16;
            opcode = (oppair as i32 >> 8) as u8;
        }
        10 => {
            gb.cpu_reg.a = __gb_read(gb, gb.cpu_reg.bc.reg);
            opcode = (oppair as i32 >> 8) as u8;
        }
        11 => {
            gb.cpu_reg.bc.reg = gb.cpu_reg.bc.reg.wrapping_sub(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        12 => {
            gb.cpu_reg.bc.bytes.c = gb.cpu_reg.bc.bytes.c.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.bc.bytes.c as i32 & 0xf
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.bc.bytes.c == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        13 => {
            gb.cpu_reg.bc.bytes.c = gb.cpu_reg.bc.bytes.c.wrapping_sub(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.bc.bytes.c as i32 & 0xf
                    == 0xf) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.bc.bytes.c == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        14 => {
            gb.cpu_reg.bc.bytes.c =
                (oppair as i32 >> 8) as u8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        15 => {
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_c(
                (gb.cpu_reg.a as i32 & 0x1) as u8
                    as u8,
            );
            gb.cpu_reg.a = (gb.cpu_reg.a as i32 >> 1
                | (gb.cpu_reg.a as i32) << 7)
                as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        16 => {
            if gb.cgb.cgbMode as i32
                & gb.cgb.doubleSpeedPrep as i32
                != 0
            {
                gb.cgb.doubleSpeedPrep = 0;
                gb.cgb.doubleSpeed = (gb.cgb.doubleSpeed as i32
                    ^ 1) as u8;
            }
            opcode = (oppair as i32 >> 8) as u8;
        }
        17 => {
            gb.cpu_reg.de.bytes.e =
                (oppair as i32 >> 8) as u8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.de.bytes.d = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        18 => {
            __gb_write(gb, gb.cpu_reg.de.reg as u32, gb.cpu_reg.a);
            opcode = (oppair as i32 >> 8) as u8;
        }
        19 => {
            gb.cpu_reg.de.reg = gb.cpu_reg.de.reg.wrapping_add(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        20 => {
            gb.cpu_reg.de.bytes.d = gb.cpu_reg.de.bytes.d.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.de.bytes.d as i32 & 0xf
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.de.bytes.d == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        21 => {
            gb.cpu_reg.de.bytes.d = gb.cpu_reg.de.bytes.d.wrapping_sub(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.de.bytes.d as i32 & 0xf
                    == 0xf) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.de.bytes.d == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        22 => {
            gb.cpu_reg.de.bytes.d =
                (oppair as i32 >> 8) as u8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        23 => {
            let mut temp_1: u8 = gb.cpu_reg.a;
            gb.cpu_reg.a = ((gb.cpu_reg.a as i32) << 1
                | gb.cpu_reg.f.f_bits.c() as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_c(
                (temp_1 as i32 >> 7
                    & 0x1) as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        24 => {
            let mut temp_2: i8 =
                (oppair as i32 >> 8) as u8 as i8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                + temp_2 as i32) as u16;
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        25 => {
            let mut temp_3: u32 = (gb.cpu_reg.hl.reg as i32
                + gb.cpu_reg.de.reg as i32)
                as u32;
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_h(
                (if (temp_3
                    ^ gb.cpu_reg.hl.reg as u32
                    ^ gb.cpu_reg.de.reg as u32)
                    & 0x1000
                    != 0
                {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_3 & 0xffff0000 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.hl.reg = (temp_3 & 0xffff) as u16;
            opcode = (oppair as i32 >> 8) as u8;
        }
        26 => {
            gb.cpu_reg.a = __gb_read(gb, gb.cpu_reg.de.reg);
            opcode = (oppair as i32 >> 8) as u8;
        }
        27 => {
            gb.cpu_reg.de.reg = gb.cpu_reg.de.reg.wrapping_sub(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        28 => {
            gb.cpu_reg.de.bytes.e = gb.cpu_reg.de.bytes.e.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.de.bytes.e as i32 & 0xf
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.de.bytes.e == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        29 => {
            gb.cpu_reg.de.bytes.e = gb.cpu_reg.de.bytes.e.wrapping_sub(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.de.bytes.e as i32 & 0xf
                    == 0xf) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.de.bytes.e == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        30 => {
            gb.cpu_reg.de.bytes.e =
                (oppair as i32 >> 8) as u8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        31 => {
            let mut temp_4: u8 = gb.cpu_reg.a;
            gb.cpu_reg.a = (gb.cpu_reg.a as i32 >> 1
                | (gb.cpu_reg.f.f_bits.c() as i32) << 7)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_c(
                (temp_4 as i32 & 0x1) as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        32 => {
            if gb.cpu_reg.f.f_bits.z() == 0 {
                let mut temp_5: i8 =
                    (oppair as i32 >> 8) as i8;
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + temp_5 as i32)
                    as u16;
                inst_cycles = inst_cycles.wrapping_add(4);
            } else {
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            }
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        33 => {
            gb.cpu_reg.hl.bytes.l =
                (oppair as i32 >> 8) as u8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.hl.bytes.h = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        34 => {
            __gb_write(gb, gb.cpu_reg.hl.reg as u32, gb.cpu_reg.a);
            gb.cpu_reg.hl.reg = gb.cpu_reg.hl.reg.wrapping_add(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        35 => {
            gb.cpu_reg.hl.reg = gb.cpu_reg.hl.reg.wrapping_add(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        36 => {
            gb.cpu_reg.hl.bytes.h = gb.cpu_reg.hl.bytes.h.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.hl.bytes.h as i32 & 0xf
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.hl.bytes.h == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        37 => {
            gb.cpu_reg.hl.bytes.h = gb.cpu_reg.hl.bytes.h.wrapping_sub(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.hl.bytes.h as i32 & 0xf
                    == 0xf) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.hl.bytes.h == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        38 => {
            gb.cpu_reg.hl.bytes.h =
                (oppair as i32 >> 8) as u8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        39 => {
            let mut a: i16 = gb.cpu_reg.a as i16;
            if gb.cpu_reg.f.f_bits.n() != 0 {
                if gb.cpu_reg.f.f_bits.h() != 0 {
                    a = (a as i32 - 0x6
                        & 0xff) as i16;
                }
                if gb.cpu_reg.f.f_bits.c() != 0 {
                    a = (a as i32 - 0x60) as i16;
                }
            } else {
                if gb.cpu_reg.f.f_bits.h() != 0
                    || a as i32 & 0xf > 9
                {
                    a = (a as i32 + 0x6) as i16;
                }
                if gb.cpu_reg.f.f_bits.c() != 0
                    || a as i32 > 0x9f
                {
                    a = (a as i32 + 0x60) as i16;
                }
            }
            if a as i32 & 0x100 == 0x100
            {
                gb.cpu_reg.f.f_bits.set_c(1);
            }
            gb.cpu_reg.a = a as u8;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(0);
            opcode = (oppair as i32 >> 8) as u8;
        }
        40 => {
            if gb.cpu_reg.f.f_bits.z() != 0 {
                let mut temp_6: i8 =
                    (oppair as i32 >> 8) as i8;
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + temp_6 as i32)
                    as u16;
                inst_cycles = inst_cycles.wrapping_add(4);
            } else {
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            }
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        41 => {
            gb.cpu_reg.f.f_bits.set_c(
                (gb.cpu_reg.hl.reg as i32 & 0x8000
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.hl.reg = ((gb.cpu_reg.hl.reg as i32)
                << 1) as u16;
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.hl.reg as i32 & 0x1000
                    > 0) as i32 as u8
                    as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        42 => {
            gb.cpu_reg.a = __gb_read(gb, gb.cpu_reg.hl.reg);
            gb.cpu_reg.hl.reg = gb.cpu_reg.hl.reg.wrapping_add(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        43 => {
            gb.cpu_reg.hl.reg = gb.cpu_reg.hl.reg.wrapping_sub(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        44 => {
            gb.cpu_reg.hl.bytes.l = gb.cpu_reg.hl.bytes.l.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.hl.bytes.l as i32 & 0xf
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.hl.bytes.l == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        45 => {
            gb.cpu_reg.hl.bytes.l = gb.cpu_reg.hl.bytes.l.wrapping_sub(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.hl.bytes.l as i32 & 0xf
                    == 0xf) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.hl.bytes.l == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        46 => {
            gb.cpu_reg.hl.bytes.l =
                (oppair as i32 >> 8) as u8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        47 => {
            gb.cpu_reg.a = !(gb.cpu_reg.a as i32) as u8;
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_h(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        48 => {
            if gb.cpu_reg.f.f_bits.c() == 0 {
                let mut temp_7: i8 =
                    (oppair as i32 >> 8) as i8;
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + temp_7 as i32)
                    as u16;
                inst_cycles = inst_cycles.wrapping_add(4);
            } else {
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            }
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        49 => {
            gb.cpu_reg.sp.bytes.p =
                (oppair as i32 >> 8) as u8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.sp.bytes.s = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        50 => {
            __gb_write(gb, gb.cpu_reg.hl.reg as u32, gb.cpu_reg.a);
            gb.cpu_reg.hl.reg = gb.cpu_reg.hl.reg.wrapping_sub(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        51 => {
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        52 => {
            let mut temp_8: u8 = __gb_read(gb, gb.cpu_reg.hl.reg);
            temp_8 = temp_8.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_h(
                (temp_8 as i32 & 0xf
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_8 == 0) as i32
                    as u8 as u8,
            );
            __gb_write(gb, gb.cpu_reg.hl.reg as u32, temp_8);
            opcode = (oppair as i32 >> 8) as u8;
        }
        53 => {
            let mut temp_9: u8 = __gb_read(gb, gb.cpu_reg.hl.reg);
            temp_9 = temp_9.wrapping_sub(1);
            gb.cpu_reg.f.f_bits.set_h(
                (temp_9 as i32 & 0xf
                    == 0xf) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_9 == 0) as i32
                    as u8 as u8,
            );
            __gb_write(gb, gb.cpu_reg.hl.reg as u32, temp_9);
            opcode = (oppair as i32 >> 8) as u8;
        }
        54 => {
            __gb_write(
                gb,
                gb.cpu_reg.hl.reg as u32,
                (oppair as i32 >> 8) as u8,
            );
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        55 => {
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_h(0);
            gb.cpu_reg.f.f_bits.set_c(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        56 => {
            if gb.cpu_reg.f.f_bits.c() != 0 {
                let mut temp_10: i8 =
                    (oppair as i32 >> 8) as i8;
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + temp_10 as i32)
                    as u16;
                inst_cycles = inst_cycles.wrapping_add(4);
            } else {
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            }
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        57 => {
            let mut temp_11: u32 = (gb.cpu_reg.hl.reg as i32
                + gb.cpu_reg.sp.reg as i32)
                as u32;
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_h(
                (if (gb.cpu_reg.hl.reg as i32 & 0xfff)
                    + (gb.cpu_reg.sp.reg as i32 & 0xfff)
                    & 0x1000
                    != 0
                {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_11 & 0x10000 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.hl.reg = temp_11 as u16;
            opcode = (oppair as i32 >> 8) as u8;
        }
        58 => {
            gb.cpu_reg.a = __gb_read(gb, gb.cpu_reg.hl.reg);
            gb.cpu_reg.hl.reg = gb.cpu_reg.hl.reg.wrapping_sub(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        59 => {
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        60 => {
            gb.cpu_reg.a = gb.cpu_reg.a.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.a as i32 & 0xf
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        61 => {
            gb.cpu_reg.a = gb.cpu_reg.a.wrapping_sub(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.a as i32 & 0xf
                    == 0xf) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        62 => {
            gb.cpu_reg.a = (oppair as i32 >> 8) as u8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        63 => {
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_h(0);
            (*gb)
                .cpu_reg
                .f
                .f_bits
                .set_c(!(gb.cpu_reg.f.f_bits.c() as i32) as u8 as u8);
            opcode = (oppair as i32 >> 8) as u8;
        }
        64 => {
            opcode = (oppair as i32 >> 8) as u8;
        }
        65 => {
            gb.cpu_reg.bc.bytes.b = gb.cpu_reg.bc.bytes.c;
            opcode = (oppair as i32 >> 8) as u8;
        }
        66 => {
            gb.cpu_reg.bc.bytes.b = gb.cpu_reg.de.bytes.d;
            opcode = (oppair as i32 >> 8) as u8;
        }
        67 => {
            gb.cpu_reg.bc.bytes.b = gb.cpu_reg.de.bytes.e;
            opcode = (oppair as i32 >> 8) as u8;
        }
        68 => {
            gb.cpu_reg.bc.bytes.b = gb.cpu_reg.hl.bytes.h;
            opcode = (oppair as i32 >> 8) as u8;
        }
        69 => {
            gb.cpu_reg.bc.bytes.b = gb.cpu_reg.hl.bytes.l;
            opcode = (oppair as i32 >> 8) as u8;
        }
        70 => {
            gb.cpu_reg.bc.bytes.b = __gb_read(gb, gb.cpu_reg.hl.reg);
            opcode = (oppair as i32 >> 8) as u8;
        }
        71 => {
            gb.cpu_reg.bc.bytes.b = gb.cpu_reg.a;
            opcode = (oppair as i32 >> 8) as u8;
        }
        72 => {
            gb.cpu_reg.bc.bytes.c = gb.cpu_reg.bc.bytes.b;
            opcode = (oppair as i32 >> 8) as u8;
        }
        73 => {
            opcode = (oppair as i32 >> 8) as u8;
        }
        74 => {
            gb.cpu_reg.bc.bytes.c = gb.cpu_reg.de.bytes.d;
            opcode = (oppair as i32 >> 8) as u8;
        }
        75 => {
            gb.cpu_reg.bc.bytes.c = gb.cpu_reg.de.bytes.e;
            opcode = (oppair as i32 >> 8) as u8;
        }
        76 => {
            gb.cpu_reg.bc.bytes.c = gb.cpu_reg.hl.bytes.h;
            opcode = (oppair as i32 >> 8) as u8;
        }
        77 => {
            gb.cpu_reg.bc.bytes.c = gb.cpu_reg.hl.bytes.l;
            opcode = (oppair as i32 >> 8) as u8;
        }
        78 => {
            gb.cpu_reg.bc.bytes.c = __gb_read(gb, gb.cpu_reg.hl.reg);
            opcode = (oppair as i32 >> 8) as u8;
        }
        79 => {
            gb.cpu_reg.bc.bytes.c = gb.cpu_reg.a;
            opcode = (oppair as i32 >> 8) as u8;
        }
        80 => {
            gb.cpu_reg.de.bytes.d = gb.cpu_reg.bc.bytes.b;
            opcode = (oppair as i32 >> 8) as u8;
        }
        81 => {
            gb.cpu_reg.de.bytes.d = gb.cpu_reg.bc.bytes.c;
            opcode = (oppair as i32 >> 8) as u8;
        }
        82 => {
            opcode = (oppair as i32 >> 8) as u8;
        }
        83 => {
            gb.cpu_reg.de.bytes.d = gb.cpu_reg.de.bytes.e;
            opcode = (oppair as i32 >> 8) as u8;
        }
        84 => {
            gb.cpu_reg.de.bytes.d = gb.cpu_reg.hl.bytes.h;
            opcode = (oppair as i32 >> 8) as u8;
        }
        85 => {
            gb.cpu_reg.de.bytes.d = gb.cpu_reg.hl.bytes.l;
            opcode = (oppair as i32 >> 8) as u8;
        }
        86 => {
            gb.cpu_reg.de.bytes.d = __gb_read(gb, gb.cpu_reg.hl.reg);
            opcode = (oppair as i32 >> 8) as u8;
        }
        87 => {
            gb.cpu_reg.de.bytes.d = gb.cpu_reg.a;
            opcode = (oppair as i32 >> 8) as u8;
        }
        88 => {
            gb.cpu_reg.de.bytes.e = gb.cpu_reg.bc.bytes.b;
            opcode = (oppair as i32 >> 8) as u8;
        }
        89 => {
            gb.cpu_reg.de.bytes.e = gb.cpu_reg.bc.bytes.c;
            opcode = (oppair as i32 >> 8) as u8;
        }
        90 => {
            gb.cpu_reg.de.bytes.e = gb.cpu_reg.de.bytes.d;
            opcode = (oppair as i32 >> 8) as u8;
        }
        91 => {
            opcode = (oppair as i32 >> 8) as u8;
        }
        92 => {
            gb.cpu_reg.de.bytes.e = gb.cpu_reg.hl.bytes.h;
            opcode = (oppair as i32 >> 8) as u8;
        }
        93 => {
            gb.cpu_reg.de.bytes.e = gb.cpu_reg.hl.bytes.l;
            opcode = (oppair as i32 >> 8) as u8;
        }
        94 => {
            gb.cpu_reg.de.bytes.e = __gb_read(gb, gb.cpu_reg.hl.reg);
            opcode = (oppair as i32 >> 8) as u8;
        }
        95 => {
            gb.cpu_reg.de.bytes.e = gb.cpu_reg.a;
            opcode = (oppair as i32 >> 8) as u8;
        }
        96 => {
            gb.cpu_reg.hl.bytes.h = gb.cpu_reg.bc.bytes.b;
            opcode = (oppair as i32 >> 8) as u8;
        }
        97 => {
            gb.cpu_reg.hl.bytes.h = gb.cpu_reg.bc.bytes.c;
            opcode = (oppair as i32 >> 8) as u8;
        }
        98 => {
            gb.cpu_reg.hl.bytes.h = gb.cpu_reg.de.bytes.d;
            opcode = (oppair as i32 >> 8) as u8;
        }
        99 => {
            gb.cpu_reg.hl.bytes.h = gb.cpu_reg.de.bytes.e;
            opcode = (oppair as i32 >> 8) as u8;
        }
        100 => {
            opcode = (oppair as i32 >> 8) as u8;
        }
        101 => {
            gb.cpu_reg.hl.bytes.h = gb.cpu_reg.hl.bytes.l;
            opcode = (oppair as i32 >> 8) as u8;
        }
        102 => {
            gb.cpu_reg.hl.bytes.h = __gb_read(gb, gb.cpu_reg.hl.reg);
            opcode = (oppair as i32 >> 8) as u8;
        }
        103 => {
            gb.cpu_reg.hl.bytes.h = gb.cpu_reg.a;
            opcode = (oppair as i32 >> 8) as u8;
        }
        104 => {
            gb.cpu_reg.hl.bytes.l = gb.cpu_reg.bc.bytes.b;
            opcode = (oppair as i32 >> 8) as u8;
        }
        105 => {
            gb.cpu_reg.hl.bytes.l = gb.cpu_reg.bc.bytes.c;
            opcode = (oppair as i32 >> 8) as u8;
        }
        106 => {
            gb.cpu_reg.hl.bytes.l = gb.cpu_reg.de.bytes.d;
            opcode = (oppair as i32 >> 8) as u8;
        }
        107 => {
            gb.cpu_reg.hl.bytes.l = gb.cpu_reg.de.bytes.e;
            opcode = (oppair as i32 >> 8) as u8;
        }
        108 => {
            gb.cpu_reg.hl.bytes.l = gb.cpu_reg.hl.bytes.h;
            opcode = (oppair as i32 >> 8) as u8;
        }
        109 => {
            opcode = (oppair as i32 >> 8) as u8;
        }
        110 => {
            gb.cpu_reg.hl.bytes.l = __gb_read(gb, gb.cpu_reg.hl.reg);
            opcode = (oppair as i32 >> 8) as u8;
        }
        111 => {
            gb.cpu_reg.hl.bytes.l = gb.cpu_reg.a;
            opcode = (oppair as i32 >> 8) as u8;
        }
        112 => {
            __gb_write(
                gb,
                gb.cpu_reg.hl.reg as u32,
                gb.cpu_reg.bc.bytes.b,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        113 => {
            __gb_write(
                gb,
                gb.cpu_reg.hl.reg as u32,
                gb.cpu_reg.bc.bytes.c,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        114 => {
            __gb_write(
                gb,
                gb.cpu_reg.hl.reg as u32,
                gb.cpu_reg.de.bytes.d,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        115 => {
            __gb_write(
                gb,
                gb.cpu_reg.hl.reg as u32,
                gb.cpu_reg.de.bytes.e,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        116 => {
            __gb_write(
                gb,
                gb.cpu_reg.hl.reg as u32,
                gb.cpu_reg.hl.bytes.h,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        117 => {
            __gb_write(
                gb,
                gb.cpu_reg.hl.reg as u32,
                gb.cpu_reg.hl.bytes.l,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        118 => {
            let mut halt_cycles: i32 = INT_FAST16_MAX;
            gb.flags.gb_halt = (true_0 != 0) as bool;
            if gb.sc() & SERIAL_SC_TX_START != 0 {
                let mut serial_cycles: i32 = (SERIAL_CYCLES as u32)
                    .wrapping_sub(gb.counter.serial_count)
                    as i32;
                if (serial_cycles as i32) < halt_cycles {
                    halt_cycles = serial_cycles as i32;
                }
            }
            if gb.tac() & IO_TAC_ENABLE_MASK != 0 {
                let mut tac_cycles: i32 =
                    __gb_timer_cycles_until_edge(gb) as i32;
                if (tac_cycles as i32) < halt_cycles {
                    halt_cycles = tac_cycles as i32;
                }
            }
            if gb.lcdc() & LCDC_ENABLE != 0 {
                let mut lcd_cycles: i32 = 0;
                if gb.stat() & STAT_MODE
                    == IO_STAT_MODE_HBLANK
                {
                    lcd_cycles = (LCD_MODE0_HBLANK_MAX_DRUATION as u32)
                        .wrapping_sub(gb.counter.lcd_count)
                        as i32;
                } else if gb.stat() & STAT_MODE
                    == IO_STAT_MODE_OAM_SCAN
                {
                    lcd_cycles = (LCD_MODE3_LCD_DRAW_MIN_DURATION as u32)
                        .wrapping_sub(gb.counter.lcd_count)
                        as i32;
                } else if gb.stat() & STAT_MODE
                    == IO_STAT_MODE_LCD_DRAW
                {
                    lcd_cycles = (LCD_MODE0_HBLANK_MAX_DRUATION as u32)
                        .wrapping_sub(gb.counter.lcd_count)
                        as i32;
                } else {
                    lcd_cycles = (LCD_LINE_CYCLES as u32)
                        .wrapping_sub(gb.counter.lcd_count)
                        as i32;
                }
                if (lcd_cycles as i32) < halt_cycles {
                    halt_cycles = lcd_cycles as i32;
                }
            }
            if halt_cycles <= 0 {
                halt_cycles = 4;
            }
            inst_cycles = halt_cycles as u32;
            opcode = (oppair as i32 >> 8) as u8;
        }
        119 => {
            __gb_write(gb, gb.cpu_reg.hl.reg as u32, gb.cpu_reg.a);
            opcode = (oppair as i32 >> 8) as u8;
        }
        120 => {
            gb.cpu_reg.a = gb.cpu_reg.bc.bytes.b;
            opcode = (oppair as i32 >> 8) as u8;
        }
        121 => {
            gb.cpu_reg.a = gb.cpu_reg.bc.bytes.c;
            opcode = (oppair as i32 >> 8) as u8;
        }
        122 => {
            gb.cpu_reg.a = gb.cpu_reg.de.bytes.d;
            opcode = (oppair as i32 >> 8) as u8;
        }
        123 => {
            gb.cpu_reg.a = gb.cpu_reg.de.bytes.e;
            opcode = (oppair as i32 >> 8) as u8;
        }
        124 => {
            gb.cpu_reg.a = gb.cpu_reg.hl.bytes.h;
            opcode = (oppair as i32 >> 8) as u8;
        }
        125 => {
            gb.cpu_reg.a = gb.cpu_reg.hl.bytes.l;
            opcode = (oppair as i32 >> 8) as u8;
        }
        126 => {
            gb.cpu_reg.a = __gb_read(gb, gb.cpu_reg.hl.reg);
            opcode = (oppair as i32 >> 8) as u8;
        }
        127 => {
            opcode = (oppair as i32 >> 8) as u8;
        }
        128 => {
            let mut temp_12: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.bc.bytes.b as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_12 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.b as i32
                    ^ temp_12 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_12 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_12 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        129 => {
            let mut temp_13: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.bc.bytes.c as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_13 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.c as i32
                    ^ temp_13 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_13 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_13 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        130 => {
            let mut temp_14: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.de.bytes.d as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_14 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.d as i32
                    ^ temp_14 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_14 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_14 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        131 => {
            let mut temp_15: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.de.bytes.e as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_15 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.e as i32
                    ^ temp_15 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_15 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_15 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        132 => {
            let mut temp_16: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.hl.bytes.h as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_16 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.h as i32
                    ^ temp_16 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_16 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_16 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        133 => {
            let mut temp_17: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.hl.bytes.l as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_17 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.l as i32
                    ^ temp_17 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_17 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_17 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        134 => {
            let value_18 = __gb_read(gb, gb.cpu_reg.hl.reg);
            let mut temp_18: u16 = (gb.cpu_reg.a as i32
                + value_18 as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_18 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ value_18 as i32
                    ^ temp_18 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_18 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_18 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        135 => {
            let mut temp_19: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.a as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_19 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.a as i32
                    ^ temp_19 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_19 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_19 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        136 => {
            let mut temp_20: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.bc.bytes.b as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_20 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.b as i32
                    ^ temp_20 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_20 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_20 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        137 => {
            let mut temp_21: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.bc.bytes.c as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_21 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.c as i32
                    ^ temp_21 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_21 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_21 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        138 => {
            let mut temp_22: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.de.bytes.d as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_22 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.d as i32
                    ^ temp_22 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_22 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_22 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        139 => {
            let mut temp_23: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.de.bytes.e as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_23 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.e as i32
                    ^ temp_23 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_23 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_23 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        140 => {
            let mut temp_24: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.hl.bytes.h as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_24 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.h as i32
                    ^ temp_24 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_24 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_24 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        141 => {
            let mut temp_25: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.hl.bytes.l as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_25 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.l as i32
                    ^ temp_25 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_25 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_25 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        142 => {
            let hl_operand = __gb_read(gb, gb.cpu_reg.hl.reg);
            let mut temp_26: u16 = (gb.cpu_reg.a as i32
                + hl_operand as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_26 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ hl_operand as i32
                    ^ temp_26 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_26 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_26 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        143 => {
            let mut temp_27: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.a as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_27 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.a as i32
                    ^ temp_27 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_27 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_27 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        144 => {
            let mut temp_28: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.bc.bytes.b as i32 + 0))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_28 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.b as i32
                    ^ temp_28 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_28 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_28 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        145 => {
            let mut temp_29: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.bc.bytes.c as i32 + 0))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_29 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.c as i32
                    ^ temp_29 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_29 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_29 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        146 => {
            let mut temp_30: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.de.bytes.d as i32 + 0))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_30 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.d as i32
                    ^ temp_30 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_30 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_30 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        147 => {
            let mut temp_31: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.de.bytes.e as i32 + 0))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_31 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.e as i32
                    ^ temp_31 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_31 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_31 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        148 => {
            let mut temp_32: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.hl.bytes.h as i32 + 0))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_32 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.h as i32
                    ^ temp_32 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_32 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_32 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        149 => {
            let mut temp_33: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.hl.bytes.l as i32 + 0))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_33 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.l as i32
                    ^ temp_33 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_33 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_33 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        150 => {
            let hl_operand = __gb_read(gb, gb.cpu_reg.hl.reg);
            let mut temp_34: u16 = (gb.cpu_reg.a as i32
                - (hl_operand as i32 + 0))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_34 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ hl_operand as i32
                    ^ temp_34 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_34 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_34 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        151 => {
            gb.cpu_reg.a = 0;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(1);
            gb.cpu_reg.f.f_bits.set_n(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        152 => {
            let mut temp_35: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.bc.bytes.b as i32
                    + gb.cpu_reg.f.f_bits.c() as i32))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_35 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.b as i32
                    ^ temp_35 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_35 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_35 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        153 => {
            let mut temp_36: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.bc.bytes.c as i32
                    + gb.cpu_reg.f.f_bits.c() as i32))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_36 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.c as i32
                    ^ temp_36 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_36 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_36 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        154 => {
            let mut temp_37: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.de.bytes.d as i32
                    + gb.cpu_reg.f.f_bits.c() as i32))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_37 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.d as i32
                    ^ temp_37 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_37 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_37 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        155 => {
            let mut temp_38: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.de.bytes.e as i32
                    + gb.cpu_reg.f.f_bits.c() as i32))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_38 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.e as i32
                    ^ temp_38 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_38 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_38 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        156 => {
            let mut temp_39: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.hl.bytes.h as i32
                    + gb.cpu_reg.f.f_bits.c() as i32))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_39 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.h as i32
                    ^ temp_39 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_39 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_39 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        157 => {
            let mut temp_40: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.hl.bytes.l as i32
                    + gb.cpu_reg.f.f_bits.c() as i32))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_40 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.l as i32
                    ^ temp_40 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_40 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_40 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        158 => {
            let hl_operand = __gb_read(gb, gb.cpu_reg.hl.reg);
            let mut temp_41: u16 = (gb.cpu_reg.a as i32
                - (hl_operand as i32
                    + gb.cpu_reg.f.f_bits.c() as i32))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_41 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ hl_operand as i32
                    ^ temp_41 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_41 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_41 as i32 & 0xff) as u8;
            opcode = (oppair as i32 >> 8) as u8;
        }
        159 => {
            gb.cpu_reg.a = (if gb.cpu_reg.f.f_bits.c() != 0 {
                0xff
            } else {
                0
            }) as u8;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.f.f_bits.c() == 0) as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            (*gb)
                .cpu_reg
                .f
                .f_bits
                .set_h(gb.cpu_reg.f.f_bits.c() as u8);
            opcode = (oppair as i32 >> 8) as u8;
        }
        160 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                & gb.cpu_reg.bc.bytes.b as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        161 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                & gb.cpu_reg.bc.bytes.c as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        162 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                & gb.cpu_reg.de.bytes.d as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        163 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                & gb.cpu_reg.de.bytes.e as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        164 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                & gb.cpu_reg.hl.bytes.h as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        165 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                & gb.cpu_reg.hl.bytes.l as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        166 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                & __gb_read(gb, gb.cpu_reg.hl.reg) as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        167 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                & gb.cpu_reg.a as i32) as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        168 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ gb.cpu_reg.bc.bytes.b as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        169 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ gb.cpu_reg.bc.bytes.c as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        170 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ gb.cpu_reg.de.bytes.d as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        171 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ gb.cpu_reg.de.bytes.e as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        172 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ gb.cpu_reg.hl.bytes.h as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        173 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ gb.cpu_reg.hl.bytes.l as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        174 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ __gb_read(gb, gb.cpu_reg.hl.reg) as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        175 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ gb.cpu_reg.a as i32) as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        176 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | gb.cpu_reg.bc.bytes.b as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        177 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | gb.cpu_reg.bc.bytes.c as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        178 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | gb.cpu_reg.de.bytes.d as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        179 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | gb.cpu_reg.de.bytes.e as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        180 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | gb.cpu_reg.hl.bytes.h as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        181 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | gb.cpu_reg.hl.bytes.l as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        182 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | __gb_read(gb, gb.cpu_reg.hl.reg) as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        183 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | gb.cpu_reg.a as i32) as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        184 => {
            let mut temp_42: u16 = (gb.cpu_reg.a as i32
                - gb.cpu_reg.bc.bytes.b as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_42 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.b as i32
                    ^ temp_42 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_42 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        185 => {
            let mut temp_43: u16 = (gb.cpu_reg.a as i32
                - gb.cpu_reg.bc.bytes.c as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_43 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.c as i32
                    ^ temp_43 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_43 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        186 => {
            let mut temp_44: u16 = (gb.cpu_reg.a as i32
                - gb.cpu_reg.de.bytes.d as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_44 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.d as i32
                    ^ temp_44 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_44 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        187 => {
            let mut temp_45: u16 = (gb.cpu_reg.a as i32
                - gb.cpu_reg.de.bytes.e as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_45 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.e as i32
                    ^ temp_45 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_45 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        188 => {
            let mut temp_46: u16 = (gb.cpu_reg.a as i32
                - gb.cpu_reg.hl.bytes.h as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_46 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.h as i32
                    ^ temp_46 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_46 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        189 => {
            let mut temp_47: u16 = (gb.cpu_reg.a as i32
                - gb.cpu_reg.hl.bytes.l as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_47 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.l as i32
                    ^ temp_47 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_47 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        190 => {
            let hl_operand = __gb_read(gb, gb.cpu_reg.hl.reg);
            let mut temp_48: u16 = (gb.cpu_reg.a as i32
                - hl_operand as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_48 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ hl_operand as i32
                    ^ temp_48 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_48 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        191 => {
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(1);
            gb.cpu_reg.f.f_bits.set_n(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        192 => {
            if gb.cpu_reg.f.f_bits.z() == 0 {
                gb.cpu_reg.pc.bytes.c = __gb_read(gb, gb.cpu_reg.sp.reg);
                gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
                gb.cpu_reg.pc.bytes.p = __gb_read(gb, gb.cpu_reg.sp.reg);
                gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
                inst_cycles = inst_cycles.wrapping_add(12);
            }
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        193 => {
            gb.cpu_reg.bc.bytes.c = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            gb.cpu_reg.bc.bytes.b = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        194 => {
            if gb.cpu_reg.f.f_bits.z() == 0 {
                let mut c: u8 =
                    (oppair as i32 >> 8) as u8;
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                let mut p: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                gb.cpu_reg.pc.bytes.c = c;
                gb.cpu_reg.pc.bytes.p = p;
                inst_cycles = inst_cycles.wrapping_add(4);
            } else {
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + 2) as u16;
            }
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        195 => {
            let mut c_0: u8 =
                (oppair as i32 >> 8) as u8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut p_0: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.pc.bytes.c = c_0;
            gb.cpu_reg.pc.bytes.p = p_0;
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        196 => {
            if gb.cpu_reg.f.f_bits.z() == 0 {
                let mut c_1: u8 = 0;
                let mut p_1: u8 = 0;
                c_1 = (oppair as i32 >> 8) as u8;
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                p_1 = __gb_read(gb, gb.cpu_reg.pc.reg);
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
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
                gb.cpu_reg.pc.bytes.c = c_1;
                gb.cpu_reg.pc.bytes.p = p_1;
                inst_cycles = inst_cycles.wrapping_add(12);
            } else {
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + 2) as u16;
            }
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        197 => {
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                gb.cpu_reg.sp.reg as u32,
                gb.cpu_reg.bc.bytes.b,
            );
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                gb.cpu_reg.sp.reg as u32,
                gb.cpu_reg.bc.bytes.c,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        198 => {
            let mut val: u8 =
                (oppair as i32 >> 8) as u8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut temp_49: u16 = (gb.cpu_reg.a as i32
                + val as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_49 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ val as i32
                    ^ temp_49 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_49 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_49 as i32 & 0xff) as u8;
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        199 => {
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
            gb.cpu_reg.pc.reg = 0;
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        200 => {
            if gb.cpu_reg.f.f_bits.z() != 0 {
                gb.cpu_reg.pc.bytes.c = __gb_read(gb, gb.cpu_reg.sp.reg);
                gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
                gb.cpu_reg.pc.bytes.p = __gb_read(gb, gb.cpu_reg.sp.reg);
                gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
                inst_cycles = inst_cycles.wrapping_add(12);
                opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
            } else {
                opcode = (oppair as i32 >> 8) as u8;
            }
        }
        201 => {
            gb.cpu_reg.pc.bytes.c = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            gb.cpu_reg.pc.bytes.p = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        202 => {
            if gb.cpu_reg.f.f_bits.z() != 0 {
                let mut c_2: u8 =
                    (oppair as i32 >> 8) as u8;
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                let mut p_2: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                gb.cpu_reg.pc.bytes.c = c_2;
                gb.cpu_reg.pc.bytes.p = p_2;
                inst_cycles = inst_cycles.wrapping_add(4);
            } else {
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + 2) as u16;
            }
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        203 => {
            inst_cycles = __gb_execute_cb(gb) as u32;
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        204 => {
            if gb.cpu_reg.f.f_bits.z() != 0 {
                let mut c_3: u8 =
                    (oppair as i32 >> 8) as u8;
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                let mut p_3: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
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
                gb.cpu_reg.pc.bytes.c = c_3;
                gb.cpu_reg.pc.bytes.p = p_3;
                inst_cycles = inst_cycles.wrapping_add(12);
            } else {
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + 2) as u16;
            }
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        205 => {
            let mut c_4: u8 =
                (oppair as i32 >> 8) as u8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut p_4: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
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
            gb.cpu_reg.pc.bytes.c = c_4;
            gb.cpu_reg.pc.bytes.p = p_4;
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        206 => {
            let mut val_0: u8 =
                (oppair as i32 >> 8) as u8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut temp_50: u16 = (gb.cpu_reg.a as i32
                + val_0 as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_50 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ val_0 as i32
                    ^ temp_50 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_50 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_50 as i32 & 0xff) as u8;
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        207 => {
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
            gb.cpu_reg.pc.reg = 0x8;
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        208 => {
            if gb.cpu_reg.f.f_bits.c() == 0 {
                gb.cpu_reg.pc.bytes.c = __gb_read(gb, gb.cpu_reg.sp.reg);
                gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
                gb.cpu_reg.pc.bytes.p = __gb_read(gb, gb.cpu_reg.sp.reg);
                gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
                inst_cycles = inst_cycles.wrapping_add(12);
            }
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        209 => {
            gb.cpu_reg.de.bytes.e = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            gb.cpu_reg.de.bytes.d = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        210 => {
            if gb.cpu_reg.f.f_bits.c() == 0 {
                let mut c_5: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                let mut p_5: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                gb.cpu_reg.pc.bytes.c = c_5;
                gb.cpu_reg.pc.bytes.p = p_5;
                inst_cycles = inst_cycles.wrapping_add(4);
            } else {
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + 2) as u16;
            }
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        212 => {
            if gb.cpu_reg.f.f_bits.c() == 0 {
                let mut c_6: u8 =
                    (oppair as i32 >> 8) as u8;
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                let mut p_6: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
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
                gb.cpu_reg.pc.bytes.c = c_6;
                gb.cpu_reg.pc.bytes.p = p_6;
                inst_cycles = inst_cycles.wrapping_add(12);
            } else {
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + 2) as u16;
            }
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        213 => {
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                gb.cpu_reg.sp.reg as u32,
                gb.cpu_reg.de.bytes.d,
            );
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                gb.cpu_reg.sp.reg as u32,
                gb.cpu_reg.de.bytes.e,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        214 => {
            let mut val_1: u8 =
                (oppair as i32 >> 8) as u8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut temp_51: u16 =
                (gb.cpu_reg.a as i32 - val_1 as i32) as u16;
            gb.cpu_reg.f.f_bits.set_z(
                (temp_51 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_h(
                (if (gb.cpu_reg.a as i32
                    ^ val_1 as i32
                    ^ temp_51 as i32)
                    & 0x10
                    != 0
                {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_51 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.a =
                (temp_51 as i32 & 0xff) as u8;
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        215 => {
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
            gb.cpu_reg.pc.reg = 0x10;
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        216 => {
            if gb.cpu_reg.f.f_bits.c() != 0 {
                gb.cpu_reg.pc.bytes.c = __gb_read(gb, gb.cpu_reg.sp.reg);
                gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
                gb.cpu_reg.pc.bytes.p = __gb_read(gb, gb.cpu_reg.sp.reg);
                gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
                inst_cycles = inst_cycles.wrapping_add(12);
                opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
            } else {
                opcode = (oppair as i32 >> 8) as u8;
            }
        }
        217 => {
            gb.cpu_reg.pc.bytes.c = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            gb.cpu_reg.pc.bytes.p = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            gb.flags.gb_ime = (true_0 != 0) as bool;
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        218 => {
            if gb.cpu_reg.f.f_bits.c() != 0 {
                let mut c_7: u8 =
                    (oppair as i32 >> 8) as u8;
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                let mut p_7: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                gb.cpu_reg.pc.bytes.c = c_7;
                gb.cpu_reg.pc.bytes.p = p_7;
                inst_cycles = inst_cycles.wrapping_add(4);
            } else {
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + 2) as u16;
            }
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        220 => {
            if gb.cpu_reg.f.f_bits.c() != 0 {
                let mut c_8: u8 =
                    (oppair as i32 >> 8) as u8;
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                let mut p_8: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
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
                gb.cpu_reg.pc.bytes.c = c_8;
                gb.cpu_reg.pc.bytes.p = p_8;
                inst_cycles = inst_cycles.wrapping_add(12);
            } else {
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + 2) as u16;
            }
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        222 => {
            let mut val_2: u8 =
                (oppair as i32 >> 8) as u8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut temp_52: u16 = (gb.cpu_reg.a as i32
                - (val_2 as i32 + gb.cpu_reg.f.f_bits.c() as i32))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_52 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ val_2 as i32
                    ^ temp_52 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_52 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_52 as i32 & 0xff) as u8;
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        223 => {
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
            gb.cpu_reg.pc.reg = 0x18;
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        224 => {
            __gb_write(
                gb,
                (0xff00
                    | (oppair as i32 >> 8) as u8
                        as i32) as u32,
                gb.cpu_reg.a,
            );
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        225 => {
            gb.cpu_reg.hl.bytes.l = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            gb.cpu_reg.hl.bytes.h = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        226 => {
            __gb_write(
                gb,
                (0xff00 | gb.cpu_reg.bc.bytes.c as i32)
                    as u32,
                gb.cpu_reg.a,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        229 => {
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                gb.cpu_reg.sp.reg as u32,
                gb.cpu_reg.hl.bytes.h,
            );
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                gb.cpu_reg.sp.reg as u32,
                gb.cpu_reg.hl.bytes.l,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        230 => {
            let mut temp_53: u8 =
                (oppair as i32 >> 8) as u8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.a =
                (gb.cpu_reg.a as i32 & temp_53 as i32) as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        231 => {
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
            gb.cpu_reg.pc.reg = 0x20;
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        232 => {
            let mut offset: i8 =
                (oppair as i32 >> 8) as i8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_h(
                (if (gb.cpu_reg.sp.reg as i32 & 0xf)
                    + (offset as i32 & 0xf)
                    > 0xf
                {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_c(
                ((gb.cpu_reg.sp.reg as i32 & 0xff)
                    + (offset as i32 & 0xff)
                    > 0xff) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.sp.reg = (gb.cpu_reg.sp.reg as i32
                + offset as i32) as u16;
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        233 => {
            gb.cpu_reg.pc.reg = gb.cpu_reg.hl.reg;
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        234 => {
            let mut l_0: u8 =
                (oppair as i32 >> 8) as u8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut h_0: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut addr: u16 = (l_0 as i32
                | (h_0 as i32) << 8)
                as u16;
            __gb_write(gb, addr as u32, gb.cpu_reg.a);
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        238 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ (oppair as i32 >> 8) as u8
                    as i32) as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        239 => {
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
            gb.cpu_reg.pc.reg = 0x28;
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        240 => {
            gb.cpu_reg.a = __gb_read(
                gb,
                (0xff00
                    | (oppair as i32 >> 8) as u8
                        as i32) as u16,
            );
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        241 => {
            let mut temp_8_0: u8 = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_8_0 as i32 >> 7
                    & 1) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(
                (temp_8_0 as i32 >> 6
                    & 1) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                (temp_8_0 as i32 >> 5
                    & 1) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_c(
                (temp_8_0 as i32 >> 4
                    & 1) as u8 as u8,
            );
            gb.cpu_reg.a = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            opcode = (oppair as i32 >> 8) as u8;
        }
        242 => {
            gb.cpu_reg.a = __gb_read(
                gb,
                (0xff00 | gb.cpu_reg.bc.bytes.c as i32)
                    as u16,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        243 => {
            gb.flags.gb_ime = (false_0 != 0) as bool;
            opcode = (oppair as i32 >> 8) as u8;
        }
        245 => {
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(gb, gb.cpu_reg.sp.reg as u32, gb.cpu_reg.a);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                gb.cpu_reg.sp.reg as u32,
                ((gb.cpu_reg.f.f_bits.z() as i32) << 7
                    | (gb.cpu_reg.f.f_bits.n() as i32) << 6
                    | (gb.cpu_reg.f.f_bits.h() as i32) << 5
                    | (gb.cpu_reg.f.f_bits.c() as i32) << 4)
                    as u8,
            );
            opcode = (oppair as i32 >> 8) as u8;
        }
        246 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | (oppair as i32 >> 8) as u8
                    as i32) as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        247 => {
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
            gb.cpu_reg.pc.reg = 0x30;
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        248 => {
            let mut offset_0: i8 =
                (oppair as i32 >> 8) as i8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.hl.reg = (gb.cpu_reg.sp.reg as i32
                + offset_0 as i32) as u16;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_h(
                (if (gb.cpu_reg.sp.reg as i32 & 0xf)
                    + (offset_0 as i32 & 0xf)
                    > 0xf
                {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_c(
                (if (gb.cpu_reg.sp.reg as i32 & 0xff)
                    + (offset_0 as i32 & 0xff)
                    > 0xff
                {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        249 => {
            gb.cpu_reg.sp.reg = gb.cpu_reg.hl.reg;
            opcode = (oppair as i32 >> 8) as u8;
        }
        250 => {
            let mut l_1: u8 =
                (oppair as i32 >> 8) as u8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut h_1: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut addr_0: u16 = (l_1 as i32
                | (h_1 as i32) << 8)
                as u16;
            gb.cpu_reg.a = __gb_read(gb, addr_0);
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        251 => {
            gb.flags.gb_ime = (true_0 != 0) as bool;
            opcode = (oppair as i32 >> 8) as u8;
        }
        254 => {
            let mut val_3: u8 =
                (oppair as i32 >> 8) as u8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut temp_54: u16 =
                (gb.cpu_reg.a as i32 - val_3 as i32) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_54 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ val_3 as i32
                    ^ temp_54 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_54 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        255 => {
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
            gb.cpu_reg.pc.reg = 0x38;
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
        _ => {
            gb.gb_error.expect("non-null function pointer")(
                gb,
                GB_INVALID_OPCODE,
                (gb.cpu_reg.pc.reg as i32 - 1) as u16,
            );
            unreachable!();
        }
    }
    loop {
        __gb_tick_timer(gb, inst_cycles);
        __gb_tick_oam_dma(gb, inst_cycles);
        if gb.mbc == Mbc::Mbc3
            && gb.rtc_real.reg.high as i32 & 0x40
                == 0
        {
            gb.counter.rtc_count = (gb.counter.rtc_count as u32)
                .wrapping_add(inst_cycles as u32)
                as u32 as u32;
            while gb.counter.rtc_count >= 4194304
            {
                gb.counter.rtc_count = gb.counter.rtc_count.wrapping_sub(RTC_CYCLES);
                if (gb.rtc_real.reg.sec as i32 == 63)
                    as i32 as i32
                    != 0
                {
                    gb.rtc_real.reg.sec = 0;
                } else {
                    gb.rtc_real.reg.sec = gb.rtc_real.reg.sec.wrapping_add(1);
                    if gb.rtc_real.reg.sec as i32 != 60 {
                        continue;
                    }
                    gb.rtc_real.reg.sec = 0;
                    if gb.rtc_real.reg.min as i32 == 63 {
                        gb.rtc_real.reg.min = 0;
                    } else {
                        gb.rtc_real.reg.min = gb.rtc_real.reg.min.wrapping_add(1);
                        if gb.rtc_real.reg.min as i32 != 60
                        {
                            continue;
                        }
                        gb.rtc_real.reg.min = 0;
                        if gb.rtc_real.reg.hour as i32 == 31
                        {
                            gb.rtc_real.reg.hour = 0;
                        } else {
                            gb.rtc_real.reg.hour = gb.rtc_real.reg.hour.wrapping_add(1);
                            if gb.rtc_real.reg.hour as i32
                                != 24
                            {
                                continue;
                            }
                            gb.rtc_real.reg.hour = 0;
                            gb.rtc_real.reg.yday = gb.rtc_real.reg.yday.wrapping_add(1);
                            if gb.rtc_real.reg.yday as i32
                                != 0
                            {
                                continue;
                            }
                            if gb.rtc_real.reg.high as i32
                                & 1
                                != 0
                            {
                                gb.rtc_real.reg.high = (gb.rtc_real.reg.high
                                    as i32
                                    | 0x80)
                                    as u8;
                            }
                            gb.rtc_real.reg.high = (gb.rtc_real.reg.high
                                as i32
                                ^ 1)
                                as u8;
                        }
                    }
                }
            }
        }
        if gb.sc() & SERIAL_SC_TX_START != 0 {
            let mut serial_cycles_0: u32 = SERIAL_CYCLES_1KB as u32;
            if gb.counter.serial_count == 0 && gb.gb_serial_tx.is_some() {
                gb.gb_serial_tx.expect("non-null function pointer")(
                    gb,
                    gb.sb(),
                );
            }
            if gb.sc() & 0x3 != 0
            {
                serial_cycles_0 = SERIAL_CYCLES_32KB as u32;
            }
            gb.counter.serial_count = gb.counter.serial_count.wrapping_add(inst_cycles);
            if gb.counter.serial_count >= serial_cycles_0 as u32 {
                let mut rx: u8 = 0;
                if gb.gb_serial_rx.is_some()
                    && gb.gb_serial_rx.expect("non-null function pointer")(gb, &mut rx)
                        as u32
                        == GB_SERIAL_RX_SUCCESS as i32 as u32
                {
                    gb.set_sb(rx);
                    gb.set_sc((gb.sc()
                            & 0x1));
                    gb.set_interrupt_flag((gb.interrupt_flag() | Interrupt::Serial.mask()));
                } else if gb.sc() & SERIAL_SC_CLOCK_SRC
                    != 0
                {
                    gb.set_sb(0xff);
                    gb.set_sc((gb.sc()
                            & 0x1));
                    gb.set_interrupt_flag((gb.interrupt_flag() | Interrupt::Serial.mask()));
                }
                gb.counter.serial_count = 0;
            }
        }

        if gb.lcdc() & LCDC_ENABLE == 0 {
            gb.counter.lcd_off_count = (gb.counter.lcd_off_count as u32)
                .wrapping_add(inst_cycles as u32)
                as u32 as u32;
            if gb.counter.lcd_off_count >= LCD_FRAME_CYCLES as u32 {
                gb.counter.lcd_off_count = (*gb)
                    .counter
                    .lcd_off_count
                    .wrapping_sub(LCD_FRAME_CYCLES as u32);
                gb.flags.gb_frame = (true_0 != 0) as bool;
            }
        } else {
            if inst_cycles > 1 {
                gb.counter.lcd_count = (*gb)
                    .counter
                    .lcd_count
                    .wrapping_add(inst_cycles >> gb.cgb.doubleSpeed as i32);
            } else {
                gb.counter.lcd_count = gb.counter.lcd_count.wrapping_add(inst_cycles);
            }
            if gb.counter.lcd_count >= LCD_LINE_CYCLES as u32 {
                gb.counter.lcd_count = (*gb)
                    .counter
                    .lcd_count
                    .wrapping_sub(LCD_LINE_CYCLES as u32);
                gb.set_ly((gb.ly() + 1));
                if gb.ly() == LCD_VERT_LINES {
                    gb.set_ly(0);
                }
                if gb.ly()
                    == gb.lyc()
                {
                    gb.set_stat((gb.stat() | STAT_LYC_COINC));
                    if gb.stat() & STAT_LYC_INTR != 0 {
                        gb.set_interrupt_flag((gb.interrupt_flag() | Interrupt::LcdStat.mask()));
                    }
                } else {
                    gb.set_stat((gb.stat()
                            & 0xfb));
                }
                if gb.ly() == LCD_HEIGHT {
                    gb.set_stat((gb.stat() & !STAT_MODE
                            | IO_STAT_MODE_VBLANK));
                    gb.flags.gb_frame = (true_0 != 0) as bool;
                    gb.set_interrupt_flag((gb.interrupt_flag() | Interrupt::VBlank.mask()));
                    gb.flags.lcd_blank = (false_0 != 0) as bool;
                    if gb.stat() & STAT_MODE_1_INTR != 0
                    {
                        gb.set_interrupt_flag((gb.interrupt_flag() | Interrupt::LcdStat.mask()));
                    }
                    if gb.direct.frame_skip() {
                        (*gb)
                            .display
                            .set_frame_skip_count(!gb.display.frame_skip_count() as bool);
                    }
                    if gb.direct.interlace()
                        && (!gb.direct.frame_skip()
                            || gb.display.frame_skip_count())
                    {
                        (*gb)
                            .display
                            .set_interlace_count(!gb.display.interlace_count() as bool);
                    }
                    if gb.flags.gb_halt
                        && gb.interrupt_enable() == 0
                    {
                        break;
                    }
                } else if (gb.ly()) < LCD_HEIGHT {
                    if gb.ly()
                        == 0
                    {
                        gb.display.WY = gb.wy();
                        gb.display.window_clear = 0;
                    }
                    gb.set_stat((gb.stat() & !STAT_MODE
                            | IO_STAT_MODE_OAM_SCAN));
                    gb.counter.lcd_count = 0;
                    if gb.cgb.cgbMode != 0
                        && gb.cgb.dmaActive == 0
                        && gb.cgb.dmaMode != 0
                    {
                        let mut i: u8 = 0;
                        while (i as i32) < 0x10 {
                            let mut val_4: u32 = __gb_read32(
                                gb,
                                ((gb.cgb.dmaSource as i32
                                    & 0xfff0)
                                    + i as i32)
                                    as u16,
                            );
                            __gb_write32(
                                gb,
                                ((gb.cgb.dmaDest as i32
                                    & 0x1ff0
                                    | 0x8000)
                                    + i as i32)
                                    as u16,
                                val_4,
                            );
                            i = (i as i32 + 4) as u8;
                        }
                        gb.cgb.dmaSource = (gb.cgb.dmaSource as i32
                            + 0x10)
                            as u16;
                        gb.cgb.dmaDest = (gb.cgb.dmaDest as i32
                            + 0x10)
                            as u16;
                        gb.cgb.dmaSize = gb.cgb.dmaSize.wrapping_sub(1);
                        if gb.cgb.dmaSize == 0 {
                            gb.cgb.dmaActive = 1;
                        }
                    }
                    if gb.stat() & STAT_MODE_2_INTR != 0
                    {
                        gb.set_interrupt_flag((gb.interrupt_flag() | Interrupt::LcdStat.mask()));
                    }
                    inst_cycles = LCD_MODE2_OAM_SCAN_DURATION as u32;
                }
            } else if gb.stat() & STAT_MODE
                == IO_STAT_MODE_LCD_DRAW
                && gb.counter.lcd_count >= LCD_MODE3_LCD_DRAW_END as u32
            {
                gb.set_stat((gb.stat() & !STAT_MODE
                        | IO_STAT_MODE_HBLANK));
                if gb.stat() & STAT_MODE_0_INTR != 0 {
                    gb.set_interrupt_flag(gb.interrupt_flag() | Interrupt::LcdStat.mask());
                }
                if gb.counter.lcd_count < LCD_MODE0_HBLANK_MAX_DRUATION as u32 {
                    inst_cycles = (LCD_MODE0_HBLANK_MAX_DRUATION as u32)
                        .wrapping_sub(gb.counter.lcd_count);
                }
            } else if gb.stat() & STAT_MODE
                == IO_STAT_MODE_OAM_SCAN
                && gb.counter.lcd_count >= LCD_MODE2_OAM_SCAN_END as u32
            {
                gb.set_stat((gb.stat() & !STAT_MODE
                        | IO_STAT_MODE_LCD_DRAW));
                if !gb.flags.lcd_blank {
                    __gb_draw_line(gb);
                }
                if gb.counter.lcd_count < LCD_MODE3_LCD_DRAW_MIN_DURATION as u32 {
                    inst_cycles = (LCD_MODE3_LCD_DRAW_MIN_DURATION as u32)
                        .wrapping_sub(gb.counter.lcd_count);
                }
            }
        }
        if !(gb.flags.gb_halt
            && gb.interrupt_flag()
                & gb.interrupt_enable()
                == 0)
        {
            break;
        }
    }
    if gb.flags.gb_halt
        || gb.flags.gb_ime
            && gb.interrupt_flag()
                & gb.interrupt_enable()
                & Interrupt::ALL_MASK
                != 0
    {
        gb.flags.gb_halt = (false_0 != 0) as bool;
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
            opcode = __gb_read(gb, gb.cpu_reg.pc.reg);
        }
    }
    gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
    inst_cycles = OP_CYCLES[opcode as usize] as u32;
    match opcode as i32 {
        1 => {
            gb.cpu_reg.bc.bytes.c = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.bc.bytes.b = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
        }
        2 => {
            __gb_write(gb, gb.cpu_reg.bc.reg as u32, gb.cpu_reg.a);
        }
        3 => {
            gb.cpu_reg.bc.reg = gb.cpu_reg.bc.reg.wrapping_add(1);
        }
        4 => {
            gb.cpu_reg.bc.bytes.b = gb.cpu_reg.bc.bytes.b.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.bc.bytes.b as i32 & 0xf
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.bc.bytes.b == 0)
                    as i32 as u8 as u8,
            );
        }
        5 => {
            gb.cpu_reg.bc.bytes.b = gb.cpu_reg.bc.bytes.b.wrapping_sub(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.bc.bytes.b as i32 & 0xf
                    == 0xf) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.bc.bytes.b == 0)
                    as i32 as u8 as u8,
            );
        }
        6 => {
            gb.cpu_reg.bc.bytes.b = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
        }
        7 => {
            gb.cpu_reg.a = ((gb.cpu_reg.a as i32) << 1
                | gb.cpu_reg.a as i32 >> 7)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_c(
                (gb.cpu_reg.a as i32 & 0x1) as u8
                    as u8,
            );
        }
        8 => {
            let mut l_2: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut h_2: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut addr_1: u16 = (l_2 as i32
                | (h_2 as i32) << 8)
                as u16;
            __gb_write(gb, addr_1 as u32, gb.cpu_reg.sp.bytes.p);
            addr_1 = addr_1.wrapping_add(1);
            __gb_write(gb, addr_1 as u32, gb.cpu_reg.sp.bytes.s);
        }
        9 => {
            let mut temp_55: u32 = (gb.cpu_reg.hl.reg as i32
                + gb.cpu_reg.bc.reg as i32)
                as u32;
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_h(
                (if (temp_55
                    ^ gb.cpu_reg.hl.reg as u32
                    ^ gb.cpu_reg.bc.reg as u32)
                    & 0x1000
                    != 0
                {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_55 & 0xffff0000 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.hl.reg = (temp_55 & 0xffff) as u16;
        }
        10 => {
            gb.cpu_reg.a = __gb_read(gb, gb.cpu_reg.bc.reg);
        }
        11 => {
            gb.cpu_reg.bc.reg = gb.cpu_reg.bc.reg.wrapping_sub(1);
        }
        12 => {
            gb.cpu_reg.bc.bytes.c = gb.cpu_reg.bc.bytes.c.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.bc.bytes.c as i32 & 0xf
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.bc.bytes.c == 0)
                    as i32 as u8 as u8,
            );
        }
        13 => {
            gb.cpu_reg.bc.bytes.c = gb.cpu_reg.bc.bytes.c.wrapping_sub(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.bc.bytes.c as i32 & 0xf
                    == 0xf) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.bc.bytes.c == 0)
                    as i32 as u8 as u8,
            );
        }
        14 => {
            gb.cpu_reg.bc.bytes.c = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
        }
        15 => {
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_c(
                (gb.cpu_reg.a as i32 & 0x1) as u8
                    as u8,
            );
            gb.cpu_reg.a = (gb.cpu_reg.a as i32 >> 1
                | (gb.cpu_reg.a as i32) << 7)
                as u8;
        }
        16 => {
            if gb.cgb.cgbMode as i32
                & gb.cgb.doubleSpeedPrep as i32
                != 0
            {
                gb.cgb.doubleSpeedPrep = 0;
                gb.cgb.doubleSpeed = (gb.cgb.doubleSpeed as i32
                    ^ 1) as u8;
            }
        }
        17 => {
            gb.cpu_reg.de.bytes.e = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.de.bytes.d = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
        }
        18 => {
            __gb_write(gb, gb.cpu_reg.de.reg as u32, gb.cpu_reg.a);
        }
        19 => {
            gb.cpu_reg.de.reg = gb.cpu_reg.de.reg.wrapping_add(1);
        }
        20 => {
            gb.cpu_reg.de.bytes.d = gb.cpu_reg.de.bytes.d.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.de.bytes.d as i32 & 0xf
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.de.bytes.d == 0)
                    as i32 as u8 as u8,
            );
        }
        21 => {
            gb.cpu_reg.de.bytes.d = gb.cpu_reg.de.bytes.d.wrapping_sub(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.de.bytes.d as i32 & 0xf
                    == 0xf) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.de.bytes.d == 0)
                    as i32 as u8 as u8,
            );
        }
        22 => {
            gb.cpu_reg.de.bytes.d = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
        }
        23 => {
            let mut temp_56: u8 = gb.cpu_reg.a;
            gb.cpu_reg.a = ((gb.cpu_reg.a as i32) << 1
                | gb.cpu_reg.f.f_bits.c() as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_c(
                (temp_56 as i32 >> 7
                    & 0x1) as u8 as u8,
            );
        }
        24 => {
            let mut temp_57: i8 = __gb_read(gb, gb.cpu_reg.pc.reg) as i8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                + temp_57 as i32) as u16;
        }
        25 => {
            let mut temp_58: u32 = (gb.cpu_reg.hl.reg as i32
                + gb.cpu_reg.de.reg as i32)
                as u32;
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_h(
                (if (temp_58
                    ^ gb.cpu_reg.hl.reg as u32
                    ^ gb.cpu_reg.de.reg as u32)
                    & 0x1000
                    != 0
                {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_58 & 0xffff0000 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.hl.reg = (temp_58 & 0xffff) as u16;
        }
        26 => {
            gb.cpu_reg.a = __gb_read(gb, gb.cpu_reg.de.reg);
        }
        27 => {
            gb.cpu_reg.de.reg = gb.cpu_reg.de.reg.wrapping_sub(1);
        }
        28 => {
            gb.cpu_reg.de.bytes.e = gb.cpu_reg.de.bytes.e.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.de.bytes.e as i32 & 0xf
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.de.bytes.e == 0)
                    as i32 as u8 as u8,
            );
        }
        29 => {
            gb.cpu_reg.de.bytes.e = gb.cpu_reg.de.bytes.e.wrapping_sub(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.de.bytes.e as i32 & 0xf
                    == 0xf) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.de.bytes.e == 0)
                    as i32 as u8 as u8,
            );
        }
        30 => {
            gb.cpu_reg.de.bytes.e = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
        }
        31 => {
            let mut temp_59: u8 = gb.cpu_reg.a;
            gb.cpu_reg.a = (gb.cpu_reg.a as i32 >> 1
                | (gb.cpu_reg.f.f_bits.c() as i32) << 7)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_c(
                (temp_59 as i32 & 0x1) as u8 as u8,
            );
        }
        32 => {
            if gb.cpu_reg.f.f_bits.z() == 0 {
                let mut temp_60: i8 = __gb_read(gb, gb.cpu_reg.pc.reg) as i8;
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + temp_60 as i32)
                    as u16;
                inst_cycles = inst_cycles.wrapping_add(4);
            } else {
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            }
        }
        33 => {
            gb.cpu_reg.hl.bytes.l = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.hl.bytes.h = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
        }
        34 => {
            __gb_write(gb, gb.cpu_reg.hl.reg as u32, gb.cpu_reg.a);
            gb.cpu_reg.hl.reg = gb.cpu_reg.hl.reg.wrapping_add(1);
        }
        35 => {
            gb.cpu_reg.hl.reg = gb.cpu_reg.hl.reg.wrapping_add(1);
        }
        36 => {
            gb.cpu_reg.hl.bytes.h = gb.cpu_reg.hl.bytes.h.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.hl.bytes.h as i32 & 0xf
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.hl.bytes.h == 0)
                    as i32 as u8 as u8,
            );
        }
        37 => {
            gb.cpu_reg.hl.bytes.h = gb.cpu_reg.hl.bytes.h.wrapping_sub(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.hl.bytes.h as i32 & 0xf
                    == 0xf) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.hl.bytes.h == 0)
                    as i32 as u8 as u8,
            );
        }
        38 => {
            gb.cpu_reg.hl.bytes.h = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
        }
        39 => {
            let mut a_0: i16 = gb.cpu_reg.a as i16;
            if gb.cpu_reg.f.f_bits.n() != 0 {
                if gb.cpu_reg.f.f_bits.h() != 0 {
                    a_0 = (a_0 as i32 - 0x6
                        & 0xff) as i16;
                }
                if gb.cpu_reg.f.f_bits.c() != 0 {
                    a_0 = (a_0 as i32 - 0x60) as i16;
                }
            } else {
                if gb.cpu_reg.f.f_bits.h() != 0
                    || a_0 as i32 & 0xf
                        > 9
                {
                    a_0 = (a_0 as i32 + 0x6) as i16;
                }
                if gb.cpu_reg.f.f_bits.c() != 0
                    || a_0 as i32 > 0x9f
                {
                    a_0 = (a_0 as i32 + 0x60) as i16;
                }
            }
            if a_0 as i32 & 0x100
                == 0x100
            {
                gb.cpu_reg.f.f_bits.set_c(1);
            }
            gb.cpu_reg.a = a_0 as u8;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(0);
        }
        40 => {
            if gb.cpu_reg.f.f_bits.z() != 0 {
                let mut temp_61: i8 = __gb_read(gb, gb.cpu_reg.pc.reg) as i8;
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + temp_61 as i32)
                    as u16;
                inst_cycles = inst_cycles.wrapping_add(4);
            } else {
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            }
        }
        41 => {
            gb.cpu_reg.f.f_bits.set_c(
                (gb.cpu_reg.hl.reg as i32 & 0x8000
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.hl.reg = ((gb.cpu_reg.hl.reg as i32)
                << 1) as u16;
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.hl.reg as i32 & 0x1000
                    > 0) as i32 as u8
                    as u8,
            );
        }
        42 => {
            gb.cpu_reg.a = __gb_read(gb, gb.cpu_reg.hl.reg);
            gb.cpu_reg.hl.reg = gb.cpu_reg.hl.reg.wrapping_add(1);
        }
        43 => {
            gb.cpu_reg.hl.reg = gb.cpu_reg.hl.reg.wrapping_sub(1);
        }
        44 => {
            gb.cpu_reg.hl.bytes.l = gb.cpu_reg.hl.bytes.l.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.hl.bytes.l as i32 & 0xf
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.hl.bytes.l == 0)
                    as i32 as u8 as u8,
            );
        }
        45 => {
            gb.cpu_reg.hl.bytes.l = gb.cpu_reg.hl.bytes.l.wrapping_sub(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.hl.bytes.l as i32 & 0xf
                    == 0xf) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.hl.bytes.l == 0)
                    as i32 as u8 as u8,
            );
        }
        46 => {
            gb.cpu_reg.hl.bytes.l = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
        }
        47 => {
            gb.cpu_reg.a = !(gb.cpu_reg.a as i32) as u8;
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_h(1);
        }
        48 => {
            if gb.cpu_reg.f.f_bits.c() == 0 {
                let mut temp_62: i8 = __gb_read(gb, gb.cpu_reg.pc.reg) as i8;
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + temp_62 as i32)
                    as u16;
                inst_cycles = inst_cycles.wrapping_add(4);
            } else {
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            }
        }
        49 => {
            gb.cpu_reg.sp.bytes.p = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.sp.bytes.s = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
        }
        50 => {
            __gb_write(gb, gb.cpu_reg.hl.reg as u32, gb.cpu_reg.a);
            gb.cpu_reg.hl.reg = gb.cpu_reg.hl.reg.wrapping_sub(1);
        }
        51 => {
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
        }
        52 => {
            let mut temp_63: u8 = __gb_read(gb, gb.cpu_reg.hl.reg);
            temp_63 = temp_63.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_h(
                (temp_63 as i32 & 0xf
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_63 == 0) as i32
                    as u8 as u8,
            );
            __gb_write(gb, gb.cpu_reg.hl.reg as u32, temp_63);
        }
        53 => {
            let mut temp_64: u8 = __gb_read(gb, gb.cpu_reg.hl.reg);
            temp_64 = temp_64.wrapping_sub(1);
            gb.cpu_reg.f.f_bits.set_h(
                (temp_64 as i32 & 0xf
                    == 0xf) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_64 == 0) as i32
                    as u8 as u8,
            );
            __gb_write(gb, gb.cpu_reg.hl.reg as u32, temp_64);
        }
        54 => {
            let v0 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            __gb_write(
                gb,
                gb.cpu_reg.hl.reg as u32,
                v0,
            );
        }
        55 => {
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_h(0);
            gb.cpu_reg.f.f_bits.set_c(1);
        }
        56 => {
            if gb.cpu_reg.f.f_bits.c() != 0 {
                let mut temp_65: i8 = __gb_read(gb, gb.cpu_reg.pc.reg) as i8;
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + temp_65 as i32)
                    as u16;
                inst_cycles = inst_cycles.wrapping_add(4);
            } else {
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            }
        }
        57 => {
            let mut temp_66: u32 = (gb.cpu_reg.hl.reg as i32
                + gb.cpu_reg.sp.reg as i32)
                as u32;
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_h(
                (if (gb.cpu_reg.hl.reg as i32 & 0xfff)
                    + (gb.cpu_reg.sp.reg as i32 & 0xfff)
                    & 0x1000
                    != 0
                {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_66 & 0x10000 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.hl.reg = temp_66 as u16;
        }
        58 => {
            gb.cpu_reg.a = __gb_read(gb, gb.cpu_reg.hl.reg);
            gb.cpu_reg.hl.reg = gb.cpu_reg.hl.reg.wrapping_sub(1);
        }
        59 => {
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
        }
        60 => {
            gb.cpu_reg.a = gb.cpu_reg.a.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.a as i32 & 0xf
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        61 => {
            gb.cpu_reg.a = gb.cpu_reg.a.wrapping_sub(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.a as i32 & 0xf
                    == 0xf) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        62 => {
            gb.cpu_reg.a = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
        }
        63 => {
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_h(0);
            (*gb)
                .cpu_reg
                .f
                .f_bits
                .set_c(!(gb.cpu_reg.f.f_bits.c() as i32) as u8 as u8);
        }
        65 => {
            gb.cpu_reg.bc.bytes.b = gb.cpu_reg.bc.bytes.c;
        }
        66 => {
            gb.cpu_reg.bc.bytes.b = gb.cpu_reg.de.bytes.d;
        }
        67 => {
            gb.cpu_reg.bc.bytes.b = gb.cpu_reg.de.bytes.e;
        }
        68 => {
            gb.cpu_reg.bc.bytes.b = gb.cpu_reg.hl.bytes.h;
        }
        69 => {
            gb.cpu_reg.bc.bytes.b = gb.cpu_reg.hl.bytes.l;
        }
        70 => {
            gb.cpu_reg.bc.bytes.b = __gb_read(gb, gb.cpu_reg.hl.reg);
        }
        71 => {
            gb.cpu_reg.bc.bytes.b = gb.cpu_reg.a;
        }
        72 => {
            gb.cpu_reg.bc.bytes.c = gb.cpu_reg.bc.bytes.b;
        }
        74 => {
            gb.cpu_reg.bc.bytes.c = gb.cpu_reg.de.bytes.d;
        }
        75 => {
            gb.cpu_reg.bc.bytes.c = gb.cpu_reg.de.bytes.e;
        }
        76 => {
            gb.cpu_reg.bc.bytes.c = gb.cpu_reg.hl.bytes.h;
        }
        77 => {
            gb.cpu_reg.bc.bytes.c = gb.cpu_reg.hl.bytes.l;
        }
        78 => {
            gb.cpu_reg.bc.bytes.c = __gb_read(gb, gb.cpu_reg.hl.reg);
        }
        79 => {
            gb.cpu_reg.bc.bytes.c = gb.cpu_reg.a;
        }
        80 => {
            gb.cpu_reg.de.bytes.d = gb.cpu_reg.bc.bytes.b;
        }
        81 => {
            gb.cpu_reg.de.bytes.d = gb.cpu_reg.bc.bytes.c;
        }
        83 => {
            gb.cpu_reg.de.bytes.d = gb.cpu_reg.de.bytes.e;
        }
        84 => {
            gb.cpu_reg.de.bytes.d = gb.cpu_reg.hl.bytes.h;
        }
        85 => {
            gb.cpu_reg.de.bytes.d = gb.cpu_reg.hl.bytes.l;
        }
        86 => {
            gb.cpu_reg.de.bytes.d = __gb_read(gb, gb.cpu_reg.hl.reg);
        }
        87 => {
            gb.cpu_reg.de.bytes.d = gb.cpu_reg.a;
        }
        88 => {
            gb.cpu_reg.de.bytes.e = gb.cpu_reg.bc.bytes.b;
        }
        89 => {
            gb.cpu_reg.de.bytes.e = gb.cpu_reg.bc.bytes.c;
        }
        90 => {
            gb.cpu_reg.de.bytes.e = gb.cpu_reg.de.bytes.d;
        }
        92 => {
            gb.cpu_reg.de.bytes.e = gb.cpu_reg.hl.bytes.h;
        }
        93 => {
            gb.cpu_reg.de.bytes.e = gb.cpu_reg.hl.bytes.l;
        }
        94 => {
            gb.cpu_reg.de.bytes.e = __gb_read(gb, gb.cpu_reg.hl.reg);
        }
        95 => {
            gb.cpu_reg.de.bytes.e = gb.cpu_reg.a;
        }
        96 => {
            gb.cpu_reg.hl.bytes.h = gb.cpu_reg.bc.bytes.b;
        }
        97 => {
            gb.cpu_reg.hl.bytes.h = gb.cpu_reg.bc.bytes.c;
        }
        98 => {
            gb.cpu_reg.hl.bytes.h = gb.cpu_reg.de.bytes.d;
        }
        99 => {
            gb.cpu_reg.hl.bytes.h = gb.cpu_reg.de.bytes.e;
        }
        101 => {
            gb.cpu_reg.hl.bytes.h = gb.cpu_reg.hl.bytes.l;
        }
        102 => {
            gb.cpu_reg.hl.bytes.h = __gb_read(gb, gb.cpu_reg.hl.reg);
        }
        103 => {
            gb.cpu_reg.hl.bytes.h = gb.cpu_reg.a;
        }
        104 => {
            gb.cpu_reg.hl.bytes.l = gb.cpu_reg.bc.bytes.b;
        }
        105 => {
            gb.cpu_reg.hl.bytes.l = gb.cpu_reg.bc.bytes.c;
        }
        106 => {
            gb.cpu_reg.hl.bytes.l = gb.cpu_reg.de.bytes.d;
        }
        107 => {
            gb.cpu_reg.hl.bytes.l = gb.cpu_reg.de.bytes.e;
        }
        108 => {
            gb.cpu_reg.hl.bytes.l = gb.cpu_reg.hl.bytes.h;
        }
        110 => {
            gb.cpu_reg.hl.bytes.l = __gb_read(gb, gb.cpu_reg.hl.reg);
        }
        111 => {
            gb.cpu_reg.hl.bytes.l = gb.cpu_reg.a;
        }
        112 => {
            __gb_write(
                gb,
                gb.cpu_reg.hl.reg as u32,
                gb.cpu_reg.bc.bytes.b,
            );
        }
        113 => {
            __gb_write(
                gb,
                gb.cpu_reg.hl.reg as u32,
                gb.cpu_reg.bc.bytes.c,
            );
        }
        114 => {
            __gb_write(
                gb,
                gb.cpu_reg.hl.reg as u32,
                gb.cpu_reg.de.bytes.d,
            );
        }
        115 => {
            __gb_write(
                gb,
                gb.cpu_reg.hl.reg as u32,
                gb.cpu_reg.de.bytes.e,
            );
        }
        116 => {
            __gb_write(
                gb,
                gb.cpu_reg.hl.reg as u32,
                gb.cpu_reg.hl.bytes.h,
            );
        }
        117 => {
            __gb_write(
                gb,
                gb.cpu_reg.hl.reg as u32,
                gb.cpu_reg.hl.bytes.l,
            );
        }
        118 => {
            let mut halt_cycles_0: i32 = INT_FAST16_MAX;
            gb.flags.gb_halt = (true_0 != 0) as bool;
            if gb.sc() & SERIAL_SC_TX_START != 0 {
                let mut serial_cycles_1: i32 = (SERIAL_CYCLES as u32)
                    .wrapping_sub(gb.counter.serial_count)
                    as i32;
                if (serial_cycles_1 as i32) < halt_cycles_0 {
                    halt_cycles_0 = serial_cycles_1 as i32;
                }
            }
            if gb.tac() & IO_TAC_ENABLE_MASK != 0 {
                let mut tac_cycles_0: i32 =
                    __gb_timer_cycles_until_edge(gb) as i32;
                if (tac_cycles_0 as i32) < halt_cycles_0 {
                    halt_cycles_0 = tac_cycles_0 as i32;
                }
            }
            if gb.lcdc() & LCDC_ENABLE != 0 {
                let mut lcd_cycles_0: i32 = 0;
                if gb.stat() & STAT_MODE
                    == IO_STAT_MODE_HBLANK
                {
                    lcd_cycles_0 = (LCD_MODE0_HBLANK_MAX_DRUATION as u32)
                        .wrapping_sub(gb.counter.lcd_count)
                        as i32;
                } else if gb.stat() & STAT_MODE
                    == IO_STAT_MODE_OAM_SCAN
                {
                    lcd_cycles_0 = (LCD_MODE3_LCD_DRAW_MIN_DURATION as u32)
                        .wrapping_sub(gb.counter.lcd_count)
                        as i32;
                } else if gb.stat() & STAT_MODE
                    == IO_STAT_MODE_LCD_DRAW
                {
                    lcd_cycles_0 = (LCD_MODE0_HBLANK_MAX_DRUATION as u32)
                        .wrapping_sub(gb.counter.lcd_count)
                        as i32;
                } else {
                    lcd_cycles_0 = (LCD_LINE_CYCLES as u32)
                        .wrapping_sub(gb.counter.lcd_count)
                        as i32;
                }
                if (lcd_cycles_0 as i32) < halt_cycles_0 {
                    halt_cycles_0 = lcd_cycles_0 as i32;
                }
            }
            if halt_cycles_0 <= 0 {
                halt_cycles_0 = 4;
            }
            inst_cycles = halt_cycles_0 as u32;
        }
        119 => {
            __gb_write(gb, gb.cpu_reg.hl.reg as u32, gb.cpu_reg.a);
        }
        120 => {
            gb.cpu_reg.a = gb.cpu_reg.bc.bytes.b;
        }
        121 => {
            gb.cpu_reg.a = gb.cpu_reg.bc.bytes.c;
        }
        122 => {
            gb.cpu_reg.a = gb.cpu_reg.de.bytes.d;
        }
        123 => {
            gb.cpu_reg.a = gb.cpu_reg.de.bytes.e;
        }
        124 => {
            gb.cpu_reg.a = gb.cpu_reg.hl.bytes.h;
        }
        125 => {
            gb.cpu_reg.a = gb.cpu_reg.hl.bytes.l;
        }
        126 => {
            gb.cpu_reg.a = __gb_read(gb, gb.cpu_reg.hl.reg);
        }
        0 | 64 | 73 | 82 | 91 | 100 | 109 | 127 => {}
        128 => {
            let mut temp_67: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.bc.bytes.b as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_67 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.b as i32
                    ^ temp_67 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_67 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_67 as i32 & 0xff) as u8;
        }
        129 => {
            let mut temp_68: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.bc.bytes.c as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_68 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.c as i32
                    ^ temp_68 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_68 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_68 as i32 & 0xff) as u8;
        }
        130 => {
            let mut temp_69: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.de.bytes.d as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_69 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.d as i32
                    ^ temp_69 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_69 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_69 as i32 & 0xff) as u8;
        }
        131 => {
            let mut temp_70: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.de.bytes.e as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_70 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.e as i32
                    ^ temp_70 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_70 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_70 as i32 & 0xff) as u8;
        }
        132 => {
            let mut temp_71: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.hl.bytes.h as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_71 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.h as i32
                    ^ temp_71 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_71 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_71 as i32 & 0xff) as u8;
        }
        133 => {
            let mut temp_72: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.hl.bytes.l as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_72 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.l as i32
                    ^ temp_72 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_72 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_72 as i32 & 0xff) as u8;
        }
        134 => {
            let value_73 = __gb_read(gb, gb.cpu_reg.hl.reg);
            let mut temp_73: u16 = (gb.cpu_reg.a as i32
                + value_73 as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_73 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ value_73 as i32
                    ^ temp_73 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_73 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_73 as i32 & 0xff) as u8;
        }
        135 => {
            let mut temp_74: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.a as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_74 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.a as i32
                    ^ temp_74 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_74 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_74 as i32 & 0xff) as u8;
        }
        136 => {
            let mut temp_75: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.bc.bytes.b as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_75 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.b as i32
                    ^ temp_75 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_75 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_75 as i32 & 0xff) as u8;
        }
        137 => {
            let mut temp_76: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.bc.bytes.c as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_76 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.c as i32
                    ^ temp_76 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_76 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_76 as i32 & 0xff) as u8;
        }
        138 => {
            let mut temp_77: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.de.bytes.d as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_77 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.d as i32
                    ^ temp_77 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_77 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_77 as i32 & 0xff) as u8;
        }
        139 => {
            let mut temp_78: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.de.bytes.e as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_78 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.e as i32
                    ^ temp_78 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_78 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_78 as i32 & 0xff) as u8;
        }
        140 => {
            let mut temp_79: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.hl.bytes.h as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_79 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.h as i32
                    ^ temp_79 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_79 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_79 as i32 & 0xff) as u8;
        }
        141 => {
            let mut temp_80: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.hl.bytes.l as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_80 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.l as i32
                    ^ temp_80 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_80 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_80 as i32 & 0xff) as u8;
        }
        142 => {
            let hl_operand = __gb_read(gb, gb.cpu_reg.hl.reg);
            let mut temp_81: u16 = (gb.cpu_reg.a as i32
                + hl_operand as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_81 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ hl_operand as i32
                    ^ temp_81 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_81 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_81 as i32 & 0xff) as u8;
        }
        143 => {
            let mut temp_82: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.a as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_82 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.a as i32
                    ^ temp_82 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_82 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_82 as i32 & 0xff) as u8;
        }
        144 => {
            let mut temp_83: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.bc.bytes.b as i32 + 0))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_83 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.b as i32
                    ^ temp_83 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_83 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_83 as i32 & 0xff) as u8;
        }
        145 => {
            let mut temp_84: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.bc.bytes.c as i32 + 0))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_84 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.c as i32
                    ^ temp_84 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_84 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_84 as i32 & 0xff) as u8;
        }
        146 => {
            let mut temp_85: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.de.bytes.d as i32 + 0))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_85 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.d as i32
                    ^ temp_85 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_85 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_85 as i32 & 0xff) as u8;
        }
        147 => {
            let mut temp_86: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.de.bytes.e as i32 + 0))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_86 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.e as i32
                    ^ temp_86 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_86 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_86 as i32 & 0xff) as u8;
        }
        148 => {
            let mut temp_87: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.hl.bytes.h as i32 + 0))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_87 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.h as i32
                    ^ temp_87 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_87 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_87 as i32 & 0xff) as u8;
        }
        149 => {
            let mut temp_88: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.hl.bytes.l as i32 + 0))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_88 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.l as i32
                    ^ temp_88 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_88 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_88 as i32 & 0xff) as u8;
        }
        150 => {
            let hl_operand = __gb_read(gb, gb.cpu_reg.hl.reg);
            let mut temp_89: u16 = (gb.cpu_reg.a as i32
                - (hl_operand as i32 + 0))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_89 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ hl_operand as i32
                    ^ temp_89 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_89 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_89 as i32 & 0xff) as u8;
        }
        151 => {
            gb.cpu_reg.a = 0;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(1);
            gb.cpu_reg.f.f_bits.set_n(1);
        }
        152 => {
            let mut temp_90: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.bc.bytes.b as i32
                    + gb.cpu_reg.f.f_bits.c() as i32))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_90 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.b as i32
                    ^ temp_90 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_90 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_90 as i32 & 0xff) as u8;
        }
        153 => {
            let mut temp_91: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.bc.bytes.c as i32
                    + gb.cpu_reg.f.f_bits.c() as i32))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_91 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.c as i32
                    ^ temp_91 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_91 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_91 as i32 & 0xff) as u8;
        }
        154 => {
            let mut temp_92: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.de.bytes.d as i32
                    + gb.cpu_reg.f.f_bits.c() as i32))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_92 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.d as i32
                    ^ temp_92 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_92 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_92 as i32 & 0xff) as u8;
        }
        155 => {
            let mut temp_93: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.de.bytes.e as i32
                    + gb.cpu_reg.f.f_bits.c() as i32))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_93 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.e as i32
                    ^ temp_93 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_93 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_93 as i32 & 0xff) as u8;
        }
        156 => {
            let mut temp_94: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.hl.bytes.h as i32
                    + gb.cpu_reg.f.f_bits.c() as i32))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_94 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.h as i32
                    ^ temp_94 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_94 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_94 as i32 & 0xff) as u8;
        }
        157 => {
            let mut temp_95: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.hl.bytes.l as i32
                    + gb.cpu_reg.f.f_bits.c() as i32))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_95 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.l as i32
                    ^ temp_95 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_95 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_95 as i32 & 0xff) as u8;
        }
        158 => {
            let hl_operand = __gb_read(gb, gb.cpu_reg.hl.reg);
            let mut temp_96: u16 = (gb.cpu_reg.a as i32
                - (hl_operand as i32
                    + gb.cpu_reg.f.f_bits.c() as i32))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_96 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ hl_operand as i32
                    ^ temp_96 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_96 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_96 as i32 & 0xff) as u8;
        }
        159 => {
            gb.cpu_reg.a = (if gb.cpu_reg.f.f_bits.c() != 0 {
                0xff
            } else {
                0
            }) as u8;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.f.f_bits.c() == 0) as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            (*gb)
                .cpu_reg
                .f
                .f_bits
                .set_h(gb.cpu_reg.f.f_bits.c() as u8);
        }
        160 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                & gb.cpu_reg.bc.bytes.b as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
        }
        161 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                & gb.cpu_reg.bc.bytes.c as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
        }
        162 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                & gb.cpu_reg.de.bytes.d as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
        }
        163 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                & gb.cpu_reg.de.bytes.e as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
        }
        164 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                & gb.cpu_reg.hl.bytes.h as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
        }
        165 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                & gb.cpu_reg.hl.bytes.l as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
        }
        166 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                & __gb_read(gb, gb.cpu_reg.hl.reg) as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
        }
        167 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                & gb.cpu_reg.a as i32) as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
        }
        168 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ gb.cpu_reg.bc.bytes.b as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        169 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ gb.cpu_reg.bc.bytes.c as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        170 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ gb.cpu_reg.de.bytes.d as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        171 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ gb.cpu_reg.de.bytes.e as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        172 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ gb.cpu_reg.hl.bytes.h as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        173 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ gb.cpu_reg.hl.bytes.l as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        174 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ __gb_read(gb, gb.cpu_reg.hl.reg) as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        175 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ gb.cpu_reg.a as i32) as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        176 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | gb.cpu_reg.bc.bytes.b as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        177 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | gb.cpu_reg.bc.bytes.c as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        178 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | gb.cpu_reg.de.bytes.d as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        179 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | gb.cpu_reg.de.bytes.e as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        180 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | gb.cpu_reg.hl.bytes.h as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        181 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | gb.cpu_reg.hl.bytes.l as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        182 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | __gb_read(gb, gb.cpu_reg.hl.reg) as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        183 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | gb.cpu_reg.a as i32) as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        184 => {
            let mut temp_97: u16 = (gb.cpu_reg.a as i32
                - gb.cpu_reg.bc.bytes.b as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_97 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.b as i32
                    ^ temp_97 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_97 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
        }
        185 => {
            let mut temp_98: u16 = (gb.cpu_reg.a as i32
                - gb.cpu_reg.bc.bytes.c as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_98 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.c as i32
                    ^ temp_98 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_98 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
        }
        186 => {
            let mut temp_99: u16 = (gb.cpu_reg.a as i32
                - gb.cpu_reg.de.bytes.d as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_99 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.d as i32
                    ^ temp_99 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_99 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
        }
        187 => {
            let mut temp_100: u16 = (gb.cpu_reg.a as i32
                - gb.cpu_reg.de.bytes.e as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_100 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.e as i32
                    ^ temp_100 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_100 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
        }
        188 => {
            let mut temp_101: u16 = (gb.cpu_reg.a as i32
                - gb.cpu_reg.hl.bytes.h as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_101 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.h as i32
                    ^ temp_101 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_101 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
        }
        189 => {
            let mut temp_102: u16 = (gb.cpu_reg.a as i32
                - gb.cpu_reg.hl.bytes.l as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_102 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.l as i32
                    ^ temp_102 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_102 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
        }
        190 => {
            let hl_operand = __gb_read(gb, gb.cpu_reg.hl.reg);
            let mut temp_103: u16 = (gb.cpu_reg.a as i32
                - hl_operand as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_103 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ hl_operand as i32
                    ^ temp_103 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_103 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
        }
        191 => {
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(1);
            gb.cpu_reg.f.f_bits.set_n(1);
        }
        192 => {
            if gb.cpu_reg.f.f_bits.z() == 0 {
                gb.cpu_reg.pc.bytes.c = __gb_read(gb, gb.cpu_reg.sp.reg);
                gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
                gb.cpu_reg.pc.bytes.p = __gb_read(gb, gb.cpu_reg.sp.reg);
                gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
                inst_cycles = inst_cycles.wrapping_add(12);
            }
        }
        193 => {
            gb.cpu_reg.bc.bytes.c = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            gb.cpu_reg.bc.bytes.b = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
        }
        194 => {
            if gb.cpu_reg.f.f_bits.z() == 0 {
                let mut c_9: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                let mut p_9: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                gb.cpu_reg.pc.bytes.c = c_9;
                gb.cpu_reg.pc.bytes.p = p_9;
                inst_cycles = inst_cycles.wrapping_add(4);
            } else {
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + 2) as u16;
            }
        }
        195 => {
            let mut c_10: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut p_10: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.pc.bytes.c = c_10;
            gb.cpu_reg.pc.bytes.p = p_10;
        }
        196 => {
            if gb.cpu_reg.f.f_bits.z() == 0 {
                let mut c_11: u8 = 0;
                let mut p_11: u8 = 0;
                c_11 = __gb_read(gb, gb.cpu_reg.pc.reg);
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                p_11 = __gb_read(gb, gb.cpu_reg.pc.reg);
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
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
                gb.cpu_reg.pc.bytes.c = c_11;
                gb.cpu_reg.pc.bytes.p = p_11;
                inst_cycles = inst_cycles.wrapping_add(12);
            } else {
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + 2) as u16;
            }
        }
        197 => {
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                gb.cpu_reg.sp.reg as u32,
                gb.cpu_reg.bc.bytes.b,
            );
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                gb.cpu_reg.sp.reg as u32,
                gb.cpu_reg.bc.bytes.c,
            );
        }
        198 => {
            let mut val_5: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut temp_104: u16 = (gb.cpu_reg.a as i32
                + val_5 as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_104 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ val_5 as i32
                    ^ temp_104 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_104 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_104 as i32 & 0xff) as u8;
        }
        199 => {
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
            gb.cpu_reg.pc.reg = 0;
        }
        200 => {
            if gb.cpu_reg.f.f_bits.z() != 0 {
                gb.cpu_reg.pc.bytes.c = __gb_read(gb, gb.cpu_reg.sp.reg);
                gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
                gb.cpu_reg.pc.bytes.p = __gb_read(gb, gb.cpu_reg.sp.reg);
                gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
                inst_cycles = inst_cycles.wrapping_add(12);
            }
        }
        201 => {
            gb.cpu_reg.pc.bytes.c = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            gb.cpu_reg.pc.bytes.p = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
        }
        202 => {
            if gb.cpu_reg.f.f_bits.z() != 0 {
                let mut c_12: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                let mut p_12: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                gb.cpu_reg.pc.bytes.c = c_12;
                gb.cpu_reg.pc.bytes.p = p_12;
                inst_cycles = inst_cycles.wrapping_add(4);
            } else {
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + 2) as u16;
            }
        }
        203 => {
            inst_cycles = __gb_execute_cb(gb) as u32;
        }
        204 => {
            if gb.cpu_reg.f.f_bits.z() != 0 {
                let mut c_13: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                let mut p_13: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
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
                gb.cpu_reg.pc.bytes.c = c_13;
                gb.cpu_reg.pc.bytes.p = p_13;
                inst_cycles = inst_cycles.wrapping_add(12);
            } else {
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + 2) as u16;
            }
        }
        205 => {
            let mut c_14: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut p_14: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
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
            gb.cpu_reg.pc.bytes.c = c_14;
            gb.cpu_reg.pc.bytes.p = p_14;
        }
        206 => {
            let mut val_6: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut temp_105: u16 = (gb.cpu_reg.a as i32
                + val_6 as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_105 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ val_6 as i32
                    ^ temp_105 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_105 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_105 as i32 & 0xff) as u8;
        }
        207 => {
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
            gb.cpu_reg.pc.reg = 0x8;
        }
        208 => {
            if gb.cpu_reg.f.f_bits.c() == 0 {
                gb.cpu_reg.pc.bytes.c = __gb_read(gb, gb.cpu_reg.sp.reg);
                gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
                gb.cpu_reg.pc.bytes.p = __gb_read(gb, gb.cpu_reg.sp.reg);
                gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
                inst_cycles = inst_cycles.wrapping_add(12);
            }
        }
        209 => {
            gb.cpu_reg.de.bytes.e = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            gb.cpu_reg.de.bytes.d = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
        }
        210 => {
            if gb.cpu_reg.f.f_bits.c() == 0 {
                let mut c_15: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                let mut p_15: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                gb.cpu_reg.pc.bytes.c = c_15;
                gb.cpu_reg.pc.bytes.p = p_15;
                inst_cycles = inst_cycles.wrapping_add(4);
            } else {
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + 2) as u16;
            }
        }
        212 => {
            if gb.cpu_reg.f.f_bits.c() == 0 {
                let mut c_16: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                let mut p_16: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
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
                gb.cpu_reg.pc.bytes.c = c_16;
                gb.cpu_reg.pc.bytes.p = p_16;
                inst_cycles = inst_cycles.wrapping_add(12);
            } else {
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + 2) as u16;
            }
        }
        213 => {
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                gb.cpu_reg.sp.reg as u32,
                gb.cpu_reg.de.bytes.d,
            );
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                gb.cpu_reg.sp.reg as u32,
                gb.cpu_reg.de.bytes.e,
            );
        }
        214 => {
            let mut val_7: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut temp_106: u16 =
                (gb.cpu_reg.a as i32 - val_7 as i32) as u16;
            gb.cpu_reg.f.f_bits.set_z(
                (temp_106 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_h(
                (if (gb.cpu_reg.a as i32
                    ^ val_7 as i32
                    ^ temp_106 as i32)
                    & 0x10
                    != 0
                {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_106 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.a =
                (temp_106 as i32 & 0xff) as u8;
        }
        215 => {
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
            gb.cpu_reg.pc.reg = 0x10;
        }
        216 => {
            if gb.cpu_reg.f.f_bits.c() != 0 {
                gb.cpu_reg.pc.bytes.c = __gb_read(gb, gb.cpu_reg.sp.reg);
                gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
                gb.cpu_reg.pc.bytes.p = __gb_read(gb, gb.cpu_reg.sp.reg);
                gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
                inst_cycles = inst_cycles.wrapping_add(12);
            }
        }
        217 => {
            gb.cpu_reg.pc.bytes.c = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            gb.cpu_reg.pc.bytes.p = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            gb.flags.gb_ime = (true_0 != 0) as bool;
            gb.counter.ime_enable_delay = 0;
        }
        218 => {
            if gb.cpu_reg.f.f_bits.c() != 0 {
                let mut c_17: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                let mut p_17: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                gb.cpu_reg.pc.bytes.c = c_17;
                gb.cpu_reg.pc.bytes.p = p_17;
                inst_cycles = inst_cycles.wrapping_add(4);
            } else {
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + 2) as u16;
            }
        }
        220 => {
            if gb.cpu_reg.f.f_bits.c() != 0 {
                let mut c_18: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
                let mut p_18: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
                gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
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
                gb.cpu_reg.pc.bytes.c = c_18;
                gb.cpu_reg.pc.bytes.p = p_18;
                inst_cycles = inst_cycles.wrapping_add(12);
            } else {
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + 2) as u16;
            }
        }
        222 => {
            let mut val_8: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut temp_107: u16 = (gb.cpu_reg.a as i32
                - (val_8 as i32 + gb.cpu_reg.f.f_bits.c() as i32))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_107 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ val_8 as i32
                    ^ temp_107 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_107 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_107 as i32 & 0xff) as u8;
        }
        223 => {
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
            gb.cpu_reg.pc.reg = 0x18;
        }
        224 => {
            let v1 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            __gb_write(
                gb,
                (0xff00 | v1 as i32)
                    as u32,
                gb.cpu_reg.a,
            );
        }
        225 => {
            gb.cpu_reg.hl.bytes.l = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            gb.cpu_reg.hl.bytes.h = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
        }
        226 => {
            __gb_write(
                gb,
                (0xff00 | gb.cpu_reg.bc.bytes.c as i32)
                    as u32,
                gb.cpu_reg.a,
            );
        }
        229 => {
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                gb.cpu_reg.sp.reg as u32,
                gb.cpu_reg.hl.bytes.h,
            );
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                gb.cpu_reg.sp.reg as u32,
                gb.cpu_reg.hl.bytes.l,
            );
        }
        230 => {
            let mut temp_108: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.a =
                (gb.cpu_reg.a as i32 & temp_108 as i32) as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
        }
        231 => {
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
            gb.cpu_reg.pc.reg = 0x20;
        }
        232 => {
            let mut offset_1: i8 = __gb_read(gb, gb.cpu_reg.pc.reg) as i8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_h(
                (if (gb.cpu_reg.sp.reg as i32 & 0xf)
                    + (offset_1 as i32 & 0xf)
                    > 0xf
                {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_c(
                ((gb.cpu_reg.sp.reg as i32 & 0xff)
                    + (offset_1 as i32 & 0xff)
                    > 0xff) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.sp.reg = (gb.cpu_reg.sp.reg as i32
                + offset_1 as i32) as u16;
        }
        233 => {
            gb.cpu_reg.pc.reg = gb.cpu_reg.hl.reg;
        }
        234 => {
            let mut l_3: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut h_3: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut addr_2: u16 = (l_3 as i32
                | (h_3 as i32) << 8)
                as u16;
            __gb_write(gb, addr_2 as u32, gb.cpu_reg.a);
        }
        238 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ __gb_read(gb, gb.cpu_reg.pc.reg) as i32)
                as u8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        239 => {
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
            gb.cpu_reg.pc.reg = 0x28;
        }
        240 => {
            let v2 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.a = __gb_read(
                gb,
                (0xff00 | v2 as i32)
                    as u16,
            );
        }
        241 => {
            let mut temp_8_1: u8 = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_8_1 as i32 >> 7
                    & 1) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(
                (temp_8_1 as i32 >> 6
                    & 1) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                (temp_8_1 as i32 >> 5
                    & 1) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_c(
                (temp_8_1 as i32 >> 4
                    & 1) as u8 as u8,
            );
            gb.cpu_reg.a = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
        }
        242 => {
            gb.cpu_reg.a = __gb_read(
                gb,
                (0xff00 | gb.cpu_reg.bc.bytes.c as i32)
                    as u16,
            );
        }
        243 => {
            gb.flags.gb_ime = (false_0 != 0) as bool;
            gb.counter.ime_enable_delay = 0;
        }
        245 => {
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(gb, gb.cpu_reg.sp.reg as u32, gb.cpu_reg.a);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                gb.cpu_reg.sp.reg as u32,
                ((gb.cpu_reg.f.f_bits.z() as i32) << 7
                    | (gb.cpu_reg.f.f_bits.n() as i32) << 6
                    | (gb.cpu_reg.f.f_bits.h() as i32) << 5
                    | (gb.cpu_reg.f.f_bits.c() as i32) << 4)
                    as u8,
            );
        }
        246 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | __gb_read(gb, gb.cpu_reg.pc.reg) as i32)
                as u8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        247 => {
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
            gb.cpu_reg.pc.reg = 0x30;
        }
        248 => {
            let mut offset_2: i8 = __gb_read(gb, gb.cpu_reg.pc.reg) as i8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.hl.reg = (gb.cpu_reg.sp.reg as i32
                + offset_2 as i32) as u16;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_h(
                (if (gb.cpu_reg.sp.reg as i32 & 0xf)
                    + (offset_2 as i32 & 0xf)
                    > 0xf
                {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_c(
                (if (gb.cpu_reg.sp.reg as i32 & 0xff)
                    + (offset_2 as i32 & 0xff)
                    > 0xff
                {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
        }
        249 => {
            gb.cpu_reg.sp.reg = gb.cpu_reg.hl.reg;
        }
        250 => {
            let mut l_4: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut h_4: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut addr_3: u16 = (l_4 as i32
                | (h_4 as i32) << 8)
                as u16;
            gb.cpu_reg.a = __gb_read(gb, addr_3);
        }
        251 => {
            gb.counter.ime_enable_delay = 2;
        }
        254 => {
            let mut val_9: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut temp_109: u16 =
                (gb.cpu_reg.a as i32 - val_9 as i32) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_109 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ val_9 as i32
                    ^ temp_109 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_109 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
        }
        255 => {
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
            gb.cpu_reg.pc.reg = 0x38;
        }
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
    loop {
        __gb_tick_timer(gb, inst_cycles);
        __gb_tick_oam_dma(gb, inst_cycles);
        if gb.mbc == Mbc::Mbc3
            && gb.rtc_real.reg.high as i32 & 0x40
                == 0
        {
            gb.counter.rtc_count = (gb.counter.rtc_count as u32)
                .wrapping_add(inst_cycles as u32)
                as u32 as u32;
            while gb.counter.rtc_count >= 4194304
            {
                gb.counter.rtc_count = gb.counter.rtc_count.wrapping_sub(RTC_CYCLES);
                if (gb.rtc_real.reg.sec as i32 == 63)
                    as i32 as i32
                    != 0
                {
                    gb.rtc_real.reg.sec = 0;
                } else {
                    gb.rtc_real.reg.sec = gb.rtc_real.reg.sec.wrapping_add(1);
                    if gb.rtc_real.reg.sec as i32 != 60 {
                        continue;
                    }
                    gb.rtc_real.reg.sec = 0;
                    if gb.rtc_real.reg.min as i32 == 63 {
                        gb.rtc_real.reg.min = 0;
                    } else {
                        gb.rtc_real.reg.min = gb.rtc_real.reg.min.wrapping_add(1);
                        if gb.rtc_real.reg.min as i32 != 60
                        {
                            continue;
                        }
                        gb.rtc_real.reg.min = 0;
                        if gb.rtc_real.reg.hour as i32 == 31
                        {
                            gb.rtc_real.reg.hour = 0;
                        } else {
                            gb.rtc_real.reg.hour = gb.rtc_real.reg.hour.wrapping_add(1);
                            if gb.rtc_real.reg.hour as i32
                                != 24
                            {
                                continue;
                            }
                            gb.rtc_real.reg.hour = 0;
                            gb.rtc_real.reg.yday = gb.rtc_real.reg.yday.wrapping_add(1);
                            if gb.rtc_real.reg.yday as i32
                                != 0
                            {
                                continue;
                            }
                            if gb.rtc_real.reg.high as i32
                                & 1
                                != 0
                            {
                                gb.rtc_real.reg.high = (gb.rtc_real.reg.high
                                    as i32
                                    | 0x80)
                                    as u8;
                            }
                            gb.rtc_real.reg.high = (gb.rtc_real.reg.high
                                as i32
                                ^ 1)
                                as u8;
                        }
                    }
                }
            }
        }
        if gb.sc() & SERIAL_SC_TX_START != 0 {
            let mut serial_cycles_2: u32 = SERIAL_CYCLES_1KB as u32;
            if gb.counter.serial_count == 0 && gb.gb_serial_tx.is_some() {
                gb.gb_serial_tx.expect("non-null function pointer")(
                    gb,
                    gb.sb(),
                );
            }
            if gb.sc() & 0x3 != 0
            {
                serial_cycles_2 = SERIAL_CYCLES_32KB as u32;
            }
            gb.counter.serial_count = gb.counter.serial_count.wrapping_add(inst_cycles);
            if gb.counter.serial_count >= serial_cycles_2 as u32 {
                let mut rx_0: u8 = 0;
                if gb.gb_serial_rx.is_some()
                    && gb.gb_serial_rx.expect("non-null function pointer")(gb, &mut rx_0)
                        as u32
                        == GB_SERIAL_RX_SUCCESS as i32 as u32
                {
                    gb.set_sb(rx_0);
                    gb.set_sc((gb.sc()
                            & 0x1));
                    gb.set_interrupt_flag((gb.interrupt_flag() | Interrupt::Serial.mask()));
                } else if gb.sc() & SERIAL_SC_CLOCK_SRC
                    != 0
                {
                    gb.set_sb(0xff);
                    gb.set_sc((gb.sc()
                            & 0x1));
                    gb.set_interrupt_flag((gb.interrupt_flag() | Interrupt::Serial.mask()));
                }
                gb.counter.serial_count = 0;
            }
        }

        if gb.lcdc() & LCDC_ENABLE == 0 {
            gb.counter.lcd_off_count = (gb.counter.lcd_off_count as u32)
                .wrapping_add(inst_cycles as u32)
                as u32 as u32;
            if gb.counter.lcd_off_count >= LCD_FRAME_CYCLES as u32 {
                gb.counter.lcd_off_count = (*gb)
                    .counter
                    .lcd_off_count
                    .wrapping_sub(LCD_FRAME_CYCLES as u32);
                gb.flags.gb_frame = (true_0 != 0) as bool;
            }
        } else {
            if inst_cycles > 1 {
                gb.counter.lcd_count = (*gb)
                    .counter
                    .lcd_count
                    .wrapping_add(inst_cycles >> gb.cgb.doubleSpeed as i32);
            } else {
                gb.counter.lcd_count = gb.counter.lcd_count.wrapping_add(inst_cycles);
            }
            if gb.counter.lcd_count >= LCD_LINE_CYCLES as u32 {
                gb.counter.lcd_count = (*gb)
                    .counter
                    .lcd_count
                    .wrapping_sub(LCD_LINE_CYCLES as u32);
                gb.set_ly((gb.ly() + 1));
                if gb.ly() == LCD_VERT_LINES {
                    gb.set_ly(0);
                }
                if gb.ly()
                    == gb.lyc()
                {
                    gb.set_stat((gb.stat() | STAT_LYC_COINC));
                    if gb.stat() & STAT_LYC_INTR != 0 {
                        gb.set_interrupt_flag((gb.interrupt_flag() | Interrupt::LcdStat.mask()));
                    }
                } else {
                    gb.set_stat((gb.stat()
                            & 0xfb));
                }
                if gb.ly() == LCD_HEIGHT {
                    gb.set_stat((gb.stat() & !STAT_MODE
                            | IO_STAT_MODE_VBLANK));
                    gb.flags.gb_frame = (true_0 != 0) as bool;
                    gb.set_interrupt_flag((gb.interrupt_flag() | Interrupt::VBlank.mask()));
                    gb.flags.lcd_blank = (false_0 != 0) as bool;
                    if gb.stat() & STAT_MODE_1_INTR != 0
                    {
                        gb.set_interrupt_flag((gb.interrupt_flag() | Interrupt::LcdStat.mask()));
                    }
                    if gb.direct.frame_skip() {
                        (*gb)
                            .display
                            .set_frame_skip_count(!gb.display.frame_skip_count() as bool);
                    }
                    if gb.direct.interlace()
                        && (!gb.direct.frame_skip()
                            || gb.display.frame_skip_count())
                    {
                        (*gb)
                            .display
                            .set_interlace_count(!gb.display.interlace_count() as bool);
                    }
                    if gb.flags.gb_halt
                        && gb.interrupt_enable() == 0
                    {
                        break;
                    }
                } else if (gb.ly()) < LCD_HEIGHT {
                    if gb.ly()
                        == 0
                    {
                        gb.display.WY = gb.wy();
                        gb.display.window_clear = 0;
                    }
                    gb.set_stat((gb.stat() & !STAT_MODE
                            | IO_STAT_MODE_OAM_SCAN));
                    gb.counter.lcd_count = 0;
                    if gb.cgb.cgbMode != 0
                        && gb.cgb.dmaActive == 0
                        && gb.cgb.dmaMode != 0
                    {
                        let mut i_0: u8 = 0;
                        while (i_0 as i32) < 0x10 {
                            let mut val_10: u32 = __gb_read32(
                                gb,
                                ((gb.cgb.dmaSource as i32
                                    & 0xfff0)
                                    + i_0 as i32)
                                    as u16,
                            );
                            __gb_write32(
                                gb,
                                ((gb.cgb.dmaDest as i32
                                    & 0x1ff0
                                    | 0x8000)
                                    + i_0 as i32)
                                    as u16,
                                val_10,
                            );
                            i_0 = (i_0 as i32 + 4) as u8;
                        }
                        gb.cgb.dmaSource = (gb.cgb.dmaSource as i32
                            + 0x10)
                            as u16;
                        gb.cgb.dmaDest = (gb.cgb.dmaDest as i32
                            + 0x10)
                            as u16;
                        gb.cgb.dmaSize = gb.cgb.dmaSize.wrapping_sub(1);
                        if gb.cgb.dmaSize == 0 {
                            gb.cgb.dmaActive = 1;
                        }
                    }
                    if gb.stat() & STAT_MODE_2_INTR != 0
                    {
                        gb.set_interrupt_flag((gb.interrupt_flag() | Interrupt::LcdStat.mask()));
                    }
                    inst_cycles = LCD_MODE2_OAM_SCAN_DURATION as u32;
                }
            } else if gb.stat() & STAT_MODE
                == IO_STAT_MODE_LCD_DRAW
                && gb.counter.lcd_count >= LCD_MODE3_LCD_DRAW_END as u32
            {
                gb.set_stat((gb.stat() & !STAT_MODE
                        | IO_STAT_MODE_HBLANK));
                if gb.stat() & STAT_MODE_0_INTR != 0 {
                    gb.set_interrupt_flag(gb.interrupt_flag() | Interrupt::LcdStat.mask());
                }
                if gb.counter.lcd_count < LCD_MODE0_HBLANK_MAX_DRUATION as u32 {
                    inst_cycles = (LCD_MODE0_HBLANK_MAX_DRUATION as u32)
                        .wrapping_sub(gb.counter.lcd_count);
                }
            } else if gb.stat() & STAT_MODE
                == IO_STAT_MODE_OAM_SCAN
                && gb.counter.lcd_count >= LCD_MODE2_OAM_SCAN_END as u32
            {
                gb.set_stat((gb.stat() & !STAT_MODE
                        | IO_STAT_MODE_LCD_DRAW));
                if !gb.flags.lcd_blank {
                    __gb_draw_line(gb);
                }
                if gb.counter.lcd_count < LCD_MODE3_LCD_DRAW_MIN_DURATION as u32 {
                    inst_cycles = (LCD_MODE3_LCD_DRAW_MIN_DURATION as u32)
                        .wrapping_sub(gb.counter.lcd_count);
                }
            }
        }
        if !(gb.flags.gb_halt
            && gb.interrupt_flag()
                & gb.interrupt_enable()
                == 0)
        {
            break;
        }
    }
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
    inst_cycles = OP_CYCLES[opcode as usize] as u32 + interrupt_cycles;
    match opcode as i32 {
        1 => {
            gb.cpu_reg.bc.bytes.c = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.bc.bytes.b = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
        }
        2 => {
            __gb_write(gb, gb.cpu_reg.bc.reg as u32, gb.cpu_reg.a);
        }
        3 => {
            gb.cpu_reg.bc.reg = gb.cpu_reg.bc.reg.wrapping_add(1);
        }
        4 => {
            gb.cpu_reg.bc.bytes.b = gb.cpu_reg.bc.bytes.b.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.bc.bytes.b as i32 & 0xf
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.bc.bytes.b == 0)
                    as i32 as u8 as u8,
            );
        }
        5 => {
            gb.cpu_reg.bc.bytes.b = gb.cpu_reg.bc.bytes.b.wrapping_sub(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.bc.bytes.b as i32 & 0xf
                    == 0xf) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.bc.bytes.b == 0)
                    as i32 as u8 as u8,
            );
        }
        6 => {
            gb.cpu_reg.bc.bytes.b = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
        }
        7 => {
            gb.cpu_reg.a = ((gb.cpu_reg.a as i32) << 1
                | gb.cpu_reg.a as i32 >> 7)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_c(
                (gb.cpu_reg.a as i32 & 0x1) as u8
                    as u8,
            );
        }
        8 => {
            let mut l: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut h: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut temp: u16 = (l as i32
                | (h as i32) << 8)
                as u16;
            __gb_write(gb, temp as u32, gb.cpu_reg.sp.bytes.p);
            temp = temp.wrapping_add(1);
            __gb_write(gb, temp as u32, gb.cpu_reg.sp.bytes.s);
        }
        9 => {
            let mut temp_0: u32 = (gb.cpu_reg.hl.reg as i32
                + gb.cpu_reg.bc.reg as i32)
                as u32;
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_h(
                (if (temp_0
                    ^ gb.cpu_reg.hl.reg as u32
                    ^ gb.cpu_reg.bc.reg as u32)
                    & 0x1000
                    != 0
                {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_0 & 0xffff0000 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.hl.reg = (temp_0 & 0xffff) as u16;
        }
        10 => {
            gb.cpu_reg.a = __gb_read(gb, gb.cpu_reg.bc.reg);
        }
        11 => {
            gb.cpu_reg.bc.reg = gb.cpu_reg.bc.reg.wrapping_sub(1);
        }
        12 => {
            gb.cpu_reg.bc.bytes.c = gb.cpu_reg.bc.bytes.c.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.bc.bytes.c as i32 & 0xf
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.bc.bytes.c == 0)
                    as i32 as u8 as u8,
            );
        }
        13 => {
            gb.cpu_reg.bc.bytes.c = gb.cpu_reg.bc.bytes.c.wrapping_sub(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.bc.bytes.c as i32 & 0xf
                    == 0xf) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.bc.bytes.c == 0)
                    as i32 as u8 as u8,
            );
        }
        14 => {
            gb.cpu_reg.bc.bytes.c = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
        }
        15 => {
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_c(
                (gb.cpu_reg.a as i32 & 0x1) as u8
                    as u8,
            );
            gb.cpu_reg.a = (gb.cpu_reg.a as i32 >> 1
                | (gb.cpu_reg.a as i32) << 7)
                as u8;
        }
        16 => {
            // The CPU requests STOP; the device boundary resolves joypad,
            // KEY1 and interrupt-dependent padding/clock behavior.
            gb.counter.stop_requested = true;
        }
        17 => {
            gb.cpu_reg.de.bytes.e = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.de.bytes.d = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
        }
        18 => {
            __gb_write(gb, gb.cpu_reg.de.reg as u32, gb.cpu_reg.a);
        }
        19 => {
            gb.cpu_reg.de.reg = gb.cpu_reg.de.reg.wrapping_add(1);
        }
        20 => {
            gb.cpu_reg.de.bytes.d = gb.cpu_reg.de.bytes.d.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.de.bytes.d as i32 & 0xf
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.de.bytes.d == 0)
                    as i32 as u8 as u8,
            );
        }
        21 => {
            gb.cpu_reg.de.bytes.d = gb.cpu_reg.de.bytes.d.wrapping_sub(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.de.bytes.d as i32 & 0xf
                    == 0xf) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.de.bytes.d == 0)
                    as i32 as u8 as u8,
            );
        }
        22 => {
            gb.cpu_reg.de.bytes.d = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
        }
        23 => {
            let mut temp_1: u8 = gb.cpu_reg.a;
            gb.cpu_reg.a = ((gb.cpu_reg.a as i32) << 1
                | gb.cpu_reg.f.f_bits.c() as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_c(
                (temp_1 as i32 >> 7
                    & 0x1) as u8 as u8,
            );
        }
        24 => {
            let mut temp_2: i8 = __gb_read(gb, gb.cpu_reg.pc.reg) as i8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                + temp_2 as i32) as u16;
        }
        25 => {
            let mut temp_3: u32 = (gb.cpu_reg.hl.reg as i32
                + gb.cpu_reg.de.reg as i32)
                as u32;
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_h(
                (if (temp_3
                    ^ gb.cpu_reg.hl.reg as u32
                    ^ gb.cpu_reg.de.reg as u32)
                    & 0x1000
                    != 0
                {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_3 & 0xffff0000 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.hl.reg = (temp_3 & 0xffff) as u16;
        }
        26 => {
            gb.cpu_reg.a = __gb_read(gb, gb.cpu_reg.de.reg);
        }
        27 => {
            gb.cpu_reg.de.reg = gb.cpu_reg.de.reg.wrapping_sub(1);
        }
        28 => {
            gb.cpu_reg.de.bytes.e = gb.cpu_reg.de.bytes.e.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.de.bytes.e as i32 & 0xf
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.de.bytes.e == 0)
                    as i32 as u8 as u8,
            );
        }
        29 => {
            gb.cpu_reg.de.bytes.e = gb.cpu_reg.de.bytes.e.wrapping_sub(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.de.bytes.e as i32 & 0xf
                    == 0xf) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.de.bytes.e == 0)
                    as i32 as u8 as u8,
            );
        }
        30 => {
            gb.cpu_reg.de.bytes.e = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
        }
        31 => {
            let mut temp_4: u8 = gb.cpu_reg.a;
            gb.cpu_reg.a = (gb.cpu_reg.a as i32 >> 1
                | (gb.cpu_reg.f.f_bits.c() as i32) << 7)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_c(
                (temp_4 as i32 & 0x1) as u8 as u8,
            );
        }
        32 => {
            let temp_5 = __gb_read(gb, gb.cpu_reg.pc.reg) as i8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            if gb.cpu_reg.f.f_bits.z() == 0 {
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + temp_5 as i32)
                    as u16;
                inst_cycles = inst_cycles.wrapping_add(4);
            }
        }
        33 => {
            gb.cpu_reg.hl.bytes.l = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.hl.bytes.h = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
        }
        34 => {
            __gb_write(gb, gb.cpu_reg.hl.reg as u32, gb.cpu_reg.a);
            gb.cpu_reg.hl.reg = gb.cpu_reg.hl.reg.wrapping_add(1);
        }
        35 => {
            gb.cpu_reg.hl.reg = gb.cpu_reg.hl.reg.wrapping_add(1);
        }
        36 => {
            gb.cpu_reg.hl.bytes.h = gb.cpu_reg.hl.bytes.h.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.hl.bytes.h as i32 & 0xf
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.hl.bytes.h == 0)
                    as i32 as u8 as u8,
            );
        }
        37 => {
            gb.cpu_reg.hl.bytes.h = gb.cpu_reg.hl.bytes.h.wrapping_sub(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.hl.bytes.h as i32 & 0xf
                    == 0xf) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.hl.bytes.h == 0)
                    as i32 as u8 as u8,
            );
        }
        38 => {
            gb.cpu_reg.hl.bytes.h = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
        }
        39 => {
            let mut a: i16 = gb.cpu_reg.a as i16;
            if gb.cpu_reg.f.f_bits.n() != 0 {
                if gb.cpu_reg.f.f_bits.h() != 0 {
                    a = (a as i32 - 0x6
                        & 0xff) as i16;
                }
                if gb.cpu_reg.f.f_bits.c() != 0 {
                    a = (a as i32 - 0x60) as i16;
                }
            } else {
                if gb.cpu_reg.f.f_bits.h() != 0
                    || a as i32 & 0xf > 9
                {
                    a = (a as i32 + 0x6) as i16;
                }
                if gb.cpu_reg.f.f_bits.c() != 0
                    || a as i32 > 0x9f
                {
                    a = (a as i32 + 0x60) as i16;
                }
            }
            if a as i32 & 0x100 == 0x100
            {
                gb.cpu_reg.f.f_bits.set_c(1);
            }
            gb.cpu_reg.a = a as u8;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(0);
        }
        40 => {
            let temp_6 = __gb_read(gb, gb.cpu_reg.pc.reg) as i8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            if gb.cpu_reg.f.f_bits.z() != 0 {
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + temp_6 as i32)
                    as u16;
                inst_cycles = inst_cycles.wrapping_add(4);
            }
        }
        41 => {
            gb.cpu_reg.f.f_bits.set_c(
                (gb.cpu_reg.hl.reg as i32 & 0x8000
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.hl.reg = ((gb.cpu_reg.hl.reg as i32)
                << 1) as u16;
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.hl.reg as i32 & 0x1000
                    > 0) as i32 as u8
                    as u8,
            );
        }
        42 => {
            gb.cpu_reg.a = __gb_read(gb, gb.cpu_reg.hl.reg);
            gb.cpu_reg.hl.reg = gb.cpu_reg.hl.reg.wrapping_add(1);
        }
        43 => {
            gb.cpu_reg.hl.reg = gb.cpu_reg.hl.reg.wrapping_sub(1);
        }
        44 => {
            gb.cpu_reg.hl.bytes.l = gb.cpu_reg.hl.bytes.l.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.hl.bytes.l as i32 & 0xf
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.hl.bytes.l == 0)
                    as i32 as u8 as u8,
            );
        }
        45 => {
            gb.cpu_reg.hl.bytes.l = gb.cpu_reg.hl.bytes.l.wrapping_sub(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.hl.bytes.l as i32 & 0xf
                    == 0xf) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.hl.bytes.l == 0)
                    as i32 as u8 as u8,
            );
        }
        46 => {
            gb.cpu_reg.hl.bytes.l = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
        }
        47 => {
            gb.cpu_reg.a = !(gb.cpu_reg.a as i32) as u8;
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_h(1);
        }
        48 => {
            let temp_7 = __gb_read(gb, gb.cpu_reg.pc.reg) as i8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            if gb.cpu_reg.f.f_bits.c() == 0 {
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + temp_7 as i32)
                    as u16;
                inst_cycles = inst_cycles.wrapping_add(4);
            }
        }
        49 => {
            gb.cpu_reg.sp.bytes.p = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.sp.bytes.s = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
        }
        50 => {
            __gb_write(gb, gb.cpu_reg.hl.reg as u32, gb.cpu_reg.a);
            gb.cpu_reg.hl.reg = gb.cpu_reg.hl.reg.wrapping_sub(1);
        }
        51 => {
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
        }
        52 => {
            let mut temp_8: u8 = __gb_read(gb, gb.cpu_reg.hl.reg);
            temp_8 = temp_8.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_h(
                (temp_8 as i32 & 0xf
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_8 == 0) as i32
                    as u8 as u8,
            );
            __gb_write(gb, gb.cpu_reg.hl.reg as u32, temp_8);
        }
        53 => {
            let mut temp_9: u8 = __gb_read(gb, gb.cpu_reg.hl.reg);
            temp_9 = temp_9.wrapping_sub(1);
            gb.cpu_reg.f.f_bits.set_h(
                (temp_9 as i32 & 0xf
                    == 0xf) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_9 == 0) as i32
                    as u8 as u8,
            );
            __gb_write(gb, gb.cpu_reg.hl.reg as u32, temp_9);
        }
        54 => {
            let v3 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            __gb_write(
                gb,
                gb.cpu_reg.hl.reg as u32,
                v3,
            );
        }
        55 => {
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_h(0);
            gb.cpu_reg.f.f_bits.set_c(1);
        }
        56 => {
            let temp_10 = __gb_read(gb, gb.cpu_reg.pc.reg) as i8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            if gb.cpu_reg.f.f_bits.c() != 0 {
                gb.cpu_reg.pc.reg = (gb.cpu_reg.pc.reg as i32
                    + temp_10 as i32)
                    as u16;
                inst_cycles = inst_cycles.wrapping_add(4);
            }
        }
        57 => {
            let mut temp_11: u32 = (gb.cpu_reg.hl.reg as i32
                + gb.cpu_reg.sp.reg as i32)
                as u32;
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_h(
                (if (gb.cpu_reg.hl.reg as i32 & 0xfff)
                    + (gb.cpu_reg.sp.reg as i32 & 0xfff)
                    & 0x1000
                    != 0
                {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_11 & 0x10000 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.hl.reg = temp_11 as u16;
        }
        58 => {
            gb.cpu_reg.a = __gb_read(gb, gb.cpu_reg.hl.reg);
            gb.cpu_reg.hl.reg = gb.cpu_reg.hl.reg.wrapping_sub(1);
        }
        59 => {
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
        }
        60 => {
            gb.cpu_reg.a = gb.cpu_reg.a.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.a as i32 & 0xf
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        61 => {
            gb.cpu_reg.a = gb.cpu_reg.a.wrapping_sub(1);
            gb.cpu_reg.f.f_bits.set_h(
                (gb.cpu_reg.a as i32 & 0xf
                    == 0xf) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        62 => {
            gb.cpu_reg.a = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
        }
        63 => {
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_h(0);
            (*gb)
                .cpu_reg
                .f
                .f_bits
                .set_c(!(gb.cpu_reg.f.f_bits.c() as i32) as u8 as u8);
        }
        65 => {
            gb.cpu_reg.bc.bytes.b = gb.cpu_reg.bc.bytes.c;
        }
        66 => {
            gb.cpu_reg.bc.bytes.b = gb.cpu_reg.de.bytes.d;
        }
        67 => {
            gb.cpu_reg.bc.bytes.b = gb.cpu_reg.de.bytes.e;
        }
        68 => {
            gb.cpu_reg.bc.bytes.b = gb.cpu_reg.hl.bytes.h;
        }
        69 => {
            gb.cpu_reg.bc.bytes.b = gb.cpu_reg.hl.bytes.l;
        }
        70 => {
            gb.cpu_reg.bc.bytes.b = __gb_read(gb, gb.cpu_reg.hl.reg);
        }
        71 => {
            gb.cpu_reg.bc.bytes.b = gb.cpu_reg.a;
        }
        72 => {
            gb.cpu_reg.bc.bytes.c = gb.cpu_reg.bc.bytes.b;
        }
        74 => {
            gb.cpu_reg.bc.bytes.c = gb.cpu_reg.de.bytes.d;
        }
        75 => {
            gb.cpu_reg.bc.bytes.c = gb.cpu_reg.de.bytes.e;
        }
        76 => {
            gb.cpu_reg.bc.bytes.c = gb.cpu_reg.hl.bytes.h;
        }
        77 => {
            gb.cpu_reg.bc.bytes.c = gb.cpu_reg.hl.bytes.l;
        }
        78 => {
            gb.cpu_reg.bc.bytes.c = __gb_read(gb, gb.cpu_reg.hl.reg);
        }
        79 => {
            gb.cpu_reg.bc.bytes.c = gb.cpu_reg.a;
        }
        80 => {
            gb.cpu_reg.de.bytes.d = gb.cpu_reg.bc.bytes.b;
        }
        81 => {
            gb.cpu_reg.de.bytes.d = gb.cpu_reg.bc.bytes.c;
        }
        83 => {
            gb.cpu_reg.de.bytes.d = gb.cpu_reg.de.bytes.e;
        }
        84 => {
            gb.cpu_reg.de.bytes.d = gb.cpu_reg.hl.bytes.h;
        }
        85 => {
            gb.cpu_reg.de.bytes.d = gb.cpu_reg.hl.bytes.l;
        }
        86 => {
            gb.cpu_reg.de.bytes.d = __gb_read(gb, gb.cpu_reg.hl.reg);
        }
        87 => {
            gb.cpu_reg.de.bytes.d = gb.cpu_reg.a;
        }
        88 => {
            gb.cpu_reg.de.bytes.e = gb.cpu_reg.bc.bytes.b;
        }
        89 => {
            gb.cpu_reg.de.bytes.e = gb.cpu_reg.bc.bytes.c;
        }
        90 => {
            gb.cpu_reg.de.bytes.e = gb.cpu_reg.de.bytes.d;
        }
        92 => {
            gb.cpu_reg.de.bytes.e = gb.cpu_reg.hl.bytes.h;
        }
        93 => {
            gb.cpu_reg.de.bytes.e = gb.cpu_reg.hl.bytes.l;
        }
        94 => {
            gb.cpu_reg.de.bytes.e = __gb_read(gb, gb.cpu_reg.hl.reg);
        }
        95 => {
            gb.cpu_reg.de.bytes.e = gb.cpu_reg.a;
        }
        96 => {
            gb.cpu_reg.hl.bytes.h = gb.cpu_reg.bc.bytes.b;
        }
        97 => {
            gb.cpu_reg.hl.bytes.h = gb.cpu_reg.bc.bytes.c;
        }
        98 => {
            gb.cpu_reg.hl.bytes.h = gb.cpu_reg.de.bytes.d;
        }
        99 => {
            gb.cpu_reg.hl.bytes.h = gb.cpu_reg.de.bytes.e;
        }
        101 => {
            gb.cpu_reg.hl.bytes.h = gb.cpu_reg.hl.bytes.l;
        }
        102 => {
            gb.cpu_reg.hl.bytes.h = __gb_read(gb, gb.cpu_reg.hl.reg);
        }
        103 => {
            gb.cpu_reg.hl.bytes.h = gb.cpu_reg.a;
        }
        104 => {
            gb.cpu_reg.hl.bytes.l = gb.cpu_reg.bc.bytes.b;
        }
        105 => {
            gb.cpu_reg.hl.bytes.l = gb.cpu_reg.bc.bytes.c;
        }
        106 => {
            gb.cpu_reg.hl.bytes.l = gb.cpu_reg.de.bytes.d;
        }
        107 => {
            gb.cpu_reg.hl.bytes.l = gb.cpu_reg.de.bytes.e;
        }
        108 => {
            gb.cpu_reg.hl.bytes.l = gb.cpu_reg.hl.bytes.h;
        }
        110 => {
            gb.cpu_reg.hl.bytes.l = __gb_read(gb, gb.cpu_reg.hl.reg);
        }
        111 => {
            gb.cpu_reg.hl.bytes.l = gb.cpu_reg.a;
        }
        112 => {
            __gb_write(
                gb,
                gb.cpu_reg.hl.reg as u32,
                gb.cpu_reg.bc.bytes.b,
            );
        }
        113 => {
            __gb_write(
                gb,
                gb.cpu_reg.hl.reg as u32,
                gb.cpu_reg.bc.bytes.c,
            );
        }
        114 => {
            __gb_write(
                gb,
                gb.cpu_reg.hl.reg as u32,
                gb.cpu_reg.de.bytes.d,
            );
        }
        115 => {
            __gb_write(
                gb,
                gb.cpu_reg.hl.reg as u32,
                gb.cpu_reg.de.bytes.e,
            );
        }
        116 => {
            __gb_write(
                gb,
                gb.cpu_reg.hl.reg as u32,
                gb.cpu_reg.hl.bytes.h,
            );
        }
        117 => {
            __gb_write(
                gb,
                gb.cpu_reg.hl.reg as u32,
                gb.cpu_reg.hl.bytes.l,
            );
        }
        118 => {
            gb.flags.gb_halt = (true_0 != 0) as bool;
            inst_cycles = __gb_halt_cycles_until_event(gb);
        }
        119 => {
            __gb_write(gb, gb.cpu_reg.hl.reg as u32, gb.cpu_reg.a);
        }
        120 => {
            gb.cpu_reg.a = gb.cpu_reg.bc.bytes.b;
        }
        121 => {
            gb.cpu_reg.a = gb.cpu_reg.bc.bytes.c;
        }
        122 => {
            gb.cpu_reg.a = gb.cpu_reg.de.bytes.d;
        }
        123 => {
            gb.cpu_reg.a = gb.cpu_reg.de.bytes.e;
        }
        124 => {
            gb.cpu_reg.a = gb.cpu_reg.hl.bytes.h;
        }
        125 => {
            gb.cpu_reg.a = gb.cpu_reg.hl.bytes.l;
        }
        126 => {
            gb.cpu_reg.a = __gb_read(gb, gb.cpu_reg.hl.reg);
        }
        0 | 64 | 73 | 82 | 91 | 100 | 109 | 127 => {}
        128 => {
            let mut temp_12: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.bc.bytes.b as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_12 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.b as i32
                    ^ temp_12 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_12 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_12 as i32 & 0xff) as u8;
        }
        129 => {
            let mut temp_13: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.bc.bytes.c as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_13 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.c as i32
                    ^ temp_13 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_13 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_13 as i32 & 0xff) as u8;
        }
        130 => {
            let mut temp_14: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.de.bytes.d as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_14 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.d as i32
                    ^ temp_14 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_14 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_14 as i32 & 0xff) as u8;
        }
        131 => {
            let mut temp_15: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.de.bytes.e as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_15 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.e as i32
                    ^ temp_15 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_15 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_15 as i32 & 0xff) as u8;
        }
        132 => {
            let mut temp_16: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.hl.bytes.h as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_16 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.h as i32
                    ^ temp_16 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_16 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_16 as i32 & 0xff) as u8;
        }
        133 => {
            let mut temp_17: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.hl.bytes.l as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_17 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.l as i32
                    ^ temp_17 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_17 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_17 as i32 & 0xff) as u8;
        }
        134 => {
            let value_18 = __gb_read(gb, gb.cpu_reg.hl.reg);
            let mut temp_18: u16 = (gb.cpu_reg.a as i32
                + value_18 as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_18 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ value_18 as i32
                    ^ temp_18 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_18 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_18 as i32 & 0xff) as u8;
        }
        135 => {
            let mut temp_19: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.a as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_19 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.a as i32
                    ^ temp_19 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_19 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_19 as i32 & 0xff) as u8;
        }
        136 => {
            let mut temp_20: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.bc.bytes.b as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_20 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.b as i32
                    ^ temp_20 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_20 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_20 as i32 & 0xff) as u8;
        }
        137 => {
            let mut temp_21: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.bc.bytes.c as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_21 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.c as i32
                    ^ temp_21 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_21 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_21 as i32 & 0xff) as u8;
        }
        138 => {
            let mut temp_22: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.de.bytes.d as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_22 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.d as i32
                    ^ temp_22 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_22 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_22 as i32 & 0xff) as u8;
        }
        139 => {
            let mut temp_23: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.de.bytes.e as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_23 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.e as i32
                    ^ temp_23 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_23 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_23 as i32 & 0xff) as u8;
        }
        140 => {
            let mut temp_24: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.hl.bytes.h as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_24 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.h as i32
                    ^ temp_24 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_24 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_24 as i32 & 0xff) as u8;
        }
        141 => {
            let mut temp_25: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.hl.bytes.l as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_25 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.l as i32
                    ^ temp_25 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_25 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_25 as i32 & 0xff) as u8;
        }
        142 => {
            let hl_operand = __gb_read(gb, gb.cpu_reg.hl.reg);
            let mut temp_26: u16 = (gb.cpu_reg.a as i32
                + hl_operand as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_26 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ hl_operand as i32
                    ^ temp_26 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_26 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_26 as i32 & 0xff) as u8;
        }
        143 => {
            let mut temp_27: u16 = (gb.cpu_reg.a as i32
                + gb.cpu_reg.a as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_27 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.a as i32
                    ^ temp_27 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_27 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_27 as i32 & 0xff) as u8;
        }
        144 => {
            let mut temp_28: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.bc.bytes.b as i32 + 0))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_28 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.b as i32
                    ^ temp_28 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_28 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_28 as i32 & 0xff) as u8;
        }
        145 => {
            let mut temp_29: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.bc.bytes.c as i32 + 0))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_29 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.c as i32
                    ^ temp_29 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_29 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_29 as i32 & 0xff) as u8;
        }
        146 => {
            let mut temp_30: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.de.bytes.d as i32 + 0))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_30 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.d as i32
                    ^ temp_30 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_30 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_30 as i32 & 0xff) as u8;
        }
        147 => {
            let mut temp_31: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.de.bytes.e as i32 + 0))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_31 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.e as i32
                    ^ temp_31 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_31 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_31 as i32 & 0xff) as u8;
        }
        148 => {
            let mut temp_32: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.hl.bytes.h as i32 + 0))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_32 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.h as i32
                    ^ temp_32 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_32 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_32 as i32 & 0xff) as u8;
        }
        149 => {
            let mut temp_33: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.hl.bytes.l as i32 + 0))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_33 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.l as i32
                    ^ temp_33 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_33 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_33 as i32 & 0xff) as u8;
        }
        150 => {
            let hl_operand = __gb_read(gb, gb.cpu_reg.hl.reg);
            let mut temp_34: u16 = (gb.cpu_reg.a as i32
                - (hl_operand as i32 + 0))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_34 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ hl_operand as i32
                    ^ temp_34 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_34 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_34 as i32 & 0xff) as u8;
        }
        151 => {
            gb.cpu_reg.a = 0;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(1);
            gb.cpu_reg.f.f_bits.set_n(1);
        }
        152 => {
            let mut temp_35: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.bc.bytes.b as i32
                    + gb.cpu_reg.f.f_bits.c() as i32))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_35 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.b as i32
                    ^ temp_35 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_35 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_35 as i32 & 0xff) as u8;
        }
        153 => {
            let mut temp_36: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.bc.bytes.c as i32
                    + gb.cpu_reg.f.f_bits.c() as i32))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_36 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.c as i32
                    ^ temp_36 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_36 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_36 as i32 & 0xff) as u8;
        }
        154 => {
            let mut temp_37: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.de.bytes.d as i32
                    + gb.cpu_reg.f.f_bits.c() as i32))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_37 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.d as i32
                    ^ temp_37 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_37 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_37 as i32 & 0xff) as u8;
        }
        155 => {
            let mut temp_38: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.de.bytes.e as i32
                    + gb.cpu_reg.f.f_bits.c() as i32))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_38 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.e as i32
                    ^ temp_38 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_38 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_38 as i32 & 0xff) as u8;
        }
        156 => {
            let mut temp_39: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.hl.bytes.h as i32
                    + gb.cpu_reg.f.f_bits.c() as i32))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_39 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.h as i32
                    ^ temp_39 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_39 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_39 as i32 & 0xff) as u8;
        }
        157 => {
            let mut temp_40: u16 = (gb.cpu_reg.a as i32
                - (gb.cpu_reg.hl.bytes.l as i32
                    + gb.cpu_reg.f.f_bits.c() as i32))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_40 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.l as i32
                    ^ temp_40 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_40 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_40 as i32 & 0xff) as u8;
        }
        158 => {
            let hl_operand = __gb_read(gb, gb.cpu_reg.hl.reg);
            let mut temp_41: u16 = (gb.cpu_reg.a as i32
                - (hl_operand as i32
                    + gb.cpu_reg.f.f_bits.c() as i32))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_41 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ hl_operand as i32
                    ^ temp_41 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_41 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_41 as i32 & 0xff) as u8;
        }
        159 => {
            gb.cpu_reg.a = (if gb.cpu_reg.f.f_bits.c() != 0 {
                0xff
            } else {
                0
            }) as u8;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.f.f_bits.c() == 0) as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            (*gb)
                .cpu_reg
                .f
                .f_bits
                .set_h(gb.cpu_reg.f.f_bits.c() as u8);
        }
        160 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                & gb.cpu_reg.bc.bytes.b as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
        }
        161 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                & gb.cpu_reg.bc.bytes.c as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
        }
        162 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                & gb.cpu_reg.de.bytes.d as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
        }
        163 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                & gb.cpu_reg.de.bytes.e as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
        }
        164 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                & gb.cpu_reg.hl.bytes.h as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
        }
        165 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                & gb.cpu_reg.hl.bytes.l as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
        }
        166 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                & __gb_read(gb, gb.cpu_reg.hl.reg) as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
        }
        167 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                & gb.cpu_reg.a as i32) as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
        }
        168 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ gb.cpu_reg.bc.bytes.b as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        169 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ gb.cpu_reg.bc.bytes.c as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        170 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ gb.cpu_reg.de.bytes.d as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        171 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ gb.cpu_reg.de.bytes.e as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        172 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ gb.cpu_reg.hl.bytes.h as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        173 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ gb.cpu_reg.hl.bytes.l as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        174 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ __gb_read(gb, gb.cpu_reg.hl.reg) as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        175 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ gb.cpu_reg.a as i32) as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        176 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | gb.cpu_reg.bc.bytes.b as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        177 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | gb.cpu_reg.bc.bytes.c as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        178 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | gb.cpu_reg.de.bytes.d as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        179 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | gb.cpu_reg.de.bytes.e as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        180 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | gb.cpu_reg.hl.bytes.h as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        181 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | gb.cpu_reg.hl.bytes.l as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        182 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | __gb_read(gb, gb.cpu_reg.hl.reg) as i32)
                as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        183 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | gb.cpu_reg.a as i32) as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        184 => {
            let mut temp_42: u16 = (gb.cpu_reg.a as i32
                - gb.cpu_reg.bc.bytes.b as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_42 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.b as i32
                    ^ temp_42 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_42 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
        }
        185 => {
            let mut temp_43: u16 = (gb.cpu_reg.a as i32
                - gb.cpu_reg.bc.bytes.c as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_43 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.bc.bytes.c as i32
                    ^ temp_43 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_43 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
        }
        186 => {
            let mut temp_44: u16 = (gb.cpu_reg.a as i32
                - gb.cpu_reg.de.bytes.d as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_44 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.d as i32
                    ^ temp_44 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_44 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
        }
        187 => {
            let mut temp_45: u16 = (gb.cpu_reg.a as i32
                - gb.cpu_reg.de.bytes.e as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_45 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.de.bytes.e as i32
                    ^ temp_45 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_45 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
        }
        188 => {
            let mut temp_46: u16 = (gb.cpu_reg.a as i32
                - gb.cpu_reg.hl.bytes.h as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_46 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.h as i32
                    ^ temp_46 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_46 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
        }
        189 => {
            let mut temp_47: u16 = (gb.cpu_reg.a as i32
                - gb.cpu_reg.hl.bytes.l as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_47 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ gb.cpu_reg.hl.bytes.l as i32
                    ^ temp_47 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_47 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
        }
        190 => {
            let hl_operand = __gb_read(gb, gb.cpu_reg.hl.reg);
            let mut temp_48: u16 = (gb.cpu_reg.a as i32
                - hl_operand as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_48 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ hl_operand as i32
                    ^ temp_48 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_48 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
        }
        191 => {
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(1);
            gb.cpu_reg.f.f_bits.set_n(1);
        }
        192 => {
            if gb.cpu_reg.f.f_bits.z() == 0 {
                gb.cpu_reg.pc.bytes.c = __gb_read(gb, gb.cpu_reg.sp.reg);
                gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
                gb.cpu_reg.pc.bytes.p = __gb_read(gb, gb.cpu_reg.sp.reg);
                gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
                inst_cycles = inst_cycles.wrapping_add(12);
            }
        }
        193 => {
            gb.cpu_reg.bc.bytes.c = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            gb.cpu_reg.bc.bytes.b = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
        }
        194 => {
            let low_address = gb.cpu_reg.pc.reg;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let low = __gb_read(gb, low_address);
            let high_address = gb.cpu_reg.pc.reg;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let high = __gb_read(gb, high_address);
            if gb.cpu_reg.f.f_bits.z() == 0 {
                gb.cpu_reg.pc.bytes.c = low;
                gb.cpu_reg.pc.bytes.p = high;
                inst_cycles = inst_cycles.wrapping_add(4);
            }
        }
        195 => {
            let mut c_0: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut p_0: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.pc.bytes.c = c_0;
            gb.cpu_reg.pc.bytes.p = p_0;
        }
        196 => {
            let low_address = gb.cpu_reg.pc.reg;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let low = __gb_read(gb, low_address);
            let high_address = gb.cpu_reg.pc.reg;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let high = __gb_read(gb, high_address);
            if gb.cpu_reg.f.f_bits.z() == 0 {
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
                gb.cpu_reg.pc.bytes.c = low;
                gb.cpu_reg.pc.bytes.p = high;
                inst_cycles = inst_cycles.wrapping_add(12);
            }
        }
        197 => {
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                gb.cpu_reg.sp.reg as u32,
                gb.cpu_reg.bc.bytes.b,
            );
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                gb.cpu_reg.sp.reg as u32,
                gb.cpu_reg.bc.bytes.c,
            );
        }
        198 => {
            let mut val: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut temp_49: u16 = (gb.cpu_reg.a as i32
                + val as i32
                + 0) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_49 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ val as i32
                    ^ temp_49 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_49 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_49 as i32 & 0xff) as u8;
        }
        199 => {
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
            gb.cpu_reg.pc.reg = 0;
        }
        200 => {
            if gb.cpu_reg.f.f_bits.z() != 0 {
                gb.cpu_reg.pc.bytes.c = __gb_read(gb, gb.cpu_reg.sp.reg);
                gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
                gb.cpu_reg.pc.bytes.p = __gb_read(gb, gb.cpu_reg.sp.reg);
                gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
                inst_cycles = inst_cycles.wrapping_add(12);
            }
        }
        201 => {
            gb.cpu_reg.pc.bytes.c = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            gb.cpu_reg.pc.bytes.p = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
        }
        202 => {
            let low_address = gb.cpu_reg.pc.reg;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let low = __gb_read(gb, low_address);
            let high_address = gb.cpu_reg.pc.reg;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let high = __gb_read(gb, high_address);
            if gb.cpu_reg.f.f_bits.z() != 0 {
                gb.cpu_reg.pc.bytes.c = low;
                gb.cpu_reg.pc.bytes.p = high;
                inst_cycles = inst_cycles.wrapping_add(4);
            }
        }
        203 => {
            inst_cycles = __gb_execute_cb(gb) as u32;
        }
        204 => {
            let low_address = gb.cpu_reg.pc.reg;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let low = __gb_read(gb, low_address);
            let high_address = gb.cpu_reg.pc.reg;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let high = __gb_read(gb, high_address);
            if gb.cpu_reg.f.f_bits.z() != 0 {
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
                gb.cpu_reg.pc.bytes.c = low;
                gb.cpu_reg.pc.bytes.p = high;
                inst_cycles = inst_cycles.wrapping_add(12);
            }
        }
        205 => {
            let mut c_4: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut p_4: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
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
            gb.cpu_reg.pc.bytes.c = c_4;
            gb.cpu_reg.pc.bytes.p = p_4;
        }
        206 => {
            let mut val_0: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut temp_50: u16 = (gb.cpu_reg.a as i32
                + val_0 as i32
                + gb.cpu_reg.f.f_bits.c() as i32)
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_50 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ val_0 as i32
                    ^ temp_50 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(0);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_50 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_50 as i32 & 0xff) as u8;
        }
        207 => {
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
            gb.cpu_reg.pc.reg = 0x8;
        }
        208 => {
            if gb.cpu_reg.f.f_bits.c() == 0 {
                gb.cpu_reg.pc.bytes.c = __gb_read(gb, gb.cpu_reg.sp.reg);
                gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
                gb.cpu_reg.pc.bytes.p = __gb_read(gb, gb.cpu_reg.sp.reg);
                gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
                inst_cycles = inst_cycles.wrapping_add(12);
            }
        }
        209 => {
            gb.cpu_reg.de.bytes.e = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            gb.cpu_reg.de.bytes.d = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
        }
        210 => {
            let low_address = gb.cpu_reg.pc.reg;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let low = __gb_read(gb, low_address);
            let high_address = gb.cpu_reg.pc.reg;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let high = __gb_read(gb, high_address);
            if gb.cpu_reg.f.f_bits.c() == 0 {
                gb.cpu_reg.pc.bytes.c = low;
                gb.cpu_reg.pc.bytes.p = high;
                inst_cycles = inst_cycles.wrapping_add(4);
            }
        }
        212 => {
            let low_address = gb.cpu_reg.pc.reg;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let low = __gb_read(gb, low_address);
            let high_address = gb.cpu_reg.pc.reg;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let high = __gb_read(gb, high_address);
            if gb.cpu_reg.f.f_bits.c() == 0 {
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
                gb.cpu_reg.pc.bytes.c = low;
                gb.cpu_reg.pc.bytes.p = high;
                inst_cycles = inst_cycles.wrapping_add(12);
            }
        }
        213 => {
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                gb.cpu_reg.sp.reg as u32,
                gb.cpu_reg.de.bytes.d,
            );
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                gb.cpu_reg.sp.reg as u32,
                gb.cpu_reg.de.bytes.e,
            );
        }
        214 => {
            let mut val_1: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut temp_51: u16 =
                (gb.cpu_reg.a as i32 - val_1 as i32) as u16;
            gb.cpu_reg.f.f_bits.set_z(
                (temp_51 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_h(
                (if (gb.cpu_reg.a as i32
                    ^ val_1 as i32
                    ^ temp_51 as i32)
                    & 0x10
                    != 0
                {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_51 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.a =
                (temp_51 as i32 & 0xff) as u8;
        }
        215 => {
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
            gb.cpu_reg.pc.reg = 0x10;
        }
        216 => {
            if gb.cpu_reg.f.f_bits.c() != 0 {
                gb.cpu_reg.pc.bytes.c = __gb_read(gb, gb.cpu_reg.sp.reg);
                gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
                gb.cpu_reg.pc.bytes.p = __gb_read(gb, gb.cpu_reg.sp.reg);
                gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
                inst_cycles = inst_cycles.wrapping_add(12);
            }
        }
        217 => {
            gb.cpu_reg.pc.bytes.c = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            gb.cpu_reg.pc.bytes.p = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            gb.flags.gb_ime = (true_0 != 0) as bool;
            gb.counter.ime_enable_delay = 0;
        }
        218 => {
            let low_address = gb.cpu_reg.pc.reg;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let low = __gb_read(gb, low_address);
            let high_address = gb.cpu_reg.pc.reg;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let high = __gb_read(gb, high_address);
            if gb.cpu_reg.f.f_bits.c() != 0 {
                gb.cpu_reg.pc.bytes.c = low;
                gb.cpu_reg.pc.bytes.p = high;
                inst_cycles = inst_cycles.wrapping_add(4);
            }
        }
        220 => {
            let low_address = gb.cpu_reg.pc.reg;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let low = __gb_read(gb, low_address);
            let high_address = gb.cpu_reg.pc.reg;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let high = __gb_read(gb, high_address);
            if gb.cpu_reg.f.f_bits.c() != 0 {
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
                gb.cpu_reg.pc.bytes.c = low;
                gb.cpu_reg.pc.bytes.p = high;
                inst_cycles = inst_cycles.wrapping_add(12);
            }
        }
        222 => {
            let mut val_2: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut temp_52: u16 = (gb.cpu_reg.a as i32
                - (val_2 as i32 + gb.cpu_reg.f.f_bits.c() as i32))
                as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_52 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ val_2 as i32
                    ^ temp_52 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_52 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.a =
                (temp_52 as i32 & 0xff) as u8;
        }
        223 => {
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
            gb.cpu_reg.pc.reg = 0x18;
        }
        224 => {
            let addr = 0xff00 | __gb_read(gb, gb.cpu_reg.pc.reg) as u16;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            __gb_write(gb, addr as u32, gb.cpu_reg.a);
        }
        225 => {
            gb.cpu_reg.hl.bytes.l = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            gb.cpu_reg.hl.bytes.h = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
        }
        226 => {
            __gb_write(
                gb,
                (0xff00 | gb.cpu_reg.bc.bytes.c as i32)
                    as u32,
                gb.cpu_reg.a,
            );
        }
        229 => {
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                gb.cpu_reg.sp.reg as u32,
                gb.cpu_reg.hl.bytes.h,
            );
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                gb.cpu_reg.sp.reg as u32,
                gb.cpu_reg.hl.bytes.l,
            );
        }
        230 => {
            let mut temp_53: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.a =
                (gb.cpu_reg.a as i32 & temp_53 as i32) as u8;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(1);
        }
        231 => {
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
            gb.cpu_reg.pc.reg = 0x20;
        }
        232 => {
            let mut offset: i8 = __gb_read(gb, gb.cpu_reg.pc.reg) as i8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_h(
                (if (gb.cpu_reg.sp.reg as i32 & 0xf)
                    + (offset as i32 & 0xf)
                    > 0xf
                {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_c(
                ((gb.cpu_reg.sp.reg as i32 & 0xff)
                    + (offset as i32 & 0xff)
                    > 0xff) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.sp.reg = (gb.cpu_reg.sp.reg as i32
                + offset as i32) as u16;
        }
        233 => {
            gb.cpu_reg.pc.reg = gb.cpu_reg.hl.reg;
        }
        234 => {
            let mut l_0: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut h_0: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut addr: u16 = (l_0 as i32
                | (h_0 as i32) << 8)
                as u16;
            __gb_write(gb, addr as u32, gb.cpu_reg.a);
        }
        238 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                ^ __gb_read(gb, gb.cpu_reg.pc.reg) as i32)
                as u8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        239 => {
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
            gb.cpu_reg.pc.reg = 0x28;
        }
        240 => {
            let v4 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.a = __gb_read(
                gb,
                (0xff00 | v4 as i32)
                    as u16,
            );
        }
        241 => {
            let mut temp_8_0: u8 = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_8_0 as i32 >> 7
                    & 1) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(
                (temp_8_0 as i32 >> 6
                    & 1) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                (temp_8_0 as i32 >> 5
                    & 1) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_c(
                (temp_8_0 as i32 >> 4
                    & 1) as u8 as u8,
            );
            gb.cpu_reg.a = __gb_read(gb, gb.cpu_reg.sp.reg);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_add(1);
        }
        242 => {
            gb.cpu_reg.a = __gb_read(
                gb,
                (0xff00 | gb.cpu_reg.bc.bytes.c as i32)
                    as u16,
            );
        }
        243 => {
            gb.flags.gb_ime = (false_0 != 0) as bool;
            gb.counter.ime_enable_delay = 0;
        }
        245 => {
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(gb, gb.cpu_reg.sp.reg as u32, gb.cpu_reg.a);
            gb.cpu_reg.sp.reg = gb.cpu_reg.sp.reg.wrapping_sub(1);
            __gb_write(
                gb,
                gb.cpu_reg.sp.reg as u32,
                ((gb.cpu_reg.f.f_bits.z() as i32) << 7
                    | (gb.cpu_reg.f.f_bits.n() as i32) << 6
                    | (gb.cpu_reg.f.f_bits.h() as i32) << 5
                    | (gb.cpu_reg.f.f_bits.c() as i32) << 4)
                    as u8,
            );
        }
        246 => {
            gb.cpu_reg.a = (gb.cpu_reg.a as i32
                | __gb_read(gb, gb.cpu_reg.pc.reg) as i32)
                as u8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_z(
                (gb.cpu_reg.a == 0)
                    as i32 as u8 as u8,
            );
        }
        247 => {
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
            gb.cpu_reg.pc.reg = 0x30;
        }
        248 => {
            let mut offset_0: i8 = __gb_read(gb, gb.cpu_reg.pc.reg) as i8;
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            gb.cpu_reg.hl.reg = (gb.cpu_reg.sp.reg as i32
                + offset_0 as i32) as u16;
            gb.cpu_reg.f.reg = 0;
            gb.cpu_reg.f.f_bits.set_h(
                (if (gb.cpu_reg.sp.reg as i32 & 0xf)
                    + (offset_0 as i32 & 0xf)
                    > 0xf
                {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_c(
                (if (gb.cpu_reg.sp.reg as i32 & 0xff)
                    + (offset_0 as i32 & 0xff)
                    > 0xff
                {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
        }
        249 => {
            gb.cpu_reg.sp.reg = gb.cpu_reg.hl.reg;
        }
        250 => {
            let mut l_1: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut h_1: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut addr_0: u16 = (l_1 as i32
                | (h_1 as i32) << 8)
                as u16;
            gb.cpu_reg.a = __gb_read(gb, addr_0);
        }
        251 => {
            gb.counter.ime_enable_delay = 2;
        }
        254 => {
            let mut val_3: u8 = __gb_read(gb, gb.cpu_reg.pc.reg);
            gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
            let mut temp_54: u16 =
                (gb.cpu_reg.a as i32 - val_3 as i32) as u16;
            gb.cpu_reg.f.f_bits.set_c(
                (if temp_54 as i32 & 0xff00 != 0 {
                    1
                } else {
                    0
                }) as u8 as u8,
            );
            gb.cpu_reg.f.f_bits.set_h(
                ((gb.cpu_reg.a as i32
                    ^ val_3 as i32
                    ^ temp_54 as i32)
                    & 0x10
                    > 0) as i32 as u8
                    as u8,
            );
            gb.cpu_reg.f.f_bits.set_n(1);
            gb.cpu_reg.f.f_bits.set_z(
                (temp_54 as i32 & 0xff
                    == 0) as i32 as u8
                    as u8,
            );
        }
        255 => {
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
            gb.cpu_reg.pc.reg = 0x38;
        }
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
