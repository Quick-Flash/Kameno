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
unsafe fn mapper78_is_holy_diver(mut nes: *mut nes) -> u8 {
    ((*nes).nes_rom.rom_crc == 0xba51ac6f_u32
        || (*nes).nes_rom.rom_crc == 0x564f7161_u32
        || (*nes).nes_rom.rom_crc == 0xe2ab58ba_u32) as u8
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    nes_load_prgrom_16k(nes, 0_u8, 0_u16);
    nes_load_prgrom_16k(
        nes,
        1_u8,
        u16::from((*nes).nes_rom.prg_rom_size).wrapping_sub(1),
    );
    if (*nes).nes_rom.chr_rom_size > 0 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
    nes_ppu_screen_mirrors(
        nes,
        if mapper78_is_holy_diver(nes) != 0 {
            NES_MIRROR_HORIZONTAL
        } else {
            NES_MIRROR_ONE_SCREEN0
        },
    );
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let bank = (*nes).nes_cpu.prg_banks[((address >> 13) - 4) as usize];
    data &= *bank.add((address & 0x1fff) as usize);
    nes_load_prgrom_16k(nes, 0_u8, u16::from(data & 0x7));
    if (*nes).nes_rom.chr_rom_size > 0 {
        nes_load_chrrom_8k(nes, 0_u8, u16::from(data >> 4));
    }
    if mapper78_is_holy_diver(nes) != 0 {
        nes_ppu_screen_mirrors(
            nes,
            if data & 0x8 != 0 {
                NES_MIRROR_VERTICAL
            } else {
                NES_MIRROR_HORIZONTAL
            },
        );
    } else {
        nes_ppu_screen_mirrors(
            nes,
            if data & 0x8 != 0 {
                NES_MIRROR_ONE_SCREEN1
            } else {
                NES_MIRROR_ONE_SCREEN0
            },
        );
    };
}
pub unsafe fn nes_mapper78_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
