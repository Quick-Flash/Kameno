/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_8k};

pub const NES_OK: i32 = 0_i32;
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    let mut prg8k: u16 = ((*nes).nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
    nes_load_prgrom_8k(nes, 0_u8, 0_u16);
    nes_load_prgrom_8k(nes, 1_u8, (prg8k as u32).wrapping_sub(3_u32) as u16);
    nes_load_prgrom_8k(nes, 2_u8, (prg8k as u32).wrapping_sub(2_u32) as u16);
    nes_load_prgrom_8k(nes, 3_u8, (prg8k as u32).wrapping_sub(1_u32) as u16);
    if (*nes).nes_rom.chr_rom_size as i32 > 0_i32 {
        nes_load_chrrom_1k(nes, 0_u8, 0_u16);
        nes_load_chrrom_1k(nes, 1_u8, 1_u16);
        nes_load_chrrom_1k(nes, 2_u8, 2_u16);
        nes_load_chrrom_1k(nes, 3_u8, 3_u16);
        nes_load_chrrom_1k(nes, 4_u8, 0_u16);
        nes_load_chrrom_1k(nes, 5_u8, 1_u16);
        nes_load_chrrom_1k(nes, 6_u8, 0_u16);
        nes_load_chrrom_1k(nes, 7_u8, 1_u16);
    }
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {}
unsafe fn nes_mapper_sram(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let mut base: u16 = 0;
    match address as u32 & 0x3_u32 {
        0 => {
            if (*nes).nes_rom.chr_rom_size as i32 == 0_i32 {
                return;
            }
            base = ((data as i32 >> 2_u32) as u32).wrapping_mul(4_u32) as u16;
            nes_load_chrrom_1k(nes, 0_u8, base);
            nes_load_chrrom_1k(nes, 1_u8, (base as u32).wrapping_add(1_u32) as u16);
            nes_load_chrrom_1k(nes, 2_u8, (base as u32).wrapping_add(2_u32) as u16);
            nes_load_chrrom_1k(nes, 3_u8, (base as u32).wrapping_add(3_u32) as u16);
        }
        1 => {
            if (*nes).nes_rom.chr_rom_size as i32 == 0_i32 {
                return;
            }
            base = ((data as i32 >> 1_u32) as u32).wrapping_mul(2_u32) as u16;
            nes_load_chrrom_1k(nes, 4_u8, base);
            nes_load_chrrom_1k(nes, 5_u8, (base as u32).wrapping_add(1_u32) as u16);
        }
        2 => {
            if (*nes).nes_rom.chr_rom_size as i32 == 0_i32 {
                return;
            }
            base = ((data as i32 >> 1_u32) as u32).wrapping_mul(2_u32) as u16;
            nes_load_chrrom_1k(nes, 6_u8, base);
            nes_load_chrrom_1k(nes, 7_u8, (base as u32).wrapping_add(1_u32) as u16);
        }
        3 => {
            nes_load_prgrom_8k(nes, 0_u8, data as u16);
        }
        _ => {}
    };
}
pub unsafe fn nes_mapper193_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_sram = Some(nes_mapper_sram as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
