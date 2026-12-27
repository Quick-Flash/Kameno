/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ARM/Thumb to RV32IM block translator (the `jit` feature).
//!
//! Guest blocks end at control flow. Translated code keeps every guest
//! register in a host register (r0-r9 in s2-s11, r10-r14 in a3-a7), the
//! context in s0 and the remaining cycle budget in s1, and runs from block to
//! block (direct branches are patched to jump straight to their target,
//! indirect ones look the target up in a hash table) until the budget runs
//! out or something needs the interpreter. It is cycle-exact with the
//! interpreter: each block starts with a worst-case cost check and falls back
//! to a copy that checks the budget before every instruction.
//!
//! Generated code runs natively on RV32 and in [`emu`] on other hosts, so
//! the same translator is tested on the host against the interpreter.

pub mod background;
pub mod code;
#[cfg(not(target_arch = "riscv32"))]
pub mod emu;
mod map;
pub mod rv;
/// The translator's own copy, which its firmware has in the RAM that is only there for this emulator. The
/// translators of other emulators use [`rv`].
#[path = "rv.rs"]
#[allow(clippy::duplicate_mod, dead_code)]
mod own_rv;
pub mod runtime;
pub mod translate;

use core::mem::offset_of;

/// State shared by generated code and the runtime. Every field generated
/// code touches is a `u32`, so the layout is the same on all hosts.
#[repr(C)]
#[derive(Clone)]
pub struct JitCtx {
    /// Guest r0-r14; r15 holds the exit (or entry) address.
    pub r: [u32; 16],
    /// N is the sign bit of `n`; Z is set when `z` is zero; C and V are 0/1.
    pub n: u32,
    pub z: u32,
    pub c: u32,
    pub v: u32,
    /// Cycles left in the batch: `budget - ticks`.
    pub cycles_left: i32,
    pub effects: u32,
    pub last_target: u32,
    pub last_effects: u32,
    pub exit_info: u32,
    pub exit_aux: u32,
    pub iwram: u32,
    pub ewram: u32,
    pub rom: u32,
    pub rom_len: u32,
    pub rom_cache: u32,
    pub iw_bitmap: u32,
    pub ew_bitmap: u32,
    /// One bit per 1 KiB page of work RAM holding translated code.
    pub iw_pages: u32,
    pub ew_pages: [u32; 8],
    pub hash: u32,
    /// Set by helpers when the batch must end or code was overwritten.
    pub status: u32,
    pub scratch: [u32; 4],
    pub helpers: [u32; HELPER_SLOTS],
    /// CPSR without the flags (constant while generated code runs).
    pub control: u32,
    /// The idle-loop snapshot (`GameBoyAdvance::last_loop`), compared and
    /// updated by generated code at repeating backward branches.
    pub snap_valid: u32,
    pub snap_pc: u32,
    pub snap_cpsr: u32,
    pub snap_effects: u32,
    pub snap_r: [u32; 15],
    pub snap_cycles_left: i32,
    pub snap_updated: u32,
    /// Rust-only fields follow; generated code never reads them.
    pub budget: u32,
    pub machine: usize,
}

pub const HELPER_SLOTS: usize = 4;
pub const HELPER_LOAD: usize = 0;
pub const HELPER_STORE: usize = 1;
pub const HELPER_SHIFT: usize = 2;
/// MRS and MSR: `(ctx, value, instruction)`; the value read, or nonzero to
/// leave the generated code.
pub const HELPER_PSR: usize = 3;

impl JitCtx {
    pub const fn new() -> Self {
        Self {
            r: [0; 16],
            n: 0,
            z: 1,
            c: 0,
            v: 0,
            cycles_left: 0,
            effects: 0,
            last_target: 0,
            last_effects: 0,
            exit_info: 0,
            exit_aux: 0,
            iwram: 0,
            ewram: 0,
            rom: 0,
            rom_len: 0,
            rom_cache: 0,
            iw_bitmap: 0,
            ew_bitmap: 0,
            iw_pages: 0,
            ew_pages: [0; 8],
            hash: 0,
            status: 0,
            scratch: [0; 4],
            helpers: [0; HELPER_SLOTS],
            control: 0,
            snap_valid: 0,
            snap_pc: 0,
            snap_cpsr: 0,
            snap_effects: 0,
            snap_r: [0; 15],
            snap_cycles_left: 0,
            snap_updated: 0,
            budget: 0,
            machine: 0,
        }
    }

    pub fn set_cpsr_flags(&mut self, cpsr: u32) {
        self.n = cpsr & 0x8000_0000;
        self.z = u32::from(cpsr & 0x4000_0000 == 0);
        self.c = (cpsr >> 29) & 1;
        self.v = (cpsr >> 28) & 1;
    }

    pub fn cpsr_flags(&self) -> u32 {
        (self.n & 0x8000_0000)
            | u32::from(self.z == 0) << 30
            | u32::from(self.c != 0) << 29
            | u32::from(self.v != 0) << 28
    }
}

impl Default for JitCtx {
    fn default() -> Self {
        Self::new()
    }
}

/// Field offsets for generated code.
pub mod off {
    use super::*;
    pub const R: i32 = offset_of!(JitCtx, r) as i32;
    pub const N: i32 = offset_of!(JitCtx, n) as i32;
    pub const Z: i32 = offset_of!(JitCtx, z) as i32;
    pub const C: i32 = offset_of!(JitCtx, c) as i32;
    pub const V: i32 = offset_of!(JitCtx, v) as i32;
    pub const CYCLES: i32 = offset_of!(JitCtx, cycles_left) as i32;
    pub const EFFECTS: i32 = offset_of!(JitCtx, effects) as i32;
    pub const LAST_TARGET: i32 = offset_of!(JitCtx, last_target) as i32;
    pub const LAST_EFFECTS: i32 = offset_of!(JitCtx, last_effects) as i32;
    pub const EXIT_INFO: i32 = offset_of!(JitCtx, exit_info) as i32;
    pub const EXIT_AUX: i32 = offset_of!(JitCtx, exit_aux) as i32;
    pub const IWRAM: i32 = offset_of!(JitCtx, iwram) as i32;
    pub const EWRAM: i32 = offset_of!(JitCtx, ewram) as i32;
    pub const ROM: i32 = offset_of!(JitCtx, rom) as i32;
    pub const ROM_CACHE: i32 = offset_of!(JitCtx, rom_cache) as i32;
    pub const ROM_LEN: i32 = offset_of!(JitCtx, rom_len) as i32;
    pub const IW_BITMAP: i32 = offset_of!(JitCtx, iw_bitmap) as i32;
    pub const EW_BITMAP: i32 = offset_of!(JitCtx, ew_bitmap) as i32;
    pub const IW_PAGES: i32 = offset_of!(JitCtx, iw_pages) as i32;
    pub const EW_PAGES: i32 = offset_of!(JitCtx, ew_pages) as i32;
    pub const HASH: i32 = offset_of!(JitCtx, hash) as i32;
    pub const STATUS: i32 = offset_of!(JitCtx, status) as i32;
    pub const SCRATCH: i32 = offset_of!(JitCtx, scratch) as i32;
    pub const HELPERS: i32 = offset_of!(JitCtx, helpers) as i32;
    pub const CONTROL: i32 = offset_of!(JitCtx, control) as i32;
    pub const SNAP_VALID: i32 = offset_of!(JitCtx, snap_valid) as i32;
    pub const SNAP_PC: i32 = offset_of!(JitCtx, snap_pc) as i32;
    pub const SNAP_CPSR: i32 = offset_of!(JitCtx, snap_cpsr) as i32;
    pub const SNAP_EFFECTS: i32 = offset_of!(JitCtx, snap_effects) as i32;
    pub const SNAP_R: i32 = offset_of!(JitCtx, snap_r) as i32;
    pub const SNAP_CYCLES: i32 = offset_of!(JitCtx, snap_cycles_left) as i32;
    pub const SNAP_UPDATED: i32 = offset_of!(JitCtx, snap_updated) as i32;
    /// Size of the part of the context generated code addresses.
    pub const SHARED: usize = offset_of!(JitCtx, budget);
}

/// Why generated code returned. The low byte of `exit_info`; bit 8 is the
/// next instruction fetch's access (1 = sequential), bit 9 the Thumb state.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Exit {
    /// The budget ran out before the instruction at r15.
    Budget = 0,
    /// A helper set `batch_break` or overwrote code; resume at r15.
    Status = 1,
    /// A backward branch repeated with no memory writes (idle loop).
    Loop = 2,
    /// A direct branch's target has no block yet; `exit_aux` is the site.
    Link = 3,
    /// An indirect branch's target has no block (reload not yet charged).
    Indirect = 4,
    /// The instruction at r15 needs the interpreter.
    Interp = 5,
}

impl Exit {
    pub fn from_info(info: u32) -> Self {
        match info & 0xff {
            0 => Exit::Budget,
            1 => Exit::Status,
            2 => Exit::Loop,
            3 => Exit::Link,
            4 => Exit::Indirect,
            _ => Exit::Interp,
        }
    }
}

pub const EXIT_SEQ: u32 = 1 << 8;
pub const EXIT_THUMB: u32 = 1 << 9;

/// Slow-path load kinds, matching the interpreter's helpers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum LoadKind {
    /// `load_8`, zero-extended.
    U8 = 0,
    /// `load_8`, sign-extended.
    S8 = 1,
    /// `ldr_half`: misaligned addresses rotate and set C.
    U16 = 2,
    /// `ldr_sign_half`: misaligned addresses load a signed byte.
    S16 = 3,
    /// `ldr_word`: misaligned addresses rotate and set C.
    Word = 4,
    /// `load_32` of the aligned word (LDM, POP, literal loads).
    Raw32 = 5,
}

pub const LOAD_KINDS: usize = 6;

impl LoadKind {
    pub const ALL: [LoadKind; LOAD_KINDS] =
        [LoadKind::U8, LoadKind::S8, LoadKind::U16, LoadKind::S16, LoadKind::Word, LoadKind::Raw32];

    pub fn from_index(index: u32) -> Self {
        Self::ALL[(index as usize) % LOAD_KINDS]
    }

    pub const fn word(self) -> bool {
        matches!(self, LoadKind::Word | LoadKind::Raw32)
    }
}

/// Store widths: 0 byte, 1 halfword, 2 word.
pub const STORE_WIDTHS: usize = 3;

/// Flag bits for liveness.
pub mod flags {
    pub const N: u8 = 8;
    pub const Z: u8 = 4;
    pub const C: u8 = 2;
    pub const V: u8 = 1;
    pub const NZ: u8 = N | Z;
    pub const NZC: u8 = N | Z | C;
    pub const ALL: u8 = 15;

    /// Flags an ARM condition code reads.
    pub const fn cond_reads(cond: u32) -> u8 {
        match cond {
            0 | 1 => Z,
            2 | 3 => C,
            4 | 5 => N,
            6 | 7 => V,
            8 | 9 => C | Z,
            10 | 11 => N | V,
            12 | 13 => N | Z | V,
            _ => 0,
        }
    }
}

/// The wait states translated code has costs of: all but the save chip's
/// (0x0e, 0x0f). Those accesses go through the helpers, which use the bus's
/// own, and nothing there is translated. Pokemon Emerald sets them around
/// every save chip access.
pub fn code_timing(timing: &[[[u8; 2]; 2]; 16]) -> &[[[u8; 2]; 2]] {
    &timing[..14]
}

/// Cycles for one bus access, exactly as `SystemBus::bus_cycles`.
pub fn bus_cycles(timing: &[[[u8; 2]; 2]; 16], address: u32, seq: bool, word: bool) -> u32 {
    let region = (address >> 24) as usize & 15;
    let sequential = seq && (region < 8 || address & 0x1ffff != 0);
    u32::from(timing[region][usize::from(word)][usize::from(sequential)])
}

/// Cost of the two fetches that refill the pipeline at `target`.
pub fn reload_cycles(timing: &[[[u8; 2]; 2]; 16], target: u32, thumb: bool) -> u32 {
    let size = if thumb { 2 } else { 4 };
    bus_cycles(timing, target, false, !thumb) + bus_cycles(timing, target.wrapping_add(size), true, !thumb)
}

/// Key bit naming the budget-checked copy of a block (generated on first use).
pub const CHECKED: u32 = 0x8000_0000;

/// Lookup key of a block: the address with bit 0 set for Thumb code.
pub const fn key(pc: u32, thumb: bool) -> u32 {
    if thumb { (pc & !1) | 1 } else { pc & !3 }
}

/// Whether code at `pc` can be translated (work RAM or cartridge ROM).
pub const fn translatable(pc: u32) -> bool {
    matches!(pc >> 24, 2 | 3 | 8..=13)
}
