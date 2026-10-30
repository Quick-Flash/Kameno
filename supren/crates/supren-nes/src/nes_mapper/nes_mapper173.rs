/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_32k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper173_t {
    pub regs: [u8; 4],
    pub reg_sel: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper173_update_banks(nes: &mut nes) {
    unsafe {
        let state = *nes.nes_mapper.state.mapper173_ref();
        let mut prg32: u8 = (state.prg_bank_count as u32).wrapping_div(4_u32) as u8;
        let mut chr8: u8 = (state.chr_bank_count as u32).wrapping_div(8_u32) as u8;
        if prg32 as u32 == 0_u32 {
            prg32 = 1_u8;
        }
        if chr8 as u32 == 0_u32 {
            chr8 = 1_u8;
        }
        nes_load_prgrom_32k(
            0_u8,
            ((state.regs[1_usize] as i32 >> 2_u32) % prg32 as i32) as u16,
            nes,
        );
        nes_load_chrrom_8k(
            0_u8,
            ((state.regs[0_usize] as i32 >> 2_u32) % chr8 as i32) as u8 as u16,
            nes,
        );
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper173() = mapper173_t {
            regs: [0; 4],
            reg_sel: 0,
            prg_bank_count: (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8,
            chr_bank_count: (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8,
        };
        mapper173_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if address as u32 & 0xff_u32 == 0_u32 {
            nes.nes_mapper.state.mapper173().reg_sel = (data as u32 & 0x3_u32) as u8;
        } else if address as u32 & 0xff_u32 == 0x1_u32 {
            let d: u8 = (data as i32 >> 1_u32 | (data as i32) << 7_u32) as u8;
            let reg_sel = nes.nes_mapper.state.mapper173_ref().reg_sel;
            nes.nes_mapper.state.mapper173().regs[reg_sel as usize] = d;
            mapper173_update_banks(nes);
        }
    }
}
pub(crate) unsafe fn nes_mapper_read_apu(nes: &mut nes, _address: u16) -> u8 {
    unsafe {
        let d: u8 = nes.nes_mapper.state.mapper173_ref().regs[0_usize];
        ((d as i32) << 1_u32 | d as i32 >> 7_u32) as u8
    }
}
pub unsafe fn nes_mapper173_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M173Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M173Apu);
    nes.nes_mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::M173ReadApu);
    NES_OK
}
