/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_8k};

pub const NES_OK: i32 = 0_i32;
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    let prg8k: u16 = (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
    nes_load_prgrom_8k(0_u8, 0_u16, nes);
    nes_load_prgrom_8k(1_u8, (prg8k as u32).wrapping_sub(3_u32) as u16, nes);
    nes_load_prgrom_8k(2_u8, (prg8k as u32).wrapping_sub(2_u32) as u16, nes);
    nes_load_prgrom_8k(3_u8, (prg8k as u32).wrapping_sub(1_u32) as u16, nes);
    if nes.nes_rom.chr_rom_size as i32 > 0_i32 {
        nes_load_chrrom_1k(0_u8, 0_u16, nes);
        nes_load_chrrom_1k(1_u8, 1_u16, nes);
        nes_load_chrrom_1k(2_u8, 2_u16, nes);
        nes_load_chrrom_1k(3_u8, 3_u16, nes);
        nes_load_chrrom_1k(4_u8, 0_u16, nes);
        nes_load_chrrom_1k(5_u8, 1_u16, nes);
        nes_load_chrrom_1k(6_u8, 0_u16, nes);
        nes_load_chrrom_1k(7_u8, 1_u16, nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(_nes: &mut nes, _address: u16, _data: u8) {}
pub(crate) unsafe fn nes_mapper_sram(nes: &mut nes, address: u16, data: u8) {
    let mut base: u16 = 0;
    match address as u32 & 0x3_u32 {
        0 => {
            if nes.nes_rom.chr_rom_size as i32 == 0_i32 {
                return;
            }
            base = ((data as i32 >> 2_u32) as u32).wrapping_mul(4_u32) as u16;
            nes_load_chrrom_1k(0_u8, base, nes);
            nes_load_chrrom_1k(1_u8, (base as u32).wrapping_add(1_u32) as u16, nes);
            nes_load_chrrom_1k(2_u8, (base as u32).wrapping_add(2_u32) as u16, nes);
            nes_load_chrrom_1k(3_u8, (base as u32).wrapping_add(3_u32) as u16, nes);
        }
        1 => {
            if nes.nes_rom.chr_rom_size as i32 == 0_i32 {
                return;
            }
            base = ((data as i32 >> 1_u32) as u32).wrapping_mul(2_u32) as u16;
            nes_load_chrrom_1k(4_u8, base, nes);
            nes_load_chrrom_1k(5_u8, (base as u32).wrapping_add(1_u32) as u16, nes);
        }
        2 => {
            if nes.nes_rom.chr_rom_size as i32 == 0_i32 {
                return;
            }
            base = ((data as i32 >> 1_u32) as u32).wrapping_mul(2_u32) as u16;
            nes_load_chrrom_1k(6_u8, base, nes);
            nes_load_chrrom_1k(7_u8, (base as u32).wrapping_add(1_u32) as u16, nes);
        }
        3 => {
            nes_load_prgrom_8k(0_u8, data as u16, nes);
        }
        _ => {}
    };
}
pub unsafe fn nes_mapper193_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M193Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M193Write);
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M193Sram);
    NES_OK
}
