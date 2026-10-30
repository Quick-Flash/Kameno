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
unsafe fn nes_mapper_apply(nes: &mut nes, addr: u16) {
    unsafe {
        let prg_bank: u16 =
            ((addr as i32 >> 2_i32) as u32 & 0x1f_u32 | (addr as u32 & 0x100_u32) >> 3_i32) as u16;
        let s_flag: u8 = (addr as u32 & 0x1_u32) as u8;
        let l_flag: u8 = ((addr as i32 >> 9_i32) as u32 & 0x1_u32) as u8;
        let prg_mode: u8 = ((addr as i32 >> 7_i32) as u32 & 0x1_u32) as u8;
        if prg_mode != 0 {
            if s_flag != 0 {
                nes_load_prgrom_32k(0_u8, ((prg_bank as u32 & 0xfe_u32) >> 1_i32) as u16, nes);
            } else {
                nes_load_prgrom_16k(0_u8, prg_bank, nes);
                nes_load_prgrom_16k(1_u8, prg_bank, nes);
            }
        } else {
            nes_load_prgrom_16k(
                0_u8,
                (if s_flag as i32 != 0 {
                    prg_bank as u32 & 0x3e_u32
                } else {
                    prg_bank as u32
                }) as u16,
                nes,
            );
            nes_load_prgrom_16k(
                1_u8,
                (if l_flag as i32 != 0 {
                    prg_bank as u32 | 0x7_u32
                } else {
                    prg_bank as u32 & 0x38_u32
                }) as u16,
                nes,
            );
        }
        if nes.nes_rom.four_screen as i32 == 0_i32 {
            nes_ppu_screen_mirrors(
                nes,
                (if addr as u32 & 0x2_u32 != 0 {
                    NES_MIRROR_HORIZONTAL as i32
                } else {
                    NES_MIRROR_VERTICAL as i32
                }) as u32,
            );
        }
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
        nes_mapper_apply(nes, 0x8000_u16);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, _data: u8) {
    unsafe {
        nes_mapper_apply(nes, address);
    }
}
pub unsafe fn nes_mapper227_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M227Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M227Write);
    NES_OK
}
