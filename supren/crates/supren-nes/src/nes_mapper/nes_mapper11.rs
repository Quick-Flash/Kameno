/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_32k};

pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    let prg_bank_count32 = (*nes).nes_rom.prg_rom_size / 2;
    let last = prg_bank_count32.saturating_sub(1);
    nes_load_prgrom_32k(nes, 0_u8, last);
    if (*nes).nes_rom.chr_rom_size != 0 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let num_prg_banks = (*nes).nes_rom.prg_rom_size / 2;
    let num_chr_banks: u16 = (*nes).nes_rom.chr_rom_size;
    let prg = u16::from(data & 0x0f) % num_prg_banks.max(1);
    let chr = if num_chr_banks != 0 {
        u16::from((data >> 4) & 0x0f) % num_chr_banks
    } else {
        0
    };
    nes_load_prgrom_32k(nes, 0_u8, prg);
    if num_chr_banks != 0 {
        nes_load_chrrom_8k(nes, 0_u8, chr);
    }
}
pub unsafe fn nes_mapper11_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
