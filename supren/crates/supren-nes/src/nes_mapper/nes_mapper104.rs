/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper104_t {
    pub outer: u8,
    pub inner: u8,
    pub prg_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper104_update_banks(nes: &mut nes) {
    unsafe {
        let m = nes.nes_mapper.state.mapper104_ref();
        let mut prg16: u8 = (m.prg_bank_count as u32).wrapping_div(2_u32) as u8;
        if prg16 as u32 == 0_u32 {
            prg16 = 1_u8;
        }
        let base: u8 = ((m.outer as u32 & 0x7_u32) << 2_u32) as u8;
        let bank0: u8 = (base as u32 | m.inner as u32 & 0x3_u32).wrapping_rem(prg16 as u32) as u8;
        let bank1: u8 = (base as u32 | 0x3_u32).wrapping_rem(prg16 as u32) as u8;
        nes_load_prgrom_16k(0_u8, bank0 as u16, nes);
        nes_load_prgrom_16k(1_u8, bank1 as u16, nes);
        if nes.nes_rom.chr_rom_size as u32 == 0_u32 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper104() = mapper104_t {
            outer: 0,
            inner: 0,
            prg_bank_count: (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8,
        };
        mapper104_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if address as u32 == 0x5000_u32 {
            nes.nes_mapper.state.mapper104().outer = (data >> 4) & 0x7;
            mapper104_update_banks(nes);
        }
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, _address: u16, data: u8) {
    unsafe {
        nes.nes_mapper.state.mapper104().inner = (data as u32 & 0x3_u32) as u8;
        mapper104_update_banks(nes);
    }
}
pub unsafe fn nes_mapper104_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M104Init);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M104Apu);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M104Write);
    NES_OK
}
