/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k, nes_load_prgrom_32k};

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
pub(crate) fn nes_mapper_init(nes: &mut nes) {
    nes_load_prgrom_32k(0_u8, 0_u16, nes);
    if nes.nes_rom.chr_rom_size > 0 {
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
    }
}
pub(crate) fn nes_mapper_write(nes: &mut nes, address: u16, _data: u8) {
    let prg: u16 = (address >> 6) & 0x7f;
    let chr: u8 = (address & 0x3f) as u8;
    if nes.nes_rom.four_screen == 0 {
        nes_ppu_screen_mirrors(
            nes,
            (if address & 0x4000 != 0 {
                NES_MIRROR_HORIZONTAL as i32
            } else {
                NES_MIRROR_VERTICAL as i32
            }) as u32,
        );
    }
    if address & 0x2000 != 0 {
        nes_load_prgrom_16k(0_u8, prg, nes);
        nes_load_prgrom_16k(1_u8, prg, nes);
    } else {
        nes_load_prgrom_32k(0_u8, prg >> 1, nes);
    }
    if nes.nes_rom.chr_rom_size > 0 {
        nes_load_chrrom_8k(0_u8, chr as u16, nes);
    }
}
pub fn nes_mapper225_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M225Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M225Write);
    NES_OK
}
