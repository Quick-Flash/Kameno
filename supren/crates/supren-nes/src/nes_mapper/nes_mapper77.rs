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
pub struct Mapper77 {
    pub latch: u8,
}
pub const NES_OK: i32 = 0_i32;
pub const MAPPER77_CHR_PAGE_SIZE: u32 = 0x800_u32;
impl Mapper77 {
    fn map_chr_ram(&self, v: &mut MapperView<'_>) {
        let mut page: u8 = 0_u8;
        while page < 3 {
            let slot: u8 = page.wrapping_add(1).wrapping_mul(2);
            let offset = u32::from(page) * MAPPER77_CHR_PAGE_SIZE;
            v.chr_offsets[slot as usize] = offset;
            v.ppu.banks.pattern[slot as usize] = crate::nes::PpuPatternBank::Delegated;
            v.chr_offsets[(slot + 1) as usize] = offset + 0x400;
            v.ppu.banks.pattern[(slot + 1) as usize] = crate::nes::PpuPatternBank::Delegated;
            page = page.wrapping_add(1);
        }
    }
    fn sync(&self, v: &mut MapperView<'_>) {
        v.load_prgrom_32k(0_u8, u16::from(self.latch & 0xf));
        if v.rom.chr_rom_size > 0 {
            let chr_bank: u16 = u16::from(self.latch >> 4).wrapping_mul(2);
            v.load_chrrom_1k(0_u8, chr_bank);
            v.load_chrrom_1k(1_u8, chr_bank.wrapping_add(1));
        } else {
            v.chr_offsets[0] = 0;
            v.ppu.banks.pattern[0] = crate::nes::PpuPatternBank::Delegated;
            v.chr_offsets[1] = 0x400;
            v.ppu.banks.pattern[1] = crate::nes::PpuPatternBank::Delegated;
        }
        self.map_chr_ram(v);
    }
}
impl MapperHooks for Mapper77 {
    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.sync(v);
        v.screen_mirrors(NES_MIRROR_FOUR_SCREEN);
    }

    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper77 { latch: 0 };
        self.sync(v);
        v.screen_mirrors(NES_MIRROR_FOUR_SCREEN);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, mut data: u8) {
        if let Some(byte) =
            v.prg_bank_byte(((address >> 13) - 4) as usize, (address & 0x1fff) as usize)
        {
            data &= byte;
        }
        self.latch = data;
        self.sync(v);
    }
}
pub fn nes_mapper77_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
