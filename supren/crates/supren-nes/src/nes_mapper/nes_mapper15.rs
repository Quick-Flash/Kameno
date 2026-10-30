/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_8k, nes_load_prgrom_16k};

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
unsafe fn mapper15_apply(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        let b = data & 0x3f;
        let s = data >> 7;
        let m = (data >> 6) & 1;
        match address & 3 {
            0 => {
                nes_load_prgrom_16k(0_u8, u16::from(b), nes);
                nes_load_prgrom_16k(1_u8, u16::from(b).wrapping_add(1), nes);
            }
            1 => {
                nes_load_prgrom_16k(0_u8, u16::from(b), nes);
                nes_load_prgrom_16k(1_u8, u16::from(b | 7), nes);
            }
            2 => {
                let bank8 = u16::from(b).wrapping_mul(2).wrapping_add(u16::from(s));
                nes_load_prgrom_8k(0_u8, bank8, nes);
                nes_load_prgrom_8k(1_u8, bank8, nes);
                nes_load_prgrom_8k(2_u8, bank8, nes);
                nes_load_prgrom_8k(3_u8, bank8, nes);
            }
            _ => {
                nes_load_prgrom_16k(0_u8, u16::from(b), nes);
                nes_load_prgrom_16k(1_u8, u16::from(b), nes);
            }
        }
        nes_ppu_screen_mirrors(
            nes,
            if m != 0 {
                NES_MIRROR_HORIZONTAL
            } else {
                NES_MIRROR_VERTICAL
            },
        );
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    nes_load_prgrom_16k(0_u8, 0_u16, nes);
    nes_load_prgrom_16k(1_u8, 1_u16, nes);
    nes_load_chrrom_8k(0_u8, 0_u16, nes);
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        mapper15_apply(nes, address, data);
    }
}
pub unsafe fn nes_mapper15_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M15Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M15Write);
    NES_OK
}
