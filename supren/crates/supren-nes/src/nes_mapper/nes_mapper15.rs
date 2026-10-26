/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_default::{nes_malloc, nes_memset};

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k, nes_load_prgrom_8k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

pub const NES_MIRROR_AUTO: u32 = 7;
pub const NES_MIRROR_COUNT: u32 = 6;
pub const NES_MIRROR_MAPPER: u32 = 5;
pub const NES_MIRROR_ONE_SCREEN1: u32 = 4;
pub const NES_MIRROR_ONE_SCREEN0: u32 = 3;
pub const NES_MIRROR_VERTICAL: u32 = 2;
pub const NES_MIRROR_HORIZONTAL: u32 = 1;
pub const NES_MIRROR_FOUR_SCREEN: u32 = 0;
pub const NULL: *mut () = ::core::ptr::null_mut::<()>();
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper15_apply(mut nes: *mut nes, mut address: u16, mut data: u8) {
    let b = data & 0x3f;
    let s = data >> 7;
    let m = (data >> 6) & 1;
    match address & 3 {
        0 => {
            nes_load_prgrom_16k(nes, 0_u8, u16::from(b));
            nes_load_prgrom_16k(nes, 1_u8, u16::from(b).wrapping_add(1));
        }
        1 => {
            nes_load_prgrom_16k(nes, 0_u8, u16::from(b));
            nes_load_prgrom_16k(nes, 1_u8, u16::from(b | 7));
        }
        2 => {
            let bank8 = u16::from(b).wrapping_mul(2).wrapping_add(u16::from(s));
            nes_load_prgrom_8k(nes, 0_u8, bank8);
            nes_load_prgrom_8k(nes, 1_u8, bank8);
            nes_load_prgrom_8k(nes, 2_u8, bank8);
            nes_load_prgrom_8k(nes, 3_u8, bank8);
        }
        _ => {
            nes_load_prgrom_16k(nes, 0_u8, u16::from(b));
            nes_load_prgrom_16k(nes, 1_u8, u16::from(b));
        }
    }
    nes_ppu_screen_mirrors(
        nes,
        if m != 0 {
            NES_MIRROR_HORIZONTAL
        } else {
            NES_MIRROR_VERTICAL
        },
    );
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    nes_load_prgrom_16k(nes, 0_u8, 0_u16);
    nes_load_prgrom_16k(nes, 1_u8, 1_u16);
    nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    if (*nes).nes_rom.sram.is_null() {
        (*nes).nes_rom.sram = nes_malloc(SRAM_SIZE) as *mut u8;
        if !(*nes).nes_rom.sram.is_null() {
            nes_memset((*nes).nes_rom.sram as *mut (), 0_i32, SRAM_SIZE as usize);
        }
    }
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    mapper15_apply(nes, address, data);
}
pub unsafe fn nes_mapper15_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
