/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_4k, nes_load_prgrom_8k};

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
pub struct mapper9_reg_t {
    pub prg: u8,
    pub creg: [u8; 4],
    pub latch0: u8,
    pub latch1: u8,
}
pub const NES_OK: i32 = 0_i32;
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper9.mapper9_update_prg")
)]
unsafe fn mapper9_update_prg(nes: &mut nes) {
    unsafe {
        let num_8k = nes.nes_rom.prg_rom_size.wrapping_mul(2);
        if num_8k < 4 {
            return;
        }
        nes_load_prgrom_8k(
            0_u8,
            u16::from(nes.nes_mapper.state.mapper9_ref().prg) % num_8k,
            nes,
        );
        nes_load_prgrom_8k(1_u8, num_8k.wrapping_sub(3) % num_8k, nes);
        nes_load_prgrom_8k(2_u8, num_8k.wrapping_sub(2) % num_8k, nes);
        nes_load_prgrom_8k(3_u8, num_8k.wrapping_sub(1), nes);
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper9.nes_mapper_init")
)]
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper9() = mapper9_reg_t {
            prg: 0,
            creg: [0; 4],
            latch0: 1,
            latch1: 1,
        };
        if nes.nes_rom.prg_rom_size.wrapping_mul(2) < 4 {
            return;
        }
        mapper9_update_prg(nes);
        nes_load_chrrom_4k(
            0_u8,
            u16::from(
                nes.nes_mapper.state.mapper9_ref().creg
                    [usize::from(nes.nes_mapper.state.mapper9_ref().latch0 & 1)],
            ),
            nes,
        );
        nes_load_chrrom_4k(
            1_u8,
            nes.nes_mapper.state.mapper9_ref().creg
                [2 + usize::from(nes.nes_mapper.state.mapper9_ref().latch1 & 1)] as u16,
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
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper9.nes_mapper_write")
)]
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address & 0xf000 {
            40960 => {
                nes.nes_mapper.state.mapper9().prg = data & 0x0f;
                mapper9_update_prg(nes);
            }
            45056 => {
                nes.nes_mapper.state.mapper9().creg[0] = data & 0x1f;
                nes_load_chrrom_4k(
                    0_u8,
                    u16::from(
                        nes.nes_mapper.state.mapper9_ref().creg
                            [usize::from(nes.nes_mapper.state.mapper9_ref().latch0 & 1)],
                    ),
                    nes,
                );
            }
            49152 => {
                nes.nes_mapper.state.mapper9().creg[1] = data & 0x1f;
                nes_load_chrrom_4k(
                    0_u8,
                    nes.nes_mapper.state.mapper9_ref().creg
                        [usize::from(nes.nes_mapper.state.mapper9_ref().latch0)]
                        as u16,
                    nes,
                );
            }
            53248 => {
                nes.nes_mapper.state.mapper9().creg[2] = data & 0x1f;
                nes_load_chrrom_4k(
                    1_u8,
                    nes.nes_mapper.state.mapper9_ref().creg
                        [2 + usize::from(nes.nes_mapper.state.mapper9_ref().latch1 & 1)]
                        as u16,
                    nes,
                );
            }
            57344 => {
                nes.nes_mapper.state.mapper9().creg[3] = data & 0x1f;
                nes_load_chrrom_4k(
                    1_u8,
                    nes.nes_mapper.state.mapper9_ref().creg
                        [2 + usize::from(nes.nes_mapper.state.mapper9_ref().latch1 & 1)]
                        as u16,
                    nes,
                );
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
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper9.nes_mapper_ppu")
)]
pub(crate) unsafe fn nes_mapper_ppu(nes: &mut nes, address: u16) {
    unsafe {
        if address == 0x0fd8 {
            nes.nes_mapper.state.mapper9().latch0 = 0_u8;
            nes_load_chrrom_4k(
                0_u8,
                nes.nes_mapper.state.mapper9_ref().creg[0_usize] as u16,
                nes,
            );
        } else if address == 0x0fe8 {
            nes.nes_mapper.state.mapper9().latch0 = 1_u8;
            nes_load_chrrom_4k(
                0_u8,
                nes.nes_mapper.state.mapper9_ref().creg[1_usize] as u16,
                nes,
            );
        } else if (0x1fd8..=0x1fdf).contains(&address) {
            nes.nes_mapper.state.mapper9().latch1 = 0_u8;
            nes_load_chrrom_4k(
                1_u8,
                nes.nes_mapper.state.mapper9_ref().creg[2_usize] as u16,
                nes,
            );
        } else if (0x1fe8..=0x1fef).contains(&address) {
            nes.nes_mapper.state.mapper9().latch1 = 1_u8;
            nes_load_chrrom_4k(
                1_u8,
                nes.nes_mapper.state.mapper9_ref().creg[3_usize] as u16,
                nes,
            );
        }
    }
}
#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.nes_mapper9.nes_mapper9_init")
)]
pub unsafe fn nes_mapper9_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M9Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M9Write);
    nes.nes_mapper.mapper_ppu = Some(crate::hooks::PpuHook::M9Ppu);
    nes.nes_mapper.mapper_ppu_tile_min = 0xfd_u8;
    nes.nes_mapper.mapper_ppu_tile_max = 0xfe_u8;
    NES_OK
}
