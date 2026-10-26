/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k, nes_load_prgrom_32k};

pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    nes_load_prgrom_16k(nes, 0_u8, 0_u16);
    nes_load_prgrom_16k(
        nes,
        1_u8,
        u16::from((*nes).nes_rom.prg_rom_size).wrapping_sub(1),
    );
    if (*nes).nes_rom.chr_rom_size > 0 {
        nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    }
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut bank: u8 = (address as u32 & 0x7_u32) as u8;
    if address as u32 & 0x8_u32 != 0 {
        nes_load_prgrom_32k(nes, 0_u8, bank as u16);
    } else {
        nes_load_prgrom_16k(nes, 0_u8, bank as u16);
        nes_load_prgrom_16k(
            nes,
            1_u8,
            u16::from((*nes).nes_rom.prg_rom_size).wrapping_sub(1),
        );
    }
    if (*nes).nes_rom.chr_rom_size > 0 {
        nes_load_chrrom_8k(nes, 0_u8, bank as u16);
    }
}
pub unsafe fn nes_mapper60_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
