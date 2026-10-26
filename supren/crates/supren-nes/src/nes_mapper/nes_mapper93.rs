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
unsafe fn mapper93_state_reapply(mut nes: *mut nes) {
    nes_ppu_screen_mirrors(nes, NES_MIRROR_AUTO);
}
unsafe fn nes_mapper_init(mut nes: *mut nes) {
    nes_load_prgrom_16k(nes, 0_u8, 0_u16);
    nes_load_prgrom_16k(
        nes,
        1_u8,
        ((*nes).nes_rom.prg_rom_size as i32 - 1_i32) as u16,
    );
    nes_load_chrrom_8k(nes, 0_u8, 0_u16);
    nes_ppu_screen_mirrors(nes, NES_MIRROR_AUTO);
}
unsafe fn mapper93_bus_conflict(mut nes: *mut nes, mut address: u16, mut data: u8) -> u8 {
    let mut bank: *mut u8 =
        (*nes).nes_cpu.prg_banks[((address as i32 >> 13_u32) as u32).wrapping_sub(4_u32) as usize];
    if !bank.is_null() {
        data = (data as i32 & *bank.offset((address as u32 & 0x1fff_u32) as isize) as i32) as u8;
    }
    data
}
unsafe fn nes_mapper_write(mut nes: *mut nes, mut address: u16, mut data: u8) {
    data = mapper93_bus_conflict(nes, address, data);
    nes_load_prgrom_16k(nes, 0_u8, ((data as i32 >> 4_i32) as u32 & 0x7_u32) as u16);
}
unsafe fn nes_mapper_sram(mut nes: *mut nes, mut address: u16, mut data: u8) {
    if address as u32 == 0x6000_u32 {
        nes_load_prgrom_16k(nes, 0_u8, data as u16);
    }
}
pub unsafe fn nes_mapper93_init(mut nes: *mut nes) -> i32 {
    (*nes).nes_mapper.mapper_init =
        Some(nes_mapper_init as unsafe fn(*mut nes) -> ()) as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_state_reapply =
        Some(mapper93_state_reapply as unsafe fn(*mut nes) -> ())
            as Option<unsafe fn(*mut nes) -> ()>;
    (*nes).nes_mapper.mapper_write = Some(nes_mapper_write as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    (*nes).nes_mapper.mapper_sram = Some(nes_mapper_sram as unsafe fn(*mut nes, u16, u8) -> ())
        as Option<unsafe fn(*mut nes, u16, u8) -> ()>;
    NES_OK
}
