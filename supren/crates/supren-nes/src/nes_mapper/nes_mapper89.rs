/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

pub const NES_MIRROR_AUTO: u32 = 7;
pub const NES_MIRROR_COUNT: u32 = 6;
pub const NES_MIRROR_MAPPER: u32 = 5;
pub const NES_MIRROR_ONE_SCREEN1: u32 = 4;
pub const NES_MIRROR_ONE_SCREEN0: u32 = 3;
pub const NES_MIRROR_VERTICAL: u32 = 2;
pub const NES_MIRROR_HORIZONTAL: u32 = 1;
pub const NES_MIRROR_FOUR_SCREEN: u32 = 0;
pub const NES_OK: i32 = 0_i32;
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        nes_load_prgrom_16k(0_u8, 0_u16, nes);
        nes_load_prgrom_16k(1_u8, (nes.nes_rom.prg_rom_size as i32 - 1_i32) as u16, nes);
        if nes.nes_rom.chr_rom_size as i32 > 0_i32 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN0);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, _address: u16, data: u8) {
    unsafe {
        nes_load_prgrom_16k(0_u8, ((data as i32 >> 4_i32) as u32 & 0x7_u32) as u16, nes);
        if nes.nes_rom.chr_rom_size as i32 > 0_i32 {
            let chr_bank: u16 = (data as u32 & 0x7_u32 | (data as u32 & 0x80_u32) >> 4_u32) as u16;
            nes_load_chrrom_8k(0_u8, chr_bank, nes);
        }
        nes_ppu_screen_mirrors(
            nes,
            (if data as u32 & 0x8_u32 != 0 {
                NES_MIRROR_ONE_SCREEN1 as i32
            } else {
                NES_MIRROR_ONE_SCREEN0 as i32
            }) as u32,
        );
    }
}
pub unsafe fn nes_mapper89_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M89Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M89Write);
    NES_OK
}
