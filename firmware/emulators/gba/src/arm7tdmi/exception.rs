// SPDX-License-Identifier: MIT
// Copyright (c) 2019 Michel Heily
// Adapted from RustBoyAdvance-NG. See LICENSE-RustBoyAdvance.

use super::memory::{MemoryAccess, MemoryInterface};
use super::{Arm7tdmiCore, CpuAction};
use super::{CpuMode, CpuState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
/// Models a CPU exception, and maps to the relavnt entry in the exception vector
pub enum Exception {
    Reset = 0x00,
    UndefinedInstruction = 0x04,
    SoftwareInterrupt = 0x08,
    PrefatchAbort = 0x0c,
    DataAbort = 0x10,
    Irq = 0x18,
    Fiq = 0x1c,
}

/// Where the game's handler returns to in the interrupt stub.
pub const IRQ_STUB_RETURN: u32 = 0x110;
/// Registers the interrupt stub saves.
const STUB_SAVED: [usize; 6] = [0, 1, 2, 3, 12, 14];

impl<I: MemoryInterface> Arm7tdmiCore<I> {
    pub fn exception(&mut self, e: Exception, lr: u32) {
        self.enter_exception(e, lr);
        // Set PC to vector address
        self.pc = e as u32;
        self.reload_pipeline32();
    }

    fn enter_exception(&mut self, e: Exception, lr: u32) {
        use Exception::*;
        let (new_mode, irq_disable, fiq_disable) = match e {
            Reset => (CpuMode::Supervisor, true, true),
            UndefinedInstruction => (CpuMode::Undefined, false, false),
            SoftwareInterrupt => (CpuMode::Supervisor, true, false),
            DataAbort => (CpuMode::Abort, false, false),
            PrefatchAbort => (CpuMode::Abort, false, false),
            Irq => (CpuMode::Irq, true, false),
            Fiq => (CpuMode::Fiq, true, true),
        };

        let new_bank = new_mode.bank_index();
        self.banks.spsr_bank[new_bank] = self.cpsr;
        self.banks.gpr_banked_r14[new_bank] = lr;
        self.change_mode(self.cpsr.mode(), new_mode);

        // Set appropriate CPSR bits
        self.cpsr.set_state(CpuState::ARM);
        self.cpsr.set_mode(new_mode);
        if irq_disable {
            self.cpsr.set_irq_disabled(true);
        }
        if fiq_disable {
            self.cpsr.set_fiq_disabled(true);
        }
    }

    /// Take an interrupt (CPSR must allow it) and run the stub in
    /// `machine::firmware_irq_byte` up to the game's handler, in one go:
    /// the same accesses and cycles as stepping through it. A game with an
    /// HBlank interrupt on every line runs this 228 times a frame.
    pub fn irq_through_stub(&mut self) {
        self.enter_exception(Exception::Irq, self.get_next_pc() + 4);
        // Fetches: two at the vector, then three for the branch to the stub
        // and one for each of its four instructions.
        for _ in 0..9 {
            self.bus.idle_cycle();
        }
        // push {r0-r3,r12,lr}
        self.gpr[13] = self.gpr[13].wrapping_sub(4 * STUB_SAVED.len() as u32);
        let mut access = MemoryAccess::NonSeq;
        for (addr, r) in (self.gpr[13] & !3..).step_by(4).zip(STUB_SAVED) {
            self.bus.store_32(addr, self.gpr[r], access);
            access = MemoryAccess::Seq;
        }
        // mov r0, #0x04000000; mov lr, pc; ldr pc, [r0, #-4]
        self.gpr[0] = 0x0400_0000;
        self.gpr[14] = IRQ_STUB_RETURN;
        self.pc = self.bus.load_32(0x03ff_fffc, MemoryAccess::NonSeq) & !3;
        self.bus.idle_cycle();
        self.reload_pipeline32();
    }

    /// The rest of the stub, after the game's handler returned to
    /// [`IRQ_STUB_RETURN`]: back to the interrupted code.
    pub fn return_through_stub(&mut self) {
        // A fetch for each of the two instructions, and the load's own cycle.
        for _ in 0..3 {
            self.bus.idle_cycle();
        }
        // pop {r0-r3,r12,lr}
        let mut access = MemoryAccess::NonSeq;
        for (addr, r) in (self.gpr[13] & !3..).step_by(4).zip(STUB_SAVED) {
            self.gpr[r] = self.bus.load_32(addr, access);
            access = MemoryAccess::Seq;
        }
        self.gpr[13] = self.gpr[13].wrapping_add(4 * STUB_SAVED.len() as u32);
        // subs pc, lr, #4
        let target = self.gpr[14].wrapping_sub(4);
        self.transfer_spsr_mode();
        match self.cpsr.state() {
            CpuState::ARM => {
                self.pc = target & !3;
                self.reload_pipeline32();
            }
            CpuState::THUMB => {
                self.pc = target & !1;
                self.reload_pipeline16();
            }
        }
    }

    #[inline]
    pub fn irq(&mut self) {
        if !self.cpsr.irq_disabled() {
            let lr = self.get_next_pc() + 4;
            self.exception(Exception::Irq, lr);
        }
    }

    #[inline]
    pub fn software_interrupt(&mut self, lr: u32, number: u8) -> CpuAction {
        if self.bus.firmware_call(number, &mut self.gpr) {
            CpuAction::AdvancePC(MemoryAccess::NonSeq)
        } else {
            self.exception(Exception::SoftwareInterrupt, lr);
            CpuAction::PipelineFlushed
        }
    }
}
