/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k};

pub const NES_OK: i32 = 0_i32;
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    nes_load_prgrom_16k(0_u8, 0_u16, nes);
    nes_load_prgrom_16k(1_u8, 0_u16, nes);
    if nes.nes_rom.chr_rom_size as i32 > 0_i32 {
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, _data: u8) {
    let bank: u8 = ((address as i32 >> 1_i32) as u32 & 0x3_u32) as u8;
    if bank as u32 & 0x2_u32 != 0 {
        nes_load_prgrom_16k(0_u8, bank as u16, nes);
        nes_load_prgrom_16k(1_u8, bank as u16, nes);
    } else {
        nes_load_prgrom_16k(0_u8, (bank as u32 & !(1_u32)) as u8 as u16, nes);
        nes_load_prgrom_16k(1_u8, (bank as u32 | 1_u32) as u8 as u16, nes);
    }
    if nes.nes_rom.chr_rom_size as i32 > 0_i32 {
        nes_load_chrrom_8k(0_u8, bank as u16, nes);
    }
}
pub unsafe fn nes_mapper204_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M204Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M204Write);
    NES_OK
}
