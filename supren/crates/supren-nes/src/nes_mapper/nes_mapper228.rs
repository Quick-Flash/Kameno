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
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    nes_load_prgrom_16k(nes, 0_u8, 0_u16);
    nes_load_prgrom_16k(nes, 1_u8, 1_u16);
    if (*nes).nes_rom.chr_rom_size != 0 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut areg: u16 = address;
    let mut prg_count: u16 = (*nes).nes_rom.prg_rom_size;
    let mut page = (areg >> 7) & 0x3f;
    if page & 0x30 == 0x30 {
        page -= 0x10;
    }
    let a6 = (areg >> 6) & 1;
    let a5 = (areg >> 5) & 1;
    let prgl = (page << 1) + (a6 & a5);
    let prgh = prgl + (a5 ^ 1);
    nes_load_prgrom_16k(nes, 0, prgl % prg_count);
    nes_load_prgrom_16k(nes, 1, prgh % prg_count);
    if (*nes).nes_rom.chr_rom_size != 0 {
        let chr = (u16::from(data) & 0x3) | ((areg & 0xf) << 2);
        nes_load_chrrom_8k(nes, 0, chr % (*nes).nes_rom.chr_rom_size);
    }
    if (*nes).nes_rom.four_screen == 0 {
        let mirror_h = areg >> 13 & 1;
        nes_ppu_screen_mirrors(
            nes,
            if mirror_h != 0 {
                NES_MIRROR_HORIZONTAL
            } else {
                NES_MIRROR_VERTICAL
            },
        );
    }
}
pub unsafe fn nes_mapper228_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
