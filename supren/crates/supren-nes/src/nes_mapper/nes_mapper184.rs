/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_4k, nes_load_prgrom_32k};

pub const NES_OK: i32 = 0_i32;
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    nes_load_prgrom_32k(0_u8, 0_u16, nes);
    if nes.nes_rom.chr_rom_size as i32 > 0_i32 {
        nes_load_chrrom_4k(0_u8, 0_u16, nes);
        nes_load_chrrom_4k(1_u8, 0_u16, nes);
    }
}
pub(crate) unsafe fn nes_mapper_sram(nes: &mut nes, _address: u16, data: u8) {
    if nes.nes_rom.chr_rom_size as i32 > 0_i32 {
        nes_load_chrrom_4k(0_u8, (data as u32 & 0x7_u32) as u8 as u16, nes);
        nes_load_chrrom_4k(
            1_u8,
            ((data as i32 >> 4_i32) as u32 & 0x7_u32) as u8 as u16,
            nes,
        );
    }
}
pub unsafe fn nes_mapper184_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M184Init);
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M184Sram);
    NES_OK
}
