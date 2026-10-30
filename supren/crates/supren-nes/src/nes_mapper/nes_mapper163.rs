/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;

use crate::nes_mapper::{nes_load_chrrom_4k, nes_load_prgrom_32k};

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
pub struct nes_mapper163_t {
    pub reg: [u8; 5],
    pub toggle: u8,
    pub chr_ram: [u8; 8192],
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper163_sync_prg(nes: &mut nes) {
    unsafe {
        let prg: u8 = (nes.nes_mapper.state.mapper163_ref().reg[0_usize] as u32 & 0xf_u32
            | (nes.nes_mapper.state.mapper163_ref().reg[2_usize] as u32 & 0xf_u32) << 4_u32)
            as u8;
        let mut prg_count: u16 = (nes.nes_rom.prg_rom_size as u32).wrapping_div(2_u32) as u16;
        if prg_count as u32 == 0_u32 {
            prg_count = 1_u16;
        }
        nes_load_prgrom_32k(0_u8, (prg as u16 as i32 % prg_count as i32) as u16, nes);
    }
}
unsafe fn mapper163_select_chr_page(nes: &mut nes, des: u8, bank: u8) {
    let mut i: u8 = 0_u8;
    while (i as u32) < 4_u32 {
        let slot = (des as u32).wrapping_mul(4_u32).wrapping_add(i as u32) as usize;
        nes.chr_offsets[slot] = (u32::from(bank) * 4096) + u32::from(i) * 1024;
        nes.nes_ppu.banks.pattern[slot] = crate::nes::PpuPatternBank::Delegated;
        i = i.wrapping_add(1);
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper163() = nes_mapper163_t {
            reg: [0; 5],
            toggle: 1,
            chr_ram: [0; 8192],
        };
        if nes.nes_rom.chr_rom_size as u32 > 0_u32 {
            nes_load_chrrom_4k(0_u8, 0_u16, nes);
            nes_load_chrrom_4k(1_u8, 0_u16, nes);
        } else {
            mapper163_select_chr_page(nes, 0_u8, 0_u8);
            mapper163_select_chr_page(nes, 1_u8, 0_u8);
        }
        mapper163_sync_prg(nes);
        nes_ppu_screen_mirrors(nes, NES_MIRROR_AUTO);
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if (address as u32) < 0x5000_u32 {
            return;
        }
        if address as u32 == 0x5101_u32 {
            if nes.nes_mapper.state.mapper163_ref().reg[4_usize] as u32 != 0_u32
                && data as u32 == 0_u32
            {
                nes.nes_mapper.state.mapper163().toggle =
                    (nes.nes_mapper.state.mapper163().toggle as u32 ^ 1_u32) as u8;
            }
            nes.nes_mapper.state.mapper163().reg[4_usize] = data;
            return;
        }
        if address as u32 == 0x5100_u32 && data as u32 == 6_u32 {
            let mut prg_count: u16 = (nes.nes_rom.prg_rom_size as u32).wrapping_div(2_u32) as u16;
            if prg_count as u32 == 0_u32 {
                prg_count = 1_u16;
            }
            nes_load_prgrom_32k(0_u8, (3_u32).wrapping_rem(prg_count as u32) as u16, nes);
            return;
        }
        match address as u32 & 0x7300_u32 {
            20480 => {
                nes.nes_mapper.state.mapper163().reg[0_usize] = data;
                if data as u32 & 0x80_u32 == 0 && (nes.scanline as u32) < 128_u32 {
                    if nes.nes_rom.chr_rom_size as u32 > 0_u32 {
                        nes_load_chrrom_4k(0_u8, 0_u16, nes);
                        nes_load_chrrom_4k(1_u8, 1_u16, nes);
                    } else {
                        mapper163_select_chr_page(nes, 0_u8, 0_u8);
                        mapper163_select_chr_page(nes, 1_u8, 1_u8);
                    }
                }
                mapper163_sync_prg(nes);
            }
            20736 => {
                nes.nes_mapper.state.mapper163().reg[1_usize] = data;
                if data as u32 == 6_u32 {
                    let mut prg_count_0: u16 =
                        (nes.nes_rom.prg_rom_size as u32).wrapping_div(2_u32) as u16;
                    if prg_count_0 as u32 == 0_u32 {
                        prg_count_0 = 1_u16;
                    }
                    nes_load_prgrom_32k(0_u8, (3_u32).wrapping_rem(prg_count_0 as u32) as u16, nes);
                }
            }
            20992 => {
                nes.nes_mapper.state.mapper163().reg[2_usize] = data;
                mapper163_sync_prg(nes);
            }
            21248 => {
                nes.nes_mapper.state.mapper163().reg[3_usize] = data;
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_read_apu(nes: &mut nes, address: u16) -> u8 {
    unsafe {
        match address as u32 & 0x7700_u32 {
            20736 => {
                ((nes.nes_mapper.state.mapper163_ref().reg[3_usize] as i32
                    | nes.nes_mapper.state.mapper163_ref().reg[1_usize] as i32
                    | nes.nes_mapper.state.mapper163_ref().reg[0_usize] as i32)
                    as u32
                    | nes.nes_mapper.state.mapper163_ref().reg[2_usize] as u32 ^ 0xff_u32)
                    as u8
            }
            21760 => {
                (if nes.nes_mapper.state.mapper163_ref().toggle as i32 != 0 {
                    (nes.nes_mapper.state.mapper163_ref().reg[3_usize] as i32
                        | nes.nes_mapper.state.mapper163_ref().reg[0_usize] as i32)
                        as u8 as u32
                } else {
                    0_u32
                }) as u8
            }
            _ => 4_u8,
        }
    }
}
pub(crate) unsafe fn nes_mapper_hsync(nes: &mut nes) {
    unsafe {
        if nes.nes_mapper.state.mapper163_ref().reg[0_usize] as u32 & 0x80_u32 == 0 {
            return;
        }
        if nes.scanline as u32 == 127_u32 {
            if nes.nes_rom.chr_rom_size as u32 > 0_u32 {
                nes_load_chrrom_4k(0_u8, 1_u16, nes);
                nes_load_chrrom_4k(1_u8, 1_u16, nes);
            } else {
                mapper163_select_chr_page(nes, 0_u8, 1_u8);
                mapper163_select_chr_page(nes, 1_u8, 1_u8);
            }
        } else if nes.scanline as u32 == 239_u32 {
            if nes.nes_rom.chr_rom_size as u32 > 0_u32 {
                nes_load_chrrom_4k(0_u8, 0_u16, nes);
                nes_load_chrrom_4k(1_u8, 0_u16, nes);
            } else {
                mapper163_select_chr_page(nes, 0_u8, 0_u8);
                mapper163_select_chr_page(nes, 1_u8, 0_u8);
            }
        }
    }
}
pub unsafe fn nes_mapper163_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M163Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M163Apu);
    nes.nes_mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::M163ReadApu);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M163Hsync);
    NES_OK
}
