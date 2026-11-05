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
pub const NES_OK: i32 = 0_i32;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper58;
impl Mapper58 {
    fn nes_mapper_apply(&self, v: &mut MapperView<'_>, address: u16) {
        let prg_bank: u8 = (address & 0x7) as u8;
        if address & 0x40 != 0 {
            v.load_prgrom_16k(0_u8, prg_bank as u16);
            v.load_prgrom_16k(1_u8, prg_bank as u16);
        } else {
            v.load_prgrom_32k(0_u8, u16::from((prg_bank & 0x6) >> 1));
        }
        if v.rom.chr_rom_size > 0 {
            v.load_chrrom_8k(0_u8, (address >> 3) & 0x7);
        }
        if v.rom.four_screen == 0 {
            v.screen_mirrors(if address & 0x80 != 0 {
                NES_MIRROR_HORIZONTAL
            } else {
                NES_MIRROR_VERTICAL
            });
        }
    }
}
impl MapperHooks for Mapper58 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        v.load_prgrom_16k(0_u8, 0_u16);
        v.load_prgrom_16k(1_u8, 1_u16);
        if v.rom.chr_rom_size > 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
    }

    fn sram(&mut self, v: &mut MapperView<'_>, address: u16, _data: u8) {
        self.nes_mapper_apply(v, address);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, _data: u8) {
        self.nes_mapper_apply(v, address);
    }
}
pub fn nes_mapper58_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
