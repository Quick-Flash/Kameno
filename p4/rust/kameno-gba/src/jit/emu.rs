/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A small RV32IM interpreter so host builds can run translated code. It
//! maps a few host memory regions into a 32-bit address space and turns
//! jumps to magic addresses into calls of Rust helper functions.

use alloc::vec;
use alloc::vec::Vec;

/// Addresses at and above this one are helper entry points (16 bytes apart).
pub const HELPER_BASE: u32 = 0xffff_0000;
/// Returning here ends [`Emu::call`].
pub const RETURN_MAGIC: u32 = 0xfffe_fff0;

pub const CTX_BASE: u32 = 0x1000_0000;
pub const IWRAM_BASE: u32 = 0x2000_0000;
pub const EWRAM_BASE: u32 = 0x3000_0000;
pub const ROM_BASE: u32 = 0x4000_0000;
pub const ROM_CACHE_BASE: u32 = 0x4200_0000;
pub const CODE_BASE: u32 = 0x5000_0000;
pub const HASH_BASE: u32 = 0x6000_0000;
pub const IWBMP_BASE: u32 = 0x6800_0000;
pub const EWBMP_BASE: u32 = 0x6900_0000;
pub const STACK_BASE: u32 = 0x7000_0000;
const STACK_SIZE: usize = 64 * 1024;

#[derive(Clone, Copy)]
struct Region {
    base: u32,
    len: u32,
    ptr: *mut u8,
}

use super::JitCtx;
use super::runtime::Helper;

pub struct Emu {
    regions: Vec<Region>,
    stack: Vec<u8>,
    pub x: [u32; 32],
    pub steps: u64,
    pc: u32,
}

impl Default for Emu {
    fn default() -> Self {
        Self::new()
    }
}

impl Emu {
    pub fn new() -> Self {
        Self { regions: Vec::new(), stack: vec![0; STACK_SIZE], x: [0; 32], steps: 0, pc: 0 }
    }

    /// Map `len` bytes at `ptr` to `base`, replacing any mapping there.
    pub fn map(&mut self, base: u32, ptr: *mut u8, len: usize) {
        self.regions.retain(|region| region.base != base);
        self.regions.push(Region { base, len: len as u32, ptr });
    }

    #[inline]
    fn locate(&mut self, addr: u32, size: u32) -> *mut u8 {
        if addr >= STACK_BASE && addr + size <= STACK_BASE + STACK_SIZE as u32 {
            // SAFETY: bounds checked against the owned stack.
            return unsafe { self.stack.as_mut_ptr().add((addr - STACK_BASE) as usize) };
        }
        for region in &self.regions {
            if addr >= region.base && addr.wrapping_sub(region.base) + size <= region.len {
                // SAFETY: bounds checked against the mapped region.
                return unsafe { region.ptr.add((addr - region.base) as usize) };
            }
        }
        panic!("emulated access to unmapped address {addr:#010x} (pc {:#010x})", self.pc);
    }

    fn read(&mut self, addr: u32, size: u32) -> u32 {
        let ptr = self.locate(addr, size);
        // SAFETY: `locate` returned a pointer to at least `size` bytes.
        unsafe {
            match size {
                1 => u32::from(ptr.read()),
                2 => u32::from(ptr.cast::<u16>().read_unaligned()),
                _ => ptr.cast::<u32>().read_unaligned(),
            }
        }
    }

    fn write(&mut self, addr: u32, size: u32, value: u32) {
        let ptr = self.locate(addr, size);
        // SAFETY: as in `read`.
        unsafe {
            match size {
                1 => ptr.write(value as u8),
                2 => ptr.cast::<u16>().write_unaligned(value as u16),
                _ => ptr.cast::<u32>().write_unaligned(value),
            }
        }
    }

    /// Call `entry` with `args` in a0.. until it returns. `ctx` is passed to
    /// helpers, which are indexed by `(target - HELPER_BASE) / 16`.
    ///
    /// # Safety
    /// `ctx` must be valid for the helpers, and every mapped region must
    /// stay live for the call.
    pub unsafe fn call(&mut self, entry: u32, args: &[u32], ctx: *mut JitCtx, helpers: &[Helper]) -> u32 {
        for (index, &arg) in args.iter().enumerate() {
            self.x[10 + index] = arg;
        }
        self.x[1] = RETURN_MAGIC;
        self.x[2] = STACK_BASE + STACK_SIZE as u32 - 16;
        let mut pc = entry;
        loop {
            if pc >= HELPER_BASE {
                let index = ((pc - HELPER_BASE) / 16) as usize;
                // SAFETY: helpers get the host context pointer they expect.
                let result = unsafe { helpers[index](ctx, self.x[11], self.x[12], self.x[13]) };
                self.x[10] = result as u32;
                self.x[11] = (result >> 32) as u32;
                // Clobber caller-saved temporaries so missing spills show up.
                for reg in [5, 6, 7, 12, 13, 14, 15, 16, 17, 28, 29, 30, 31] {
                    self.x[reg] = 0xdead_beef;
                }
                pc = self.x[1];
                continue;
            }
            if pc == RETURN_MAGIC {
                return self.x[10];
            }
            pc = self.step(pc);
        }
    }

    fn step(&mut self, pc: u32) -> u32 {
        self.steps += 1;
        self.pc = pc;
        let half = self.read(pc, 2);
        let (insn, size) = if half & 3 == 3 {
            (self.read(pc, 4), 4)
        } else {
            (super::rv::expand(half as u16).expect("valid compressed instruction"), 2)
        };
        let op = insn & 0x7f;
        let rd = ((insn >> 7) & 31) as usize;
        let f3 = (insn >> 12) & 7;
        let rs1 = self.x[((insn >> 15) & 31) as usize];
        let rs2 = self.x[((insn >> 20) & 31) as usize];
        let f7 = insn >> 25;
        let imm_i = (insn as i32) >> 20;
        let mut next = pc.wrapping_add(size);
        let value = match op {
            0x37 => Some(insn & 0xffff_f000),
            0x17 => Some(pc.wrapping_add(insn & 0xffff_f000)),
            0x6f => {
                let imm = (((insn >> 31) & 1) << 20)
                    | (((insn >> 12) & 0xff) << 12)
                    | (((insn >> 20) & 1) << 11)
                    | (((insn >> 21) & 0x3ff) << 1);
                let imm = ((imm << 11) as i32) >> 11;
                next = pc.wrapping_add(imm as u32);
                Some(pc.wrapping_add(size))
            }
            0x67 => {
                next = rs1.wrapping_add(imm_i as u32) & !1;
                Some(pc.wrapping_add(size))
            }
            0x63 => {
                let imm = (((insn >> 31) & 1) << 12)
                    | (((insn >> 7) & 1) << 11)
                    | (((insn >> 25) & 0x3f) << 5)
                    | (((insn >> 8) & 0xf) << 1);
                let imm = ((imm << 19) as i32) >> 19;
                let taken = match f3 {
                    0 => rs1 == rs2,
                    1 => rs1 != rs2,
                    4 => (rs1 as i32) < (rs2 as i32),
                    5 => (rs1 as i32) >= (rs2 as i32),
                    6 => rs1 < rs2,
                    7 => rs1 >= rs2,
                    _ => panic!("bad branch {insn:#x}"),
                };
                if taken {
                    next = pc.wrapping_add(imm as u32);
                }
                None
            }
            0x03 => {
                let addr = rs1.wrapping_add(imm_i as u32);
                Some(match f3 {
                    0 => self.read(addr, 1) as i8 as i32 as u32,
                    1 => self.read(addr, 2) as i16 as i32 as u32,
                    2 => self.read(addr, 4),
                    4 => self.read(addr, 1),
                    5 => self.read(addr, 2),
                    _ => panic!("bad load {insn:#x}"),
                })
            }
            0x23 => {
                let imm = ((((insn >> 25) << 5) | ((insn >> 7) & 31)) << 20) as i32 >> 20;
                let addr = rs1.wrapping_add(imm as u32);
                self.write(addr, 1 << f3, rs2);
                None
            }
            0x13 => {
                let sh = (insn >> 20) & 31;
                Some(match f3 {
                    0 => rs1.wrapping_add(imm_i as u32),
                    1 if f7 == 0x30 && sh == 4 => rs1 as i8 as u32,
                    1 if f7 == 0x30 && sh == 5 => rs1 as i16 as u32,
                    1 => rs1 << sh,
                    2 => u32::from((rs1 as i32) < imm_i),
                    3 => u32::from(rs1 < imm_i as u32),
                    4 => rs1 ^ imm_i as u32,
                    5 => match f7 {
                        0 => rs1 >> sh,
                        0x20 => ((rs1 as i32) >> sh) as u32,
                        0x30 => rs1.rotate_right(sh),
                        0x24 => (rs1 >> sh) & 1,
                        0x34 if sh == 24 => rs1.swap_bytes(),
                        _ => panic!("bad shift {insn:#x}"),
                    },
                    6 => rs1 | imm_i as u32,
                    _ => rs1 & imm_i as u32,
                })
            }
            0x33 if f7 == 1 => Some(match f3 {
                0 => rs1.wrapping_mul(rs2),
                1 => ((i64::from(rs1 as i32) * i64::from(rs2 as i32)) >> 32) as u32,
                2 => ((i64::from(rs1 as i32) * i64::from(rs2)) >> 32) as u32,
                3 => ((u64::from(rs1) * u64::from(rs2)) >> 32) as u32,
                4 if rs2 != 0 => (rs1 as i32).wrapping_div(rs2 as i32) as u32,
                4 => u32::MAX,
                5 => rs1.checked_div(rs2).unwrap_or(u32::MAX),
                6 if rs2 != 0 => (rs1 as i32).wrapping_rem(rs2 as i32) as u32,
                7 if rs2 != 0 => rs1 % rs2,
                _ => rs1,
            }),
            0x33 => {
                let sh = rs2 & 31;
                Some(match (f3, f7) {
                    (4, 0x10) => (rs1 << 2).wrapping_add(rs2),
                    (7, 0x20) => rs1 & !rs2,
                    (4, 0x20) => !(rs1 ^ rs2),
                    (5, 0x24) => (rs1 >> sh) & 1,
                    (4, 0x04) => rs1 & 0xffff,
                    (6, 0x05) => (rs1 as i32).max(rs2 as i32) as u32,
                    (_, 0x10 | 0x20 | 0x24 | 0x30 | 0x14 | 0x34 | 0x04 | 0x05) if !(f3 == 0 || (f3 == 5 && f7 == 0x20)) => {
                        panic!("unsupported bit-manipulation op {insn:#x}")
                    }
                    (0, 0) => rs1.wrapping_add(rs2),
                    (0, _) => rs1.wrapping_sub(rs2),
                    (1, _) => rs1 << sh,
                    (2, _) => u32::from((rs1 as i32) < (rs2 as i32)),
                    (3, _) => u32::from(rs1 < rs2),
                    (4, _) => rs1 ^ rs2,
                    (5, 0) => rs1 >> sh,
                    (5, _) => ((rs1 as i32) >> sh) as u32,
                    (6, _) => rs1 | rs2,
                    _ => rs1 & rs2,
                })
            }
            0x0f => None,
            _ => panic!("unsupported instruction {insn:#010x} at {pc:#010x}"),
        };
        if let Some(value) = value
            && rd != 0
        {
            self.x[rd] = value;
        }
        next
    }
}
