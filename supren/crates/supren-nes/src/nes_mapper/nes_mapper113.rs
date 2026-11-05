/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::Machine;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_32k};

pub const NES_OK: i32 = 0_i32;
pub(crate) fn nes_mapper_init(nes: &mut Machine) {
    nes_load_prgrom_32k(0_u8, 0_u16, nes);
    nes_load_chrrom_8k(0_u8, 0_u16, nes);
}
pub(crate) fn nes_mapper_apu_write(nes: &mut Machine, address: u16, data: u8) {
    if (0x4020..=0x5fff).contains(&address) {
        let prg: u8 = (data >> 2) & 0x3;
        let chr: u8 = ((data & 0x80) >> 1) | (data & 0x3f);
        nes_load_prgrom_32k(0_u8, prg as u16, nes);
        nes_load_chrrom_8k(0_u8, chr as u16, nes);
    }
}
pub fn nes_mapper113_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::M113Init);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::M113ApuWrite);
    NES_OK
}
