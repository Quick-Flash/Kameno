// SPDX-License-Identifier: MIT
// Copyright (c) 2019 Michel Heily
// Adapted from RustBoyAdvance-NG. See LICENSE-RustBoyAdvance.

pub use super::exception::Exception;

use super::memory::Addr;
use super::{CpuMode, CpuState, arm::ArmCond, psr::RegPSR};

use super::memory::{MemoryAccess, MemoryInterface};
use MemoryAccess::*;

pub(super) type ThumbHandler<I> = fn(&mut Arm7tdmiCore<I>, u16) -> CpuAction;
type ArmHandler<I> = fn(&mut Arm7tdmiCore<I>, u32) -> CpuAction;

pub enum CpuAction {
    AdvancePC(MemoryAccess),
    PipelineFlushed,
}

#[derive(Clone, Debug, Default)]
pub struct BankedRegisters {
    // r13 and r14 are banked for all modes. System&User mode share them
    pub gpr_banked_r13: [u32; 6],
    pub gpr_banked_r14: [u32; 6],
    // r8-r12 are banked for fiq mode
    pub gpr_banked_old_r8_12: [u32; 5],
    pub gpr_banked_fiq_r8_12: [u32; 5],
    pub spsr_bank: [RegPSR; 6],
}

#[derive(Clone)]
pub struct Arm7tdmiCore<I: MemoryInterface> {
    pub pc: u32,
    pub bus: I,

    next_fetch_access: MemoryAccess,
    pipeline: [u32; 2],
    pub gpr: [u32; 15],

    pub cpsr: RegPSR,
    pub spsr: RegPSR,

    pub banks: BankedRegisters,
}

impl<I: MemoryInterface> Arm7tdmiCore<I> {
    pub fn new(bus: I) -> Arm7tdmiCore<I> {
        let cpsr = RegPSR::new(0x0000_00D3);
        Arm7tdmiCore {
            bus,
            pc: 0,
            gpr: [0; 15],
            pipeline: [0; 2],
            next_fetch_access: MemoryAccess::NonSeq,
            cpsr,
            spsr: Default::default(),
            banks: BankedRegisters::default(),
        }
    }

    pub fn get_reg(&self, r: usize) -> u32 {
        match r {
            0..=14 => self.gpr[r],
            15 => self.pc,
            _ => panic!("invalid register {}", r),
        }
    }

    #[inline]
    /// Gets PC of the currently executed instruction in arm mode
    pub fn pc_arm(&self) -> u32 {
        self.pc.wrapping_sub(8)
    }

    #[inline]
    /// Gets PC of the currently executed instruction in thumb mode
    pub fn pc_thumb(&self) -> u32 {
        self.pc.wrapping_sub(4)
    }

    pub fn get_reg_user(&mut self, r: usize) -> u32 {
        match r {
            0..=7 => self.gpr[r],
            8..=12 => {
                if self.cpsr.mode() == CpuMode::Fiq {
                    self.gpr[r]
                } else {
                    self.banks.gpr_banked_old_r8_12[r - 8]
                }
            }
            13 => self.banks.gpr_banked_r13[0],
            14 => self.banks.gpr_banked_r14[0],
            _ => panic!("invalid register"),
        }
    }

    pub fn set_reg(&mut self, r: usize, val: u32) {
        match r {
            0..=14 => self.gpr[r] = val,
            15 => {
                self.pc = {
                    match self.cpsr.state() {
                        CpuState::THUMB => val & !1,
                        CpuState::ARM => val & !3,
                    }
                }
            }
            _ => panic!("invalid register"),
        }
    }

    pub fn set_reg_user(&mut self, r: usize, val: u32) {
        match r {
            0..=7 => self.gpr[r] = val,
            8..=12 => {
                if self.cpsr.mode() == CpuMode::Fiq {
                    self.gpr[r] = val;
                } else {
                    self.banks.gpr_banked_old_r8_12[r - 8] = val;
                }
            }
            13 => {
                self.banks.gpr_banked_r13[0] = val;
            }
            14 => {
                self.banks.gpr_banked_r14[0] = val;
            }
            _ => panic!("invalid register"),
        }
    }

    pub fn copy_registers(&self) -> [u32; 15] {
        self.gpr
    }

    pub(super) fn change_mode(&mut self, old_mode: CpuMode, new_mode: CpuMode) {
        let new_index = new_mode.bank_index();
        let old_index = old_mode.bank_index();

        if new_index == old_index {
            return;
        }

        let banks = &mut self.banks;

        banks.spsr_bank[old_index] = self.spsr;
        banks.gpr_banked_r13[old_index] = self.gpr[13];
        banks.gpr_banked_r14[old_index] = self.gpr[14];

        self.spsr = banks.spsr_bank[new_index];
        self.gpr[13] = banks.gpr_banked_r13[new_index];
        self.gpr[14] = banks.gpr_banked_r14[new_index];

        if new_mode == CpuMode::Fiq {
            for r in 0..5 {
                banks.gpr_banked_old_r8_12[r] = self.gpr[r + 8];
                self.gpr[r + 8] = banks.gpr_banked_fiq_r8_12[r];
            }
        } else if old_mode == CpuMode::Fiq {
            for r in 0..5 {
                banks.gpr_banked_fiq_r8_12[r] = self.gpr[r + 8];
                self.gpr[r + 8] = banks.gpr_banked_old_r8_12[r];
            }
        }
        self.cpsr.set_mode(new_mode);
    }

    /// Resets the cpu
    pub fn reset(&mut self) {
        self.exception(Exception::Reset, 0);
    }

    pub fn word_size(&self) -> usize {
        match self.cpsr.state() {
            CpuState::ARM => 4,
            CpuState::THUMB => 2,
        }
    }

    pub(super) fn get_required_multipiler_array_cycles(&self, rs: u32) -> usize {
        if rs & 0xff == rs {
            1
        } else if rs & 0xffff == rs {
            2
        } else if rs & 0xffffff == rs {
            3
        } else {
            4
        }
    }

    #[inline(always)]
    pub(super) fn check_arm_cond(&self, cond: ArmCond) -> bool {
        use ArmCond::*;
        match cond {
            Invalid => {
                // TODO - we would normally want to panic here
                false
            }
            EQ => self.cpsr.Z(),
            NE => !self.cpsr.Z(),
            HS => self.cpsr.C(),
            LO => !self.cpsr.C(),
            MI => self.cpsr.N(),
            PL => !self.cpsr.N(),
            VS => self.cpsr.V(),
            VC => !self.cpsr.V(),
            HI => self.cpsr.C() && !self.cpsr.Z(),
            LS => !self.cpsr.C() || self.cpsr.Z(),
            GE => self.cpsr.N() == self.cpsr.V(),
            LT => self.cpsr.N() != self.cpsr.V(),
            GT => !self.cpsr.Z() && (self.cpsr.N() == self.cpsr.V()),
            LE => self.cpsr.Z() || (self.cpsr.N() != self.cpsr.V()),
            AL => true,
        }
    }




    fn step_arm_exec(&mut self, insn: u32) -> CpuAction {
        let hash = (((insn >> 16) & 0xff0) | ((insn >> 4) & 0xf)) as usize;
        let arm_info = &Self::ARM_LUT[hash];
        arm_info(self, insn)
    }




    /// The three register-only formats that make up about 40% of Thumb
    /// code in games run inline; the rest go through the handler table.
    #[inline(always)]
    fn step_thumb_exec(&mut self, insn: u16) -> CpuAction {
        match insn >> 11 {
            0..=2 => self.exec_thumb_move_shifted_reg(insn),
            3 => self.exec_thumb_add_sub(insn),
            4..=7 => self.exec_thumb_data_process_imm(insn),
            _ => {
                let handler = Self::THUMB_LUT[(insn >> 6) as usize];
                handler(self, insn)
            }
        }
    }

    /// 2S + 1N
    #[inline(always)]
    pub fn reload_pipeline16(&mut self) {
        self.pipeline[0] = self.load_16(self.pc, NonSeq) as u32;
        self.advance_thumb();
        self.pipeline[1] = self.load_16(self.pc, Seq) as u32;
        self.advance_thumb();
        self.next_fetch_access = Seq;
    }

    /// Continue at `pc` after translated code: the pipeline holds the next
    /// two instructions, already fetched and charged.
    #[cfg(feature = "jit")]
    pub(crate) fn resume(&mut self, pc: u32, thumb: bool, seq: bool, decoded: u32, prefetched: u32) {
        self.cpsr.set_state(if thumb { CpuState::THUMB } else { CpuState::ARM });
        let size = if thumb { 2 } else { 4 };
        self.pc = pc.wrapping_add(2 * size);
        self.pipeline = [decoded, prefetched];
        self.next_fetch_access = if seq { MemoryAccess::Seq } else { MemoryAccess::NonSeq };
    }

    /// 2S + 1N
    #[inline(always)]
    pub fn reload_pipeline32(&mut self) {
        self.pipeline[0] = self.load_32(self.pc, NonSeq);
        self.advance_arm();
        self.pipeline[1] = self.load_32(self.pc, Seq);
        self.advance_arm();
        self.next_fetch_access = Seq;
    }

    #[inline]
    pub(super) fn advance_thumb(&mut self) {
        self.pc = self.pc.wrapping_add(2)
    }

    #[inline]
    pub(super) fn advance_arm(&mut self) {
        self.pc = self.pc.wrapping_add(4)
    }

    #[inline]
    pub fn get_decoded_opcode(&self) -> u32 {
        self.pipeline[0]
    }

    #[inline]
    pub fn get_prefetched_opcode(&self) -> u32 {
        self.pipeline[1]
    }

    #[inline]
    pub(crate) fn next_fetch_access(&self) -> MemoryAccess {
        self.next_fetch_access
    }

    /// Fetch and execute one instruction in the current instruction set.
    #[inline(always)]
    pub fn step(&mut self) {
        match self.cpsr.state() {
            CpuState::ARM => {
                let pc = self.pc & !3;

                let fetched_now = self.bus.fetch_32(pc, self.next_fetch_access);
                let insn = self.pipeline[0];
                self.pipeline[0] = self.pipeline[1];
                self.pipeline[1] = fetched_now;
                #[cfg(feature = "insn-trace")]
                super::trace::record(pc.wrapping_sub(8), insn, false, self.cpsr.get());
                // AL is the common case in ARM game code. Test its encoded
                // value before converting to the condition enum so ordinary
                // instructions avoid the enum decode entirely.
                let cond_bits = insn >> 28;
                if cond_bits != 0xe && !self.check_arm_cond(ArmCond::from_bits(cond_bits)) {
                    self.advance_arm();
                    self.next_fetch_access = MemoryAccess::NonSeq;
                    return;
                }
                match self.step_arm_exec(insn) {
                    CpuAction::AdvancePC(access) => {
                        self.next_fetch_access = access;
                        self.advance_arm();
                    }
                    CpuAction::PipelineFlushed => {}
                }
            }
            CpuState::THUMB => {
                let pc = self.pc & !1;

                let fetched_now = self.bus.fetch_16(pc, self.next_fetch_access);
                let insn = self.pipeline[0];
                self.pipeline[0] = self.pipeline[1];
                self.pipeline[1] = fetched_now as u32;
                #[cfg(feature = "insn-trace")]
                super::trace::record(pc.wrapping_sub(4), insn, true, self.cpsr.get());
                match self.step_thumb_exec(insn as u16) {
                    CpuAction::AdvancePC(access) => {
                        self.advance_thumb();
                        self.next_fetch_access = access;
                    }
                    CpuAction::PipelineFlushed => {}
                }
            }
        }
    }

    /// Get's the address of the next instruction that is going to be executed
    pub fn get_next_pc(&self) -> Addr {
        let insn_size = self.word_size() as u32;
        self.pc.wrapping_sub(2 * insn_size)
    }

    pub fn get_cpu_state(&self) -> CpuState {
        self.cpsr.state()
    }
}

include!(concat!(env!("OUT_DIR"), "/arm_lut.rs"));
