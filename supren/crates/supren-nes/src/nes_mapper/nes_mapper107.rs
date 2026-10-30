/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_32k};

pub const NES_OK: i32 = 0_i32;
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    let has_chr_rom = nes.nes_rom.chr_rom_size > 0;
    nes_load_prgrom_32k(0_u8, 0_u16, nes);
    if has_chr_rom {
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, _address: u16, data: u8) {
    let has_chr_rom = nes.nes_rom.chr_rom_size > 0;
    nes_load_prgrom_32k(0_u8, (data as u32 & 0x3_u32) as u16, nes);
    if has_chr_rom {
        nes_load_chrrom_8k(0_u8, u16::from((data >> 2) & 0x3), nes);
    }
}
pub unsafe fn nes_mapper107_init(nes: &mut nes) -> i32 {
    let core = nes;
    core.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M107Init);
    core.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M107Write);
    NES_OK
}
