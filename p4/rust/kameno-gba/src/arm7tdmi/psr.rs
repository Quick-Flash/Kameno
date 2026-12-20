// SPDX-License-Identifier: MIT
// Copyright (c) 2019 Michel Heily
// Adapted from RustBoyAdvance-NG. See LICENSE-RustBoyAdvance.

//! The program status register.

use crate::bits::Bits;

use super::{CpuMode, CpuState};

impl From<CpuState> for bool {
    fn from(state: CpuState) -> bool {
        match state {
            CpuState::ARM => false,
            CpuState::THUMB => true,
        }
    }
}

impl From<bool> for CpuState {
    fn from(flag: bool) -> CpuState {
        if flag { CpuState::THUMB } else { CpuState::ARM }
    }
}

/// A program status register. The condition flags are kept as separate
/// fields, since instructions read and write them far more often than the
/// whole register; [`get`](Self::get) assembles the 32-bit value.
#[derive(Debug, Clone, Copy, Default)]
pub struct RegPSR {
    n: bool,
    z: bool,
    c: bool,
    v: bool,
    /// Bits 0..8: mode, Thumb state, FIQ and IRQ disable. The reserved bits
    /// 8..28 read as zero.
    control: u8,
}

impl RegPSR {
    pub const FLAG_BITMASK: u32 = 0xf000_0000;

    pub fn new(value: u32) -> RegPSR {
        let mut psr = RegPSR::default();
        psr.set(value);
        psr
    }

    #[inline]
    pub fn get(&self) -> u32 {
        u32::from(self.n) << 31
            | u32::from(self.z) << 30
            | u32::from(self.c) << 29
            | u32::from(self.v) << 28
            | u32::from(self.control)
    }

    #[inline]
    pub fn set(&mut self, psr: u32) {
        self.set_flag_bits(psr);
        self.control = psr as u8;
    }

    #[inline]
    pub fn set_flag_bits(&mut self, value: u32) {
        self.n = value.has_bit(31);
        self.z = value.has_bit(30);
        self.c = value.has_bit(29);
        self.v = value.has_bit(28);
    }

    #[inline]
    pub fn state(&self) -> CpuState {
        self.control.has_bit(5).into()
    }

    #[inline]
    pub fn set_state(&mut self, state: CpuState) {
        self.control.put_bit(5, state.into());
    }

    pub fn mode(&self) -> CpuMode {
        // An invalid mode field behaves as User mode for banking purposes.
        CpuMode::from_bits(u32::from(self.control)).unwrap_or(CpuMode::User)
    }

    pub fn set_mode(&mut self, mode: CpuMode) {
        self.control = (self.control & !0x1f) | (mode as u8 & 0x1f);
    }

    pub fn irq_disabled(&self) -> bool {
        self.control.has_bit(7)
    }

    pub fn set_irq_disabled(&mut self, disabled: bool) {
        self.control.put_bit(7, disabled);
    }

    pub fn fiq_disabled(&self) -> bool {
        self.control.has_bit(6)
    }

    pub fn set_fiq_disabled(&mut self, disabled: bool) {
        self.control.put_bit(6, disabled);
    }

    /// Set N and Z from `result`, and C and V.
    #[inline(always)]
    pub fn set_nzcv(&mut self, result: u32, c: bool, v: bool) {
        self.n = (result as i32) < 0;
        self.z = result == 0;
        self.c = c;
        self.v = v;
    }

    #[allow(non_snake_case)]
    #[inline(always)]
    pub fn N(&self) -> bool {
        self.n
    }

    #[allow(non_snake_case)]
    #[inline(always)]
    pub fn set_N(&mut self, flag: bool) {
        self.n = flag;
    }

    #[allow(non_snake_case)]
    #[inline(always)]
    pub fn Z(&self) -> bool {
        self.z
    }

    #[allow(non_snake_case)]
    #[inline(always)]
    pub fn set_Z(&mut self, flag: bool) {
        self.z = flag;
    }

    #[allow(non_snake_case)]
    #[inline(always)]
    pub fn C(&self) -> bool {
        self.c
    }

    #[allow(non_snake_case)]
    #[inline(always)]
    pub fn set_C(&mut self, flag: bool) {
        self.c = flag;
    }

    #[allow(non_snake_case)]
    #[inline(always)]
    pub fn V(&self) -> bool {
        self.v
    }

    #[allow(non_snake_case)]
    #[inline(always)]
    pub fn set_V(&mut self, flag: bool) {
        self.v = flag;
    }
}
