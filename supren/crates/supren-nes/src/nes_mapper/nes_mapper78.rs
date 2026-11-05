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
pub struct Mapper78;
impl Mapper78 {
    fn is_holy_diver(&self, v: &MapperView<'_>) -> bool {
        v.rom.rom_crc == 0xba51ac6f_u32
            || v.rom.rom_crc == 0x564f7161_u32
            || v.rom.rom_crc == 0xe2ab58ba_u32
    }
}
impl MapperHooks for Mapper78 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        v.load_prgrom_16k(0_u8, 0_u16);
        v.load_prgrom_16k(1_u8, u16::from(v.rom.prg_rom_size).wrapping_sub(1));
        if v.rom.chr_rom_size > 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
        let mirror_type = if self.is_holy_diver(v) {
            NES_MIRROR_HORIZONTAL
        } else {
            NES_MIRROR_ONE_SCREEN0
        };
        v.screen_mirrors(mirror_type);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, mut data: u8) {
        data &= v
            .prg_bank_byte(((address >> 13) - 4) as usize, (address & 0x1fff) as usize)
            .unwrap_or(0xff);
        v.load_prgrom_16k(0_u8, u16::from(data & 0x7));
        if v.rom.chr_rom_size > 0 {
            v.load_chrrom_8k(0_u8, u16::from(data >> 4));
        }
        if self.is_holy_diver(v) {
            v.screen_mirrors(if data & 0x8 != 0 {
                NES_MIRROR_VERTICAL
            } else {
                NES_MIRROR_HORIZONTAL
            });
        } else {
            v.screen_mirrors(if data & 0x8 != 0 {
                NES_MIRROR_ONE_SCREEN1
            } else {
                NES_MIRROR_ONE_SCREEN0
            });
        };
    }
}
pub fn nes_mapper78_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
