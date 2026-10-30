/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_4k, nes_load_prgrom_32k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper13_state_t {
    pub chr_bank: u8,
    pub chr_ram: [u8; MAPPER13_CHR_RAM_SIZE],
}
pub const CHR_ROM_UNIT_SIZE: usize = 0x2000;
pub const NES_OK: i32 = 0_i32;
pub const MAPPER13_CHR_RAM_SIZE: usize = CHR_ROM_UNIT_SIZE * 2;
pub const MAPPER13_CHR_BANK_SIZE: usize = 0x1000;
pub const MAPPER13_CHR_RAM_4K_BANKS: usize =
    MAPPER13_CHR_RAM_SIZE.wrapping_div(MAPPER13_CHR_BANK_SIZE);
fn mapper13_map_chr_ram(nes: &mut nes, mut bank: u8) {
    bank %= MAPPER13_CHR_RAM_4K_BANKS as u8;
    for i in 0..4_usize {
        nes.chr_offsets[i] = (1024 * i) as u32;
        nes.chr_offsets[4 + i] = (1024 * (usize::from(bank) * 4 + i)) as u32;
        nes.nes_ppu.banks.pattern[i] = crate::nes::PpuPatternBank::Delegated;
        nes.nes_ppu.banks.pattern[4 + i] = crate::nes::PpuPatternBank::Delegated;
    }
}
fn mapper13_select_chr(nes: &mut nes, mut bank: u8) {
    bank &= 0x03;
    if nes.nes_rom.chr_rom_size != 0 {
        nes_load_chrrom_4k(0, 0, nes);
        nes_load_chrrom_4k(1, u16::from(bank), nes);
    } else {
        mapper13_map_chr_ram(nes, bank);
    }
}
pub(crate) unsafe fn mapper13_state_reapply(nes: &mut nes) {
    unsafe {
        mapper13_select_chr(nes, nes.nes_mapper.state.mapper13_ref().chr_bank);
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    nes_load_prgrom_32k(0, 0, nes);
    mapper13_select_chr(nes, 0_u8);
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, _address: u16, data: u8) {
    unsafe {
        mapper13_select_chr(nes, data);
        nes.nes_mapper.state.mapper13().chr_bank = data;
    }
}
pub unsafe fn nes_mapper13_init(nes: &mut nes) -> i32 {
    unsafe {
        nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M13Init);
        *nes.nes_mapper.state.mapper13() = mapper13_state_t {
            chr_bank: 0,
            chr_ram: [0; MAPPER13_CHR_RAM_SIZE],
        };
        nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M13StateReapply);
        nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M13Write);
        NES_OK
    }
}
