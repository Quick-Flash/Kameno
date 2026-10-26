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
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    nes_load_prgrom_16k(nes, 0_u8, 0_u16);
    nes_load_prgrom_16k(nes, 1_u8, 1_u16);
    if (*nes).nes_rom.chr_rom_size > 0 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    if (*nes).nes_rom.four_screen == 0 {
        nes_ppu_screen_mirrors(
            nes,
            if address & 0x10 != 0 {
                NES_MIRROR_HORIZONTAL
            } else {
                NES_MIRROR_VERTICAL
            },
        );
    }
    if address as u32 & 0x8_u32 != 0 {
        nes_load_prgrom_32k(nes, 0_u8, (address >> 1) & 0x7);
    } else {
        let mut b: u16 = (address as u32 & 0xf_u32) as u16;
        nes_load_prgrom_16k(nes, 0_u8, b);
        nes_load_prgrom_16k(nes, 1_u8, b);
    };
}
pub unsafe fn nes_mapper61_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
