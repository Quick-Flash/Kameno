/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::Machine;
use crate::nes_mapper::{nes_load_chrrom_4k, nes_load_prgrom_32k};

pub const NES_OK: i32 = 0_i32;
pub(crate) fn nes_mapper_init(nes: &mut Machine) {
    nes_load_prgrom_32k(0_u8, 0_u16, nes);
    if nes.rom.chr_rom_size > 0 {
        nes_load_chrrom_4k(0_u8, 0_u16, nes);
        nes_load_chrrom_4k(1_u8, 0_u16, nes);
    }
}
pub(crate) fn nes_mapper_sram(nes: &mut Machine, _address: u16, data: u8) {
    if nes.rom.chr_rom_size > 0 {
        nes_load_chrrom_4k(0_u8, u16::from(data & 0x7), nes);
        nes_load_chrrom_4k(1_u8, u16::from((data >> 4) & 0x7), nes);
    }
}
pub fn nes_mapper184_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::M184Init);
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::M184Sram);
    NES_OK
}
