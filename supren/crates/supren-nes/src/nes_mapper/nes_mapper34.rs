/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_4k, nes_load_chrrom_8k, nes_load_prgrom_32k};

pub const NES_OK: i32 = 0_i32;
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    nes_load_prgrom_32k(0_u8, 0_u16, nes);
    nes_load_chrrom_8k(0_u8, 0_u16, nes);
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, _address: u16, data: u8) {
    nes_load_prgrom_32k(0_u8, u16::from(data & 0x03), nes);
}
pub(crate) unsafe fn nes_mapper_sram(nes: &mut nes, address: u16, data: u8) {
    match address {
        32765 => {
            nes_load_prgrom_32k(0_u8, u16::from(data & 1), nes);
        }
        32766 => {
            nes_load_chrrom_4k(0_u8, u16::from(data & 0x0f), nes);
        }
        32767 => {
            nes_load_chrrom_4k(1_u8, u16::from(data & 0x0f), nes);
        }
        _ => {}
    };
}
pub unsafe fn nes_mapper34_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M34Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M34Write);
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M34Sram);
    NES_OK
}
