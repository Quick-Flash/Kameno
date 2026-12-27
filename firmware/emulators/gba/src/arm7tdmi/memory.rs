// SPDX-License-Identifier: MIT
// Copyright (c) 2019 Michel Heily
// Adapted from RustBoyAdvance-NG. See LICENSE-RustBoyAdvance.

use super::Arm7tdmiCore;
use core::fmt;

pub type Addr = u32;

#[derive(Debug, Copy, Clone, Default)]
pub enum MemoryAccess {
    #[default]
    NonSeq = 0,
    Seq,
}

impl fmt::Display for MemoryAccess {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}",
            match self {
                MemoryAccess::NonSeq => "N",
                MemoryAccess::Seq => "S",
            }
        )
    }
}

#[derive(Debug, PartialEq, Eq, Copy, Clone)]
#[repr(u8)]
pub enum MemoryAccessWidth {
    MemoryAccess8 = 0,
    MemoryAccess16,
    MemoryAccess32,
}

/// Timed CPU bus accesses, including sequential and internal cycles.
/// Multi-byte accesses carry the original address so the bus can decode
/// the byte lane on narrow devices.
pub trait MemoryInterface {
    /// Read a byte
    fn load_8(&mut self, addr: u32, access: MemoryAccess) -> u8;
    /// Read a halfword
    fn load_16(&mut self, addr: u32, access: MemoryAccess) -> u16;
    /// Read a word
    fn load_32(&mut self, addr: u32, access: MemoryAccess) -> u32;

    /// Write a byte
    fn store_8(&mut self, addr: u32, value: u8, access: MemoryAccess);
    /// Write a halfword
    fn store_16(&mut self, addr: u32, value: u16, access: MemoryAccess);
    /// Write a word
    fn store_32(&mut self, addr: u32, value: u32, access: MemoryAccess);

    fn idle_cycle(&mut self);

    /// Instruction fetches; a bus may give them a faster path.
    #[inline(always)]
    fn fetch_16(&mut self, addr: u32, access: MemoryAccess) -> u16 {
        self.load_16(addr, access)
    }

    #[inline(always)]
    fn fetch_32(&mut self, addr: u32, access: MemoryAccess) -> u32 {
        self.load_32(addr, access)
    }

    /// A taken branch to the lower address `target`: the end of a loop
    /// iteration. The bus may use it to detect loops that only wait for an
    /// event.
    #[inline(always)]
    fn backward_branch(&mut self, _target: u32) {}

    /// A device can provide firmware services directly when no BIOS is loaded.
    fn firmware_call(&mut self, _number: u8, _registers: &mut [u32; 15]) -> bool {
        false
    }
}

impl<I: MemoryInterface> MemoryInterface for Arm7tdmiCore<I> {
    #[inline]
    fn load_8(&mut self, addr: u32, access: MemoryAccess) -> u8 {
        self.bus.load_8(addr, access)
    }

    #[inline]
    fn load_16(&mut self, addr: u32, access: MemoryAccess) -> u16 {
        self.bus.load_16(addr, access)
    }

    #[inline]
    fn load_32(&mut self, addr: u32, access: MemoryAccess) -> u32 {
        self.bus.load_32(addr, access)
    }

    #[inline]
    fn store_8(&mut self, addr: u32, value: u8, access: MemoryAccess) {
        self.bus.store_8(addr, value, access);
    }
    #[inline]
    fn store_16(&mut self, addr: u32, value: u16, access: MemoryAccess) {
        self.bus.store_16(addr, value, access);
    }

    #[inline]
    fn store_32(&mut self, addr: u32, value: u32, access: MemoryAccess) {
        self.bus.store_32(addr, value, access);
    }

    #[inline]
    fn idle_cycle(&mut self) {
        self.bus.idle_cycle();
    }

    #[inline(always)]
    fn backward_branch(&mut self, target: u32) {
        self.bus.backward_branch(target);
    }
}

/// Implementation of memory access helpers
impl<I: MemoryInterface> Arm7tdmiCore<I> {
    /// Helper function for "ldr" instruction that handles misaligned addresses
    #[inline]
    pub(super) fn ldr_word(&mut self, addr: Addr, access: MemoryAccess) -> u32 {
        if addr & 0x3 != 0 {
            let rotation = (addr & 0x3) << 3;
            let value = self.load_32(addr & !0x3, access);
            let mut carry = self.cpsr.C();
            let v = self.ror(value, rotation, &mut carry, false, false);
            self.cpsr.set_C(carry);
            v
        } else {
            self.load_32(addr, access)
        }
    }

    /// Helper function for "ldrh" instruction that handles misaligned addresses
    #[inline]
    pub(super) fn ldr_half(&mut self, addr: Addr, access: MemoryAccess) -> u32 {
        if addr & 0x1 != 0 {
            let rotation = (addr & 0x1) << 3;
            let value = self.load_16(addr & !0x1, access);
            let mut carry = self.cpsr.C();
            let v = self.ror(value as u32, rotation, &mut carry, false, false);
            self.cpsr.set_C(carry);
            v
        } else {
            self.load_16(addr, access) as u32
        }
    }

    /// Helper function for "ldrsh" instruction that handles misaligned addresses
    #[inline]
    pub(super) fn ldr_sign_half(&mut self, addr: Addr, access: MemoryAccess) -> u32 {
        if addr & 0x1 != 0 {
            self.load_8(addr, access) as i8 as i32 as u32
        } else {
            self.load_16(addr, access) as i16 as i32 as u32
        }
    }
}

/// Simple trait for accessing bus peripherals (higher level API than the low-level MemoryInterface)
pub trait BusIO {
    fn read_32(&mut self, addr: Addr) -> u32 {
        self.read_16(addr) as u32 | (self.read_16(addr + 2) as u32) << 16
    }

    fn read_16(&mut self, addr: Addr) -> u16 {
        self.default_read_16(addr)
    }

    #[inline(always)]
    fn default_read_16(&mut self, addr: Addr) -> u16 {
        self.read_8(addr) as u16 | (self.read_8(addr + 1) as u16) << 8
    }

    fn read_8(&mut self, addr: Addr) -> u8;

    fn write_32(&mut self, addr: Addr, value: u32) {
        self.write_16(addr, (value & 0xffff) as u16);
        self.write_16(addr + 2, (value >> 16) as u16);
    }

    fn write_16(&mut self, addr: Addr, value: u16) {
        self.default_write_16(addr, value)
    }

    #[inline(always)]
    fn default_write_16(&mut self, addr: Addr, value: u16) {
        self.write_8(addr, (value & 0xff) as u8);
        self.write_8(addr + 1, ((value >> 8) & 0xff) as u8);
    }

    fn write_8(&mut self, addr: Addr, value: u8);
}

impl BusIO for [u8] {
    #[inline]
    fn read_8(&mut self, addr: Addr) -> u8 {
        self.get(addr as usize).copied().unwrap_or(0)
    }

    #[inline]
    fn read_16(&mut self, addr: Addr) -> u16 {
        let bytes = self.get(addr as usize..).and_then(|bytes| bytes.first_chunk());
        bytes.map_or(0, |bytes| u16::from_le_bytes(*bytes))
    }

    #[inline]
    fn write_16(&mut self, addr: Addr, value: u16) {
        if let Some(bytes) = self.get_mut(addr as usize..).and_then(|bytes| bytes.first_chunk_mut()) {
            *bytes = value.to_le_bytes();
        }
    }

    #[inline]
    fn write_8(&mut self, addr: Addr, value: u8) {
        if let Some(byte) = self.get_mut(addr as usize) {
            *byte = value;
        }
    }
}
