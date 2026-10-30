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
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, _address: u16, data: u8) {
    if data as u32 & 0x80_u32 != 0 {
        nes_load_prgrom_16k(1_u8, (data as u32 & 0xf_u32) as u16, nes);
    }
    if data as u32 & 0x40_u32 != 0 && nes.nes_rom.chr_rom_size as i32 > 0_i32 {
        nes_load_chrrom_8k(0_u8, (data as u32 & 0xf_u32) as u16, nes);
    }
}
pub unsafe fn nes_mapper92_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M92Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M92Write);
    NES_OK
}
