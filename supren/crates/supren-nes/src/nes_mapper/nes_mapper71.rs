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
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    nes_load_prgrom_16k(0_u8, 0_u16, nes);
    nes_load_prgrom_16k(1_u8, nes.nes_rom.prg_rom_size.wrapping_sub(1), nes);
    nes_load_chrrom_8k(0_u8, 0_u16, nes);
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        let prg_banks: u16 = nes.nes_rom.prg_rom_size;
        if (0x9000..=0x9fff).contains(&address) {
            nes_ppu_screen_mirrors(
                nes,
                if data & 0x10 != 0 {
                    NES_MIRROR_ONE_SCREEN1
                } else {
                    NES_MIRROR_ONE_SCREEN0
                },
            );
        } else if address >= 0xc000 && prg_banks != 0 {
            nes_load_prgrom_16k(0_u8, u16::from(data & 0x0f) % prg_banks, nes);
        }
    }
}
pub unsafe fn nes_mapper71_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M71Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M71Write);
    0_i32
}
