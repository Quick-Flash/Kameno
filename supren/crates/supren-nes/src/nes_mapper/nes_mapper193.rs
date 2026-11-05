/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_8k};

pub const NES_OK: i32 = 0_i32;
pub(crate) fn nes_mapper_init(nes: &mut nes) {
    let prg8k: u16 = nes.nes_rom.prg_rom_size.wrapping_mul(2);
    nes_load_prgrom_8k(0_u8, 0_u16, nes);
    nes_load_prgrom_8k(1_u8, prg8k.wrapping_sub(3), nes);
    nes_load_prgrom_8k(2_u8, prg8k.wrapping_sub(2), nes);
    nes_load_prgrom_8k(3_u8, prg8k.wrapping_sub(1), nes);
    if nes.nes_rom.chr_rom_size > 0 {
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
pub(crate) fn nes_mapper_write(_nes: &mut nes, _address: u16, _data: u8) {}
pub(crate) fn nes_mapper_sram(nes: &mut nes, address: u16, data: u8) {
    let base: u16;
    match address & 0x3 {
        0 => {
            if nes.nes_rom.chr_rom_size == 0 {
                return;
            }
            base = (u16::from(data) >> 2).wrapping_mul(4);
            nes_load_chrrom_1k(0_u8, base, nes);
            nes_load_chrrom_1k(1_u8, base.wrapping_add(1), nes);
            nes_load_chrrom_1k(2_u8, base.wrapping_add(2), nes);
            nes_load_chrrom_1k(3_u8, base.wrapping_add(3), nes);
        }
        1 => {
            if nes.nes_rom.chr_rom_size == 0 {
                return;
            }
            base = (u16::from(data) >> 1).wrapping_mul(2);
            nes_load_chrrom_1k(4_u8, base, nes);
            nes_load_chrrom_1k(5_u8, base.wrapping_add(1), nes);
        }
        2 => {
            if nes.nes_rom.chr_rom_size == 0 {
                return;
            }
            base = (u16::from(data) >> 1).wrapping_mul(2);
            nes_load_chrrom_1k(6_u8, base, nes);
            nes_load_chrrom_1k(7_u8, base.wrapping_add(1), nes);
        }
        3 => {
            nes_load_prgrom_8k(0_u8, data as u16, nes);
        }
        _ => {}
    };
}
pub fn nes_mapper193_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M193Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M193Write);
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M193Sram);
    NES_OK
}
