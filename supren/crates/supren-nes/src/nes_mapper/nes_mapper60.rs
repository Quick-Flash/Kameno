/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k, nes_load_prgrom_32k};

pub const NES_OK: i32 = 0_i32;
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    nes_load_prgrom_16k(0_u8, 0_u16, nes);
    nes_load_prgrom_16k(
        1_u8,
        u16::from(nes.nes_rom.prg_rom_size).wrapping_sub(1),
        nes,
    );
    if nes.nes_rom.chr_rom_size > 0 {
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, _data: u8) {
    let bank: u8 = (address as u32 & 0x7_u32) as u8;
    if address as u32 & 0x8_u32 != 0 {
        nes_load_prgrom_32k(0_u8, bank as u16, nes);
    } else {
        nes_load_prgrom_16k(0_u8, bank as u16, nes);
        nes_load_prgrom_16k(
            1_u8,
            u16::from(nes.nes_rom.prg_rom_size).wrapping_sub(1),
            nes,
        );
    }
    if nes.nes_rom.chr_rom_size > 0 {
        nes_load_chrrom_8k(0_u8, bank as u16, nes);
    }
}
pub unsafe fn nes_mapper60_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M60Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M60Write);
    NES_OK
}
