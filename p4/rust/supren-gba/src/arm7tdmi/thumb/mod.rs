// SPDX-License-Identifier: MIT
// Copyright (c) 2019 Michel Heily
// Adapted from RustBoyAdvance-NG. See LICENSE-RustBoyAdvance.

use super::alu::*;
use super::arm::*;
use super::memory::Addr;
use crate::bits::Bits;
use crate::bits::bit_enum;

pub mod exec;

use super::cpu::ThumbHandler;
use super::memory::MemoryInterface;
use super::Arm7tdmiCore;

impl<I: MemoryInterface> Arm7tdmiCore<I> {
    /// Thumb handlers indexed by instruction bits 6..16. An indirect call
    /// through this table measured faster on the RV32 target than one large
    /// `match` with the handlers inlined (fewer register spills).
    pub(super) const THUMB_LUT: [ThumbHandler<I>; 1024] = {
        let mut table = [Self::thumb_undefined as ThumbHandler<I>; 1024];
        let mut index = 0;
        while index < table.len() {
            table[index] = Self::thumb_handler((index as u16) << 6);
            index += 1;
        }
        table
    };

    /// The handler for a Thumb instruction format, from its top ten bits.
    const fn thumb_handler(insn: u16) -> ThumbHandler<I> {
        match insn {
            _ if insn & 0xf800 == 0x1800 => Self::exec_thumb_add_sub,
            _ if insn & 0xe000 == 0x0000 => Self::exec_thumb_move_shifted_reg,
            _ if insn & 0xe000 == 0x2000 => Self::exec_thumb_data_process_imm,
            _ if insn & 0xfc00 == 0x4000 => Self::exec_thumb_alu_ops,
            _ if insn & 0xfc00 == 0x4400 => Self::exec_thumb_hi_reg_op_or_bx,
            _ if insn & 0xf800 == 0x4800 => Self::exec_thumb_ldr_pc,
            _ if insn & 0xf200 == 0x5000 => Self::exec_thumb_ldr_str_reg_offset,
            _ if insn & 0xf200 == 0x5200 => Self::exec_thumb_ldr_str_shb,
            _ if insn & 0xe000 == 0x6000 => Self::exec_thumb_ldr_str_imm_offset,
            _ if insn & 0xf000 == 0x8000 => Self::exec_thumb_ldr_str_halfword,
            _ if insn & 0xf000 == 0x9000 => Self::exec_thumb_ldr_str_sp,
            _ if insn & 0xf000 == 0xa000 => Self::exec_thumb_load_address,
            _ if insn & 0xff00 == 0xb000 => Self::exec_thumb_add_sp,
            _ if insn & 0xf600 == 0xb400 => Self::exec_thumb_push_pop,
            _ if insn & 0xf000 == 0xc000 => Self::exec_thumb_ldm_stm,
            _ if insn & 0xff00 == 0xdf00 => Self::exec_thumb_swi,
            _ if insn & 0xf000 == 0xd000 => Self::exec_thumb_branch_with_cond,
            _ if insn & 0xf800 == 0xe000 => Self::exec_thumb_branch,
            _ if insn & 0xf000 == 0xf000 => Self::exec_thumb_branch_long_with_link,
            _ => Self::thumb_undefined,
        }
    }
}

bit_enum! {
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpFormat3: 2 {
    MOV = 0,
    CMP = 1,
    ADD = 2,
    SUB = 3,
}
}

impl From<OpFormat3> for AluOpCode {
    fn from(op: OpFormat3) -> AluOpCode {
        match op {
            OpFormat3::MOV => AluOpCode::MOV,
            OpFormat3::CMP => AluOpCode::CMP,
            OpFormat3::ADD => AluOpCode::ADD,
            OpFormat3::SUB => AluOpCode::SUB,
        }
    }
}

bit_enum! {
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpFormat5: 2 {
    ADD = 0,
    CMP = 1,
    MOV = 2,
    BX = 3,
}
}

bit_enum! {
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThumbAluOps: 4 {
    AND = 0b0000,
    EOR = 0b0001,
    LSL = 0b0010,
    LSR = 0b0011,
    ASR = 0b0100,
    ADC = 0b0101,
    SBC = 0b0110,
    ROR = 0b0111,
    TST = 0b1000,
    NEG = 0b1001,
    CMP = 0b1010,
    CMN = 0b1011,
    ORR = 0b1100,
    MUL = 0b1101,
    BIC = 0b1110,
    MVN = 0b1111,
}
}

impl ThumbAluOps {
    pub fn is_setting_flags(&self) -> bool {
        use ThumbAluOps::*;
        matches!(self, TST | CMP | CMN)
    }
    pub fn is_arithmetic(&self) -> bool {
        use ThumbAluOps::*;
        matches!(self, ADC | SBC | NEG | CMP | CMN)
    }
}

impl From<OpFormat5> for AluOpCode {
    fn from(op: OpFormat5) -> AluOpCode {
        match op {
            OpFormat5::ADD => AluOpCode::ADD,
            OpFormat5::CMP => AluOpCode::CMP,
            OpFormat5::MOV => AluOpCode::MOV,
            OpFormat5::BX => panic!("this should not be called if op = BX"),
        }
    }
}

/// A trait which provides methods to extract thumb instruction fields
pub trait ThumbDecodeHelper {
    // Consts

    // Methods

    fn rs(&self) -> usize;

    fn rb(&self) -> usize;

    fn ro(&self) -> usize;

    fn rn(&self) -> usize;

    fn format1_op(&self) -> BarrelShiftOpCode;

    fn format3_op(&self) -> OpFormat3;

    fn format5_op(&self) -> OpFormat5;

    fn format4_alu_op(&self) -> ThumbAluOps;

    fn offset5(&self) -> u8;

    fn bcond_offset(&self) -> i32;

    fn offset11(&self) -> i32;

    fn word8(&self) -> u16;

    fn is_load(&self) -> bool;

    fn is_subtract(&self) -> bool;

    fn is_immediate_operand(&self) -> bool;

    fn cond(&self) -> ArmCond;

    fn flag(self, bit: usize) -> bool;

    fn register_list(&self) -> u8;

    fn sword7(&self) -> i32;
}

macro_rules! thumb_decode_helper_impl {
    ($($t:ty),*) => {$(

        impl ThumbDecodeHelper for $t {

            #[inline]
            fn rs(&self) -> usize {
                self.bit_range(3..6) as usize
            }

            #[inline]
            /// Note: not true for LdmStm
            fn rb(&self) -> usize {
                self.bit_range(3..6) as usize
            }

            #[inline]
            fn ro(&self) -> usize {
                self.bit_range(6..9) as usize
            }

            #[inline]
            fn rn(&self) -> usize {
                self.bit_range(6..9) as usize
            }

            #[inline]
            fn format1_op(&self) -> BarrelShiftOpCode {
                BarrelShiftOpCode::from_bits(self.bit_range(11..13).into())
            }

            #[inline]
            fn format3_op(&self) -> OpFormat3 {
                OpFormat3::from_bits(self.bit_range(11..13).into())
            }

            #[inline]
            fn format5_op(&self) -> OpFormat5 {
                OpFormat5::from_bits(self.bit_range(8..10).into())
            }

            #[inline]
            fn format4_alu_op(&self) -> ThumbAluOps {
                ThumbAluOps::from_bits(self.bit_range(6..10).into())
            }

            #[inline]
            fn offset5(&self) -> u8 {
                self.bit_range(6..11) as u8
            }

            #[inline]
            fn bcond_offset(&self) -> i32 {
                ((((*self & 0xff) as u32) << 24) as i32) >> 23
            }

            #[inline]
            fn offset11(&self) -> i32 {
                (*self & 0x7FF) as i32
            }

            #[inline]
            fn word8(&self) -> u16 {
                (*self & 0xff) << 2
            }

            #[inline]
            fn is_load(&self) -> bool {
                Bits::has_bit(*self, 11)
            }

            #[inline]
            fn is_subtract(&self) -> bool {
                Bits::has_bit(*self, 9)
            }

            #[inline]
            fn is_immediate_operand(&self) -> bool {
                Bits::has_bit(*self, 10)
            }

            #[inline]
            fn cond(&self) -> ArmCond {
                ArmCond::from_bits(self.bit_range(8..12).into())
            }

            #[inline]
            fn flag(self, bit: usize) -> bool {
                self.has_bit(bit)
            }

            #[inline]
            fn register_list(&self) -> u8 {
                (*self & 0xff) as u8
            }

            #[inline]
            fn sword7(&self) -> i32 {
                let imm7 = *self & 0x7f;
                if Bits::has_bit(*self, 7) {
                    -((imm7 << 2) as i32)
                } else {
                    (imm7 << 2) as i32
                }
            }
        }

    )*}
}

thumb_decode_helper_impl!(u16);
