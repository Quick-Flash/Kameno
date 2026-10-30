/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_4k, nes_load_prgrom_16k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

pub const NES_MIRROR_AUTO: u32 = 7;
pub const NES_MIRROR_COUNT: u32 = 6;
pub const NES_MIRROR_MAPPER: u32 = 5;
pub const NES_MIRROR_ONE_SCREEN1: u32 = 4;
pub const NES_MIRROR_ONE_SCREEN0: u32 = 3;
pub const NES_MIRROR_VERTICAL: u32 = 2;
pub const NES_MIRROR_HORIZONTAL: u32 = 1;
pub const NES_MIRROR_FOUR_SCREEN: u32 = 0;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct nes_mapper10_t {
    pub prg_bank: u8,
    pub chr_bank: [[u8; 2]; 2],
    pub latch: [u8; 2],
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper10_update_prg(nes: &mut nes) {
    unsafe {
        let num_16k = nes.nes_rom.prg_rom_size;
        let bank = nes.nes_mapper.state.mapper10_ref().prg_bank;
        nes_load_prgrom_16k(0_u8, u16::from(bank) % num_16k, nes);
        nes_load_prgrom_16k(1_u8, num_16k.wrapping_sub(1), nes);
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper10() = nes_mapper10_t {
            prg_bank: 0,
            chr_bank: [[0; 2]; 2],
            latch: [1; 2],
        };
        mapper10_update_prg(nes);
        nes_load_chrrom_4k(
            0_u8,
            u16::from(
                nes.nes_mapper.state.mapper10_ref().chr_bank[0]
                    [usize::from(nes.nes_mapper.state.mapper10_ref().latch[0])],
            ),
            nes,
        );
        nes_load_chrrom_4k(
            1_u8,
            u16::from(
                nes.nes_mapper.state.mapper10_ref().chr_bank[1]
                    [usize::from(nes.nes_mapper.state.mapper10_ref().latch[1])],
            ),
            nes,
        );
        let mirror_type = if nes.nes_rom.mirroring_type != 0 {
            NES_MIRROR_VERTICAL
        } else {
            NES_MIRROR_HORIZONTAL
        };
        nes_ppu_screen_mirrors(nes, mirror_type);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address & 0xf000 {
            40960 => {
                nes.nes_mapper.state.mapper10().prg_bank = data & 0x0f;
                mapper10_update_prg(nes);
            }
            45056 => {
                nes.nes_mapper.state.mapper10().chr_bank[0][0] = data & 0x1f;
                if nes.nes_mapper.state.mapper10_ref().latch[0] == 0 {
                    nes_load_chrrom_4k(
                        0_u8,
                        u16::from(nes.nes_mapper.state.mapper10_ref().chr_bank[0][0]),
                        nes,
                    );
                }
            }
            49152 => {
                nes.nes_mapper.state.mapper10().chr_bank[0][1] = data & 0x1f;
                if nes.nes_mapper.state.mapper10_ref().latch[0] == 1 {
                    nes_load_chrrom_4k(
                        0_u8,
                        u16::from(nes.nes_mapper.state.mapper10_ref().chr_bank[0][1]),
                        nes,
                    );
                }
            }
            53248 => {
                nes.nes_mapper.state.mapper10().chr_bank[1][0] = data & 0x1f;
                if nes.nes_mapper.state.mapper10_ref().latch[1] == 0 {
                    nes_load_chrrom_4k(
                        1_u8,
                        u16::from(nes.nes_mapper.state.mapper10_ref().chr_bank[1][0]),
                        nes,
                    );
                }
            }
            57344 => {
                nes.nes_mapper.state.mapper10().chr_bank[1][1] = data & 0x1f;
                if nes.nes_mapper.state.mapper10_ref().latch[1] == 1 {
                    nes_load_chrrom_4k(
                        1_u8,
                        u16::from(nes.nes_mapper.state.mapper10_ref().chr_bank[1][1]),
                        nes,
                    );
                }
            }
            61440 => {
                nes_ppu_screen_mirrors(
                    nes,
                    if data & 1 != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    },
                );
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_ppu(nes: &mut nes, address: u16) {
    unsafe {
        if (0x0fd8..=0x0fdf).contains(&address) {
            nes.nes_mapper.state.mapper10().latch[0] = 0;
            nes_load_chrrom_4k(
                0_u8,
                u16::from(nes.nes_mapper.state.mapper10_ref().chr_bank[0][0]),
                nes,
            );
        } else if (0x0fe8..=0x0fef).contains(&address) {
            nes.nes_mapper.state.mapper10().latch[0] = 1;
            nes_load_chrrom_4k(
                0_u8,
                u16::from(nes.nes_mapper.state.mapper10_ref().chr_bank[0][1]),
                nes,
            );
        } else if (0x1fd8..=0x1fdf).contains(&address) {
            nes.nes_mapper.state.mapper10().latch[1] = 0;
            nes_load_chrrom_4k(
                1_u8,
                u16::from(nes.nes_mapper.state.mapper10_ref().chr_bank[1][0]),
                nes,
            );
        } else if (0x1fe8..=0x1fef).contains(&address) {
            nes.nes_mapper.state.mapper10().latch[1] = 1;
            nes_load_chrrom_4k(
                1_u8,
                u16::from(nes.nes_mapper.state.mapper10_ref().chr_bank[1][1]),
                nes,
            );
        }
    }
}
pub unsafe fn nes_mapper10_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M10Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M10Write);
    nes.nes_mapper.mapper_ppu = Some(crate::hooks::PpuHook::M10Ppu);
    nes.nes_mapper.mapper_ppu_tile_min = 0xfd_u8;
    nes.nes_mapper.mapper_ppu_tile_max = 0xfe_u8;
    NES_OK
}
