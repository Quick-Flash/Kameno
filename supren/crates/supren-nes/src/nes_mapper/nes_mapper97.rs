/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

pub const NES_MIRROR_AUTO: u32 = 7;
pub const NES_MIRROR_COUNT: u32 = 6;
pub const NES_MIRROR_MAPPER: u32 = 5;
pub const NES_MIRROR_ONE_SCREEN1: u32 = 4;
pub const NES_MIRROR_ONE_SCREEN0: u32 = 3;
pub const NES_MIRROR_VERTICAL: u32 = 2;
pub const NES_MIRROR_HORIZONTAL: u32 = 1;
pub const NES_MIRROR_FOUR_SCREEN: u32 = 0;
pub const NES_OK: i32 = 0_i32;
static mut mapper97_mirror: [u32; 4] = [
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_HORIZONTAL,
    NES_MIRROR_VERTICAL,
    NES_MIRROR_ONE_SCREEN1,
];
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    let mut last_bank: u16 = ((*nes).nes_rom.prg_rom_size as u32).wrapping_sub(1_u32) as u16;
    nes_load_prgrom_16k(nes, 0_u8, last_bank);
    nes_load_prgrom_16k(nes, 1_u8, last_bank);
    nes_load_chrrom_8k(nes, 0_u8, 0_u16);
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    nes_load_prgrom_16k(nes, 1_u8, (data as u32 & 0xf_u32) as u16);
    if (*nes).nes_rom.four_screen as i32 == 0_i32 {
        nes_ppu_screen_mirrors(
            nes,
            mapper97_mirror[((data as i32 >> 6_i32) as u32 & 0x3_u32) as usize],
        );
    }
}
pub unsafe fn nes_mapper97_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
