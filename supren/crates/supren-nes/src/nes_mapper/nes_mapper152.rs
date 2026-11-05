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
pub struct Mapper152;
impl MapperHooks for Mapper152 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        v.load_prgrom_16k(0_u8, 0_u16);
        v.load_prgrom_16k(1_u8, v.rom.prg_rom_size.wrapping_sub(1));
        if v.rom.chr_rom_size > 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
    }

    fn write(&mut self, v: &mut MapperView<'_>, _address: u16, data: u8) {
        v.load_prgrom_16k(0_u8, u16::from((data >> 4) & 0x7));
        if v.rom.chr_rom_size > 0 {
            v.load_chrrom_8k(0_u8, u16::from(data & 0xf));
        }
        if v.rom.four_screen == 0 {
            v.screen_mirrors(
                (if data & 0x80 != 0 {
                    NES_MIRROR_ONE_SCREEN1 as i32
                } else {
                    NES_MIRROR_ONE_SCREEN0 as i32
                }) as u32,
            );
        }
    }
}
pub fn nes_mapper152_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
