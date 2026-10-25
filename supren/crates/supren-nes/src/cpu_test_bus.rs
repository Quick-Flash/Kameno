/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Flat 64 KiB memory for single-step CPU vectors, attached through the
//! mapper callbacks the core already calls. No core code changes.
//!
//! Reachable: `$4020-$FFFF` (mapper APU, SRAM and PRG hooks). `$0000-$1FFF`
//! is the core's own 2 KiB `cpu_ram`, mirrored, read without any hook.
//! `$2000-$401F` goes to PPU, APU and joypad registers and cannot be reached.

use core::ffi::c_void;
use std::{boxed::Box, vec::Vec};

use crate::nes_cpu::nes_t;

pub(crate) const HOOKED_START: u16 = 0x4020;

pub(crate) struct FlatBus {
    pub memory: Box<[u8; 65_536]>,
    /// Addresses written through a hook during the current case.
    pub writes: Vec<u16>,
    touched: Vec<u16>,
}

impl FlatBus {
    pub(crate) fn new() -> Self {
        Self {
            memory: Box::new([0; 65_536]),
            writes: Vec::with_capacity(8),
            touched: Vec::with_capacity(16),
        }
    }

    pub(crate) fn reset_case(&mut self) {
        for address in self.touched.drain(..).chain(self.writes.drain(..)) {
            self.memory[address as usize] = 0;
        }
    }

    pub(crate) fn initialize(&mut self, address: u16, value: u8) {
        self.memory[address as usize] = value;
        self.touched.push(address);
    }
}

/// Routes every hooked region of `nes` to `bus`. `bus` must outlive every
/// CPU step on `nes`; it is stored in the otherwise unused `mapper_data`.
pub(crate) fn attach(nes: &mut nes_t, bus: &mut FlatBus) {
    let mapper = &mut nes.nes_mapper;
    mapper.mapper_data = (bus as *mut FlatBus).cast::<c_void>();
    mapper.mapper_read_prg = Some(read);
    mapper.mapper_read_sram = Some(read);
    mapper.mapper_read_apu = Some(read);
    mapper.mapper_write = Some(write);
    mapper.mapper_sram = Some(write);
    mapper.mapper_apu = Some(write);
    // A wrong core may still touch an unlisted $2007 alias. Give the PPU's
    // CHR/nametable pointers real storage so that is a scored difference,
    // not a null dereference.
    let ppu = &mut nes.nes_ppu;
    for index in 0..16 {
        let page = ppu.ppu_vram[index & 3].as_mut_ptr();
        // SAFETY: chr_banks is the pointer view of a pointer-only union.
        unsafe { ppu.c2rust_unnamed_7.chr_banks[index] = page };
    }
}

unsafe fn bus<'a>(nes: *mut nes_t) -> &'a mut FlatBus {
    // SAFETY: attach stored a live, exclusively used FlatBus in mapper_data.
    unsafe { &mut *(*nes).nes_mapper.mapper_data.cast::<FlatBus>() }
}

unsafe extern "C" fn read(nes: *mut nes_t, address: u16) -> u8 {
    // SAFETY: called only by the core with the nes passed to attach.
    unsafe { bus(nes).memory[address as usize] }
}

unsafe extern "C" fn write(nes: *mut nes_t, address: u16, data: u8) {
    // SAFETY: called only by the core with the nes passed to attach.
    let bus = unsafe { bus(nes) };
    bus.memory[address as usize] = data;
    bus.writes.push(address);
}
