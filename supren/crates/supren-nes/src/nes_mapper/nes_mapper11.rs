/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_32k};

pub const NES_OK: i32 = 0_i32;
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    let prg_bank_count32 = nes.nes_rom.prg_rom_size / 2;
    let last = prg_bank_count32.saturating_sub(1);
    nes_load_prgrom_32k(0_u8, last, nes);
    if nes.nes_rom.chr_rom_size != 0 {
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, _address: u16, data: u8) {
    let num_prg_banks = nes.nes_rom.prg_rom_size / 2;
    let num_chr_banks: u16 = nes.nes_rom.chr_rom_size;
    let prg = u16::from(data & 0x0f) % num_prg_banks.max(1);
    let chr = if num_chr_banks != 0 {
        u16::from((data >> 4) & 0x0f) % num_chr_banks
    } else {
        0
    };
    nes_load_prgrom_32k(0_u8, prg, nes);
    if num_chr_banks != 0 {
        nes_load_chrrom_8k(0_u8, chr, nes);
    }
}
pub unsafe fn nes_mapper11_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M11Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M11Write);
    NES_OK
}
