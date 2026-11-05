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
pub struct Mapper228;
impl MapperHooks for Mapper228 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        v.load_prgrom_16k(0_u8, 0_u16);
        v.load_prgrom_16k(1_u8, 1_u16);
        if v.rom.chr_rom_size != 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
        v.screen_mirrors(NES_MIRROR_VERTICAL);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        let areg: u16 = address;
        let prg_count: u16 = v.rom.prg_rom_size;
        let mut page = (areg >> 7) & 0x3f;
        if page & 0x30 == 0x30 {
            page -= 0x10;
        }
        let a6 = (areg >> 6) & 1;
        let a5 = (areg >> 5) & 1;
        let prgl = (page << 1) + (a6 & a5);
        let prgh = prgl + (a5 ^ 1);
        v.load_prgrom_16k(0, prgl % prg_count);
        v.load_prgrom_16k(1, prgh % prg_count);
        if v.rom.chr_rom_size != 0 {
            let chr = (u16::from(data) & 0x3) | ((areg & 0xf) << 2);
            v.load_chrrom_8k(0, chr % v.rom.chr_rom_size);
        }
        if v.rom.four_screen == 0 {
            let mirror_h = areg >> 13 & 1;
            v.screen_mirrors(if mirror_h != 0 {
                NES_MIRROR_HORIZONTAL
            } else {
                NES_MIRROR_VERTICAL
            });
        }
    }
}
pub fn nes_mapper228_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
