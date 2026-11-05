/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::Machine;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_8k};

pub const NES_OK: i32 = 0_i32;
pub(crate) fn nes_mapper_init(nes: &mut Machine) {
    nes_load_prgrom_8k(0_u8, 0_u16, nes);
    nes_load_prgrom_8k(1_u8, 1_u16, nes);
    nes_load_prgrom_8k(2_u8, 2_u16, nes);
    nes_load_prgrom_8k(3_u8, 3_u16, nes);
    if nes.rom.chr_rom_size > 0 {
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
    }
}
pub(crate) fn nes_mapper_apu(nes: &mut Machine, address: u16, data: u8) {
    if address & 0xf000 != 0x5000 {
        return;
    }
    nes_load_prgrom_8k(0_u8, u16::from(data & 0x7), nes);
}
pub fn nes_mapper179_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::M179Init);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::M179Apu);
    NES_OK
}
