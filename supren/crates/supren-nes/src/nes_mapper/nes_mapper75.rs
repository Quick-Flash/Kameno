/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_4k, nes_load_chrrom_8k, nes_load_prgrom_8k};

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
pub struct mapper75_register_t {
    pub prg: [u8; 3],
    pub chr_lo: [u8; 2],
    pub chr_hi: [u8; 2],
}

pub const NES_OK: i32 = 0_i32;
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper75() = mapper75_register_t {
            prg: [0; 3],
            chr_lo: [0; 2],
            chr_hi: [0; 2],
        };
        let prg_banks: u16 = (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
        nes_load_prgrom_8k(0_u8, 0_u16, nes);
        nes_load_prgrom_8k(1_u8, 0_u16, nes);
        nes_load_prgrom_8k(2_u8, 0_u16, nes);
        nes_load_prgrom_8k(3_u8, (prg_banks as u32).wrapping_sub(1_u32) as u16, nes);
        if nes.nes_rom.chr_rom_size == 0 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        } else {
            nes_load_chrrom_4k(0_u8, 0_u16, nes);
            nes_load_chrrom_4k(1_u8, 0_u16, nes);
        }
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
        match address as u32 & 0xf000_u32 {
            32768 => {
                nes.nes_mapper.state.mapper75().prg[0] = data & 0xf;
                nes_load_prgrom_8k(
                    0_u8,
                    u16::from(nes.nes_mapper.state.mapper75_ref().prg[0]),
                    nes,
                );
            }
            36864 => {
                nes_ppu_screen_mirrors(
                    nes,
                    if data & 1 != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    },
                );
                nes.nes_mapper.state.mapper75().chr_hi[0] = (data >> 1) & 1;
                nes.nes_mapper.state.mapper75().chr_hi[1] = (data >> 2) & 1;
                if nes.nes_rom.chr_rom_size > 0 {
                    nes_load_chrrom_4k(
                        0_u8,
                        u16::from(
                            (nes.nes_mapper.state.mapper75_ref().chr_hi[0] << 4)
                                | nes.nes_mapper.state.mapper75_ref().chr_lo[0],
                        ),
                        nes,
                    );
                    nes_load_chrrom_4k(
                        1_u8,
                        u16::from(
                            (nes.nes_mapper.state.mapper75_ref().chr_hi[1] << 4)
                                | nes.nes_mapper.state.mapper75_ref().chr_lo[1],
                        ),
                        nes,
                    );
                }
            }
            40960 => {
                nes.nes_mapper.state.mapper75().prg[1] = data & 0xf;
                nes_load_prgrom_8k(
                    1_u8,
                    u16::from(nes.nes_mapper.state.mapper75_ref().prg[1]),
                    nes,
                );
            }
            49152 => {
                nes.nes_mapper.state.mapper75().prg[2] = data & 0xf;
                nes_load_prgrom_8k(
                    2_u8,
                    u16::from(nes.nes_mapper.state.mapper75_ref().prg[2]),
                    nes,
                );
            }
            57344 => {
                nes.nes_mapper.state.mapper75().chr_lo[0] = data & 0xf;
                if nes.nes_rom.chr_rom_size > 0 {
                    nes_load_chrrom_4k(
                        0_u8,
                        u16::from(
                            (nes.nes_mapper.state.mapper75_ref().chr_hi[0] << 4)
                                | nes.nes_mapper.state.mapper75_ref().chr_lo[0],
                        ),
                        nes,
                    );
                }
            }
            61440 => {
                nes.nes_mapper.state.mapper75().chr_lo[1] = data & 0xf;
                if nes.nes_rom.chr_rom_size > 0 {
                    nes_load_chrrom_4k(
                        1_u8,
                        u16::from(
                            (nes.nes_mapper.state.mapper75_ref().chr_hi[1] << 4)
                                | nes.nes_mapper.state.mapper75_ref().chr_lo[1],
                        ),
                        nes,
                    );
                }
            }
            _ => {}
        };
    }
}
pub unsafe fn nes_mapper75_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M75Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M75Write);
    NES_OK
}
