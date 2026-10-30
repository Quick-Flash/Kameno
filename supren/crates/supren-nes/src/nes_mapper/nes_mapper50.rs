/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_8k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper50_t {
    pub prg_bank: u8,
    pub prg_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper50_update_banks(nes: &mut nes) {
    unsafe {
        let state = *nes.nes_mapper.state.mapper50_ref();
        let last: u8 = (state.prg_bank_count as u32).wrapping_sub(1_u32) as u8;
        nes_load_prgrom_8k(
            0_u8,
            (state.prg_bank as i32 % state.prg_bank_count as i32) as u8 as u16,
            nes,
        );
        nes_load_prgrom_8k(
            1_u8,
            (8_u32).wrapping_rem(state.prg_bank_count as u32) as u16,
            nes,
        );
        nes_load_prgrom_8k(
            2_u8,
            (9_u32).wrapping_rem(state.prg_bank_count as u32) as u16,
            nes,
        );
        nes_load_prgrom_8k(3_u8, last as u16, nes);
        if nes.nes_rom.chr_rom_size as u32 == 0_u32 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        let mut prg_bank_count = (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8;
        if prg_bank_count as u32 == 0_u32 {
            prg_bank_count = 1_u8;
        }
        *nes.nes_mapper.state.mapper50() = mapper50_t {
            prg_bank: 0,
            prg_bank_count,
        };
        mapper50_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, _address: u16, data: u8) {
    unsafe {
        nes.nes_mapper.state.mapper50().prg_bank =
            ((data as u32 & 0x8_u32) >> 3_u32 | (data as u32 & 0x20_u32) >> 4_u32) as u8;
        mapper50_update_banks(nes);
    }
}
pub unsafe fn nes_mapper50_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M50Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M50Apu);
    NES_OK
}
