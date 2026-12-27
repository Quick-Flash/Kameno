// SPDX-License-Identifier: MIT
// Copyright (c) 2019 Michel Heily
// Adapted from RustBoyAdvance-NG. See LICENSE-RustBoyAdvance.

use crate::bits::bit_enum;
pub mod exec;


use super::alu::*;
use super::memory::Addr;

use crate::bits::Bits;

bit_enum! {
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ArmCond: 4 {
    EQ = 0b0000,
    NE = 0b0001,
    HS = 0b0010,
    LO = 0b0011,
    MI = 0b0100,
    PL = 0b0101,
    VS = 0b0110,
    VC = 0b0111,
    HI = 0b1000,
    LS = 0b1001,
    GE = 0b1010,
    LT = 0b1011,
    GT = 0b1100,
    LE = 0b1101,
    AL = 0b1110,
    Invalid = 0b1111,
}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArmHalfwordTransferType {
    UnsignedHalfwords = 1,
    SignedByte = 2,
    SignedHalfwords = 3,
}

impl ArmHalfwordTransferType {
    /// The `SH` field of a halfword transfer. Zero encodes SWP and is
    /// decoded before this, so it never reaches here.
    pub(crate) const fn from_bits(sh: u32) -> Self {
        match sh & 3 {
            2 => Self::SignedByte,
            3 => Self::SignedHalfwords,
            _ => Self::UnsignedHalfwords,
        }
    }
}

pub trait ArmDecodeHelper {
    fn cond(&self) -> ArmCond;

    fn rm(&self) -> usize;

    fn rs(&self) -> usize;

    fn rd_lo(&self) -> usize;

    fn rd_hi(&self) -> usize;

    fn opcode(&self) -> AluOpCode;

    fn branch_offset(&self) -> i32;

    fn load_flag(&self) -> bool;

    fn set_cond_flag(&self) -> bool;

    fn write_back_flag(&self) -> bool;

    fn accumulate_flag(&self) -> bool;

    fn u_flag(&self) -> bool;

    fn halfword_data_transfer_type(&self) -> ArmHalfwordTransferType;

    fn transfer_size(&self) -> usize;

    fn psr_and_force_user_flag(&self) -> bool;

    fn spsr_flag(&self) -> bool;

    fn add_offset_flag(&self) -> bool;

    fn pre_index_flag(&self) -> bool;

    fn link_flag(&self) -> bool;

    /// gets offset used by ldr/str instructions
    fn ldr_str_offset(&self) -> BarrelShifterValue;

    fn get_bs_op(&self) -> BarrelShiftOpCode;

    fn get_shift_reg_by(&self) -> ShiftRegisterBy;

    fn ldr_str_hs_imm_offset(&self) -> BarrelShifterValue;

    fn ldr_str_hs_reg_offset(&self) -> BarrelShifterValue;

    fn operand2(&self) -> BarrelShifterValue;

    fn register_list(&self) -> u16;

    fn swi_comment(&self) -> u32;
}

macro_rules! arm_decode_helper_impl {
    ($($t:ty),*) => {$(

        impl ArmDecodeHelper for $t {
            #[inline(always)]
            fn cond(&self) -> ArmCond {
                ArmCond::from_bits(self.bit_range(28..32))
            }

            #[inline(always)]
            fn rm(&self) -> usize {
                self.bit_range(0..4) as usize
            }

            #[inline(always)]
            fn rs(&self) -> usize {
                self.bit_range(8..12) as usize
            }

            #[inline(always)]
            fn rd_lo(&self) -> usize {
                self.bit_range(12..16) as usize
            }

            #[inline(always)]
            fn rd_hi(&self) -> usize {
                self.bit_range(16..20) as usize
            }

            #[inline(always)]
            fn opcode(&self) -> AluOpCode {
                AluOpCode::from_bits(self.bit_range(21..25))
            }

            #[inline(always)]
            fn branch_offset(&self) -> i32 {
                ((self.bit_range(0..24) << 8) as i32) >> 6
            }

            #[inline(always)]
            fn load_flag(&self) -> bool {
                Bits::has_bit(*self, 20)
            }

            #[inline(always)]
            fn set_cond_flag(&self) -> bool {
                Bits::has_bit(*self, 20)
            }

            #[inline(always)]
            fn write_back_flag(&self) -> bool {
                Bits::has_bit(*self, 21)
            }

            #[inline(always)]
            fn accumulate_flag(&self) -> bool {
                Bits::has_bit(*self, 21)
            }

            #[inline(always)]
            fn u_flag(&self) -> bool {
                Bits::has_bit(*self, 22)
            }

            #[inline(always)]
            fn halfword_data_transfer_type(&self) -> ArmHalfwordTransferType {
                let bits = (*self & 0b1100000) >> 5;
                ArmHalfwordTransferType::from_bits(bits)
            }

            #[inline(always)]
            fn transfer_size(&self) -> usize {
                if Bits::has_bit(*self, 22) {
                    1
                } else {
                    4
                }
            }

            #[inline(always)]
            fn psr_and_force_user_flag(&self) -> bool {
                Bits::has_bit(*self, 22)
            }

            #[inline(always)]
            fn spsr_flag(&self) -> bool {
                Bits::has_bit(*self, 22)
            }

            #[inline(always)]
            fn add_offset_flag(&self) -> bool {
                Bits::has_bit(*self, 23)
            }

            #[inline(always)]
            fn pre_index_flag(&self) -> bool {
                Bits::has_bit(*self, 24)
            }

            #[inline(always)]
            fn link_flag(&self) -> bool {
                Bits::has_bit(*self, 24)
            }

            /// gets offset used by ldr/str instructions
            #[inline(always)]
            fn ldr_str_offset(&self) -> BarrelShifterValue {
                let ofs = self.bit_range(0..12);
                if Bits::has_bit(*self, 25) {
                    let rm = ofs & 0xf;
                    BarrelShifterValue::ShiftedRegister(ShiftedRegister {
                        reg: rm as usize,
                        shift_by: self.get_shift_reg_by(),
                        bs_op: self.get_bs_op(),
                        added: Some(self.add_offset_flag()),
                    })
                } else {
                    let ofs = if self.add_offset_flag() {
                        ofs as u32
                    } else {
                        -(ofs as i32) as u32
                    };
                    BarrelShifterValue::ImmediateValue(ofs)
                }
            }

            #[inline(always)]
            fn get_bs_op(&self) -> BarrelShiftOpCode {
                BarrelShiftOpCode::from_bits(self.bit_range(5..7))
            }

            #[inline(always)]
            fn get_shift_reg_by(&self) -> ShiftRegisterBy {
                if Bits::has_bit(*self, 4) {
                    let rs = self.bit_range(8..12) as usize;
                    ShiftRegisterBy::ByRegister(rs)
                } else {
                    let amount = self.bit_range(7..12) as u32;
                    ShiftRegisterBy::ByAmount(amount)
                }
            }

            #[inline(always)]
            fn ldr_str_hs_imm_offset(&self) -> BarrelShifterValue {
                        let offset8 = (self.bit_range(8..12) << 4) + self.bit_range(0..4);
                        let offset8 = if self.add_offset_flag() {
                            offset8
                        } else {
                            (-(offset8 as i32)) as u32
                        };
                        BarrelShifterValue::ImmediateValue(offset8)
            }

            #[inline(always)]
            fn ldr_str_hs_reg_offset(&self) -> BarrelShifterValue  {
                BarrelShifterValue::ShiftedRegister(
                    ShiftedRegister {
                        reg: (self & 0xf) as usize,
                        shift_by: ShiftRegisterBy::ByAmount(0),
                            bs_op: BarrelShiftOpCode::LSL,
                            added: Some(self.add_offset_flag()),
                        })
            }

            fn operand2(&self) -> BarrelShifterValue {
                if Bits::has_bit(*self, 25) {
                    let immediate = self & 0xff;
                    let rotate = 2 * self.bit_range(8..12);
                    BarrelShifterValue::RotatedImmediate(immediate, rotate)
                } else {
                    let reg = self & 0xf;
                    let shifted_reg = ShiftedRegister {
                        reg: reg as usize,
                        bs_op: self.get_bs_op(),
                        shift_by: self.get_shift_reg_by(),
                        added: None,
                    }; // TODO error handling
                    BarrelShifterValue::ShiftedRegister(shifted_reg)
                }
            }

            fn register_list(&self) -> u16 {
                (self & 0xffff) as u16
            }

            fn swi_comment(&self) -> u32 {
                self.bit_range(0..24)
            }
        }
    )*}

}

arm_decode_helper_impl!(u32);
