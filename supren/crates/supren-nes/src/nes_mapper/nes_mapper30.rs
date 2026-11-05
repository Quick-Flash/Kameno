/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

pub const NES_MIRROR_AUTO: u32 = 7;
pub const NES_MIRROR_COUNT: u32 = 6;
pub const NES_MIRROR_MAPPER: u32 = 5;
pub const NES_MIRROR_ONE_SCREEN1: u32 = 4;
pub const NES_MIRROR_ONE_SCREEN0: u32 = 3;
pub const NES_MIRROR_VERTICAL: u32 = 2;
pub const NES_MIRROR_HORIZONTAL: u32 = 1;
pub const NES_MIRROR_FOUR_SCREEN: u32 = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper30 {
    pub prg_bank: u8,
    pub chr_bank: u8,
    pub mirror: u8,
    pub prg_bank_count: u8,
}
pub const CHR_ROM_UNIT_SIZE: usize = 0x2000;
pub const NES_OK: i32 = 0_i32;
pub const MAPPER30_CHR_RAM_SIZE: usize = CHR_ROM_UNIT_SIZE * 4;
pub const MAPPER30_CHR_BANK_SIZE: usize = CHR_ROM_UNIT_SIZE;
pub const MAPPER30_CHR_BANKS: usize = MAPPER30_CHR_RAM_SIZE / MAPPER30_CHR_BANK_SIZE;
impl Mapper30 {
    fn map_chr_ram(&self, v: &mut MapperView<'_>, bank: u8) {
        let bank = usize::from(bank % MAPPER30_CHR_BANKS as u8);
        for i in 0..8 {
            v.chr_offsets[i] = (1024 * (bank * 8 + i)) as u32;
            v.ppu.banks.pattern[i] = crate::nes::PpuPatternBank::Delegated;
        }
    }
    fn update_banks(&self, v: &mut MapperView<'_>) {
        let prg16 = (self.prg_bank_count / 2).max(1);
        v.load_prgrom_16k(0_u8, u16::from(self.prg_bank) % u16::from(prg16));
        v.load_prgrom_16k(1_u8, u16::from(prg16.wrapping_sub(1)));
        if v.rom.chr_rom_size == 0 {
            self.map_chr_ram(v, self.chr_bank);
        } else {
            v.load_chrrom_8k(0_u8, self.chr_bank as u16);
        }
        if v.rom.four_screen == 0 {
            v.screen_mirrors(if self.mirror != 0 {
                NES_MIRROR_ONE_SCREEN1
            } else {
                NES_MIRROR_ONE_SCREEN0
            });
        }
    }
}
impl MapperHooks for Mapper30 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper30 {
            prg_bank: 0,
            chr_bank: 0,
            mirror: 0,
            prg_bank_count: v.rom.prg_rom_size.wrapping_mul(2) as u8,
        };
        self.update_banks(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, _address: u16, data: u8) {
        self.prg_bank = data & 0x1f;
        self.chr_bank = (data >> 5) & 0x3;
        self.mirror = data >> 7;
        self.update_banks(v);
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.update_banks(v);
    }
}
pub fn nes_mapper30_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
