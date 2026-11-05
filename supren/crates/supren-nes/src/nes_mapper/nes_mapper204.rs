/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::Machine;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k};

pub const NES_OK: i32 = 0_i32;
pub(crate) fn nes_mapper_init(nes: &mut Machine) {
    nes_load_prgrom_16k(0_u8, 0_u16, nes);
    nes_load_prgrom_16k(1_u8, 0_u16, nes);
    if nes.rom.chr_rom_size > 0 {
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
    }
}
pub(crate) fn nes_mapper_write(nes: &mut Machine, address: u16, _data: u8) {
    let bank: u8 = ((address >> 1) & 0x3) as u8;
    if bank & 0x2 != 0 {
        nes_load_prgrom_16k(0_u8, bank as u16, nes);
        nes_load_prgrom_16k(1_u8, bank as u16, nes);
    } else {
        nes_load_prgrom_16k(0_u8, u16::from(bank & !1), nes);
        nes_load_prgrom_16k(1_u8, u16::from(bank | 1), nes);
    }
    if nes.rom.chr_rom_size > 0 {
        nes_load_chrrom_8k(0_u8, bank as u16, nes);
    }
}
pub fn nes_mapper204_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::M204Init);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::M204Write);
    NES_OK
}
