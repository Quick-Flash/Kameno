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
static mapper97_mirror: [u32; 4] = [
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_HORIZONTAL,
    NES_MIRROR_VERTICAL,
    NES_MIRROR_ONE_SCREEN1,
];
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    let last_bank = (nes.nes_rom.prg_rom_size as u32).wrapping_sub(1_u32) as u16;
    nes_load_prgrom_16k(0_u8, last_bank, nes);
    nes_load_prgrom_16k(1_u8, last_bank, nes);
    nes_load_chrrom_8k(0_u8, 0_u16, nes);
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, _address: u16, data: u8) {
    unsafe {
        nes_load_prgrom_16k(1_u8, (data as u32 & 0xf_u32) as u16, nes);
        let mirror_type = if nes.nes_rom.four_screen == 0 {
            Some(mapper97_mirror[((data >> 6) & 0x3) as usize])
        } else {
            None
        };
        if let Some(mirror_type) = mirror_type {
            nes_ppu_screen_mirrors(nes, mirror_type);
        }
    }
}
pub unsafe fn nes_mapper97_init(nes: &mut nes) -> i32 {
    let core = nes;
    core.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M97Init);
    core.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M97Write);
    NES_OK
}
