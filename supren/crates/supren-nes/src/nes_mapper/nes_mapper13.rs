/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper13 {
    pub chr_bank: u8,
}
pub const CHR_ROM_UNIT_SIZE: usize = 0x2000;
pub const NES_OK: i32 = 0_i32;
pub const MAPPER13_CHR_RAM_SIZE: usize = CHR_ROM_UNIT_SIZE * 2;
pub const MAPPER13_CHR_BANK_SIZE: usize = 0x1000;
pub const MAPPER13_CHR_RAM_4K_BANKS: usize =
    MAPPER13_CHR_RAM_SIZE.wrapping_div(MAPPER13_CHR_BANK_SIZE);
impl Mapper13 {
    fn map_chr_ram(&self, v: &mut MapperView<'_>, mut bank: u8) {
        bank %= MAPPER13_CHR_RAM_4K_BANKS as u8;
        for i in 0..4_usize {
            v.chr_offsets[i] = (1024 * i) as u32;
            v.chr_offsets[4 + i] = (1024 * (usize::from(bank) * 4 + i)) as u32;
            v.ppu.banks.pattern[i] = crate::nes::PpuPatternBank::Delegated;
            v.ppu.banks.pattern[4 + i] = crate::nes::PpuPatternBank::Delegated;
        }
    }
    fn select_chr(&self, v: &mut MapperView<'_>, mut bank: u8) {
        bank &= 0x03;
        if v.rom.chr_rom_size != 0 {
            v.load_chrrom_4k(0, 0);
            v.load_chrrom_4k(1, u16::from(bank));
        } else {
            self.map_chr_ram(v, bank);
        }
    }
}
impl MapperHooks for Mapper13 {
    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.select_chr(v, self.chr_bank);
    }

    fn init(&mut self, v: &mut MapperView<'_>) {
        v.load_prgrom_32k(0, 0);
        self.select_chr(v, 0_u8);
    }

    fn write(&mut self, v: &mut MapperView<'_>, _address: u16, data: u8) {
        self.select_chr(v, data);
        self.chr_bank = data;
    }
}
pub fn nes_mapper13_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
