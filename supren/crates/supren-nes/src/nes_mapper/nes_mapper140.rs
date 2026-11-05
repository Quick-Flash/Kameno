/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::Machine;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_32k};

pub const NES_OK: i32 = 0_i32;
pub(crate) fn nes_mapper_init(nes: &mut Machine) {
    nes_load_prgrom_32k(0_u8, 0_u16, nes);
    if nes.rom.chr_rom_size > 0 {
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
    }
}
pub(crate) fn nes_mapper_sram(nes: &mut Machine, _address: u16, data: u8) {
    nes_load_prgrom_32k(0_u8, u16::from((data >> 4) & 0xf), nes);
    if nes.rom.chr_rom_size > 0 {
        nes_load_chrrom_8k(0_u8, u16::from(data & 0xf), nes);
    }
}
pub fn nes_mapper140_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::M140Init);
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::M140Sram);
    NES_OK
}
