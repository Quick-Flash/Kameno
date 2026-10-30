/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_prg_bank_byte;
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
fn mapper78_is_holy_diver(nes: &nes) -> bool {
    nes.nes_rom.rom_crc == 0xba51ac6f_u32
        || nes.nes_rom.rom_crc == 0x564f7161_u32
        || nes.nes_rom.rom_crc == 0xe2ab58ba_u32
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        nes_load_prgrom_16k(0_u8, 0_u16, nes);
        nes_load_prgrom_16k(
            1_u8,
            u16::from(nes.nes_rom.prg_rom_size).wrapping_sub(1),
            nes,
        );
        if nes.nes_rom.chr_rom_size > 0 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        let mirror_type = if mapper78_is_holy_diver(nes) {
            NES_MIRROR_HORIZONTAL
        } else {
            NES_MIRROR_ONE_SCREEN0
        };
        nes_ppu_screen_mirrors(nes, mirror_type);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, mut data: u8) {
    unsafe {
        data &= nes_prg_bank_byte(
            nes,
            ((address >> 13) - 4) as usize,
            (address & 0x1fff) as usize,
        )
        .unwrap_or(0xff);
        nes_load_prgrom_16k(0_u8, u16::from(data & 0x7), nes);
        if nes.nes_rom.chr_rom_size > 0 {
            nes_load_chrrom_8k(0_u8, u16::from(data >> 4), nes);
        }
        if mapper78_is_holy_diver(nes) {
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
}
pub unsafe fn nes_mapper78_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M78Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M78Write);
    NES_OK
}
