/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_8k};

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
pub struct mapper191_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
    pub chr_ram: [u8; 2048],
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper191_map_chr_ram(nes: &mut nes, slot: usize, offset: u32) {
    nes.chr_offsets[slot] = offset;
    nes.nes_ppu.banks.pattern[slot] = crate::nes::PpuPatternBank::Delegated;
}
unsafe fn mapper191_update_banks(nes: &mut nes) {
    unsafe {
        let prg_mode = (nes.nes_mapper.state.mapper191_ref().bank_select >> 6) & 1;
        let chr_mode = (nes.nes_mapper.state.mapper191_ref().bank_select >> 7) & 1;
        let last: u8 =
            (nes.nes_mapper.state.mapper191_ref().prg_bank_count as u32).wrapping_sub(1_u32) as u8;
        let slast: u8 =
            (nes.nes_mapper.state.mapper191_ref().prg_bank_count as u32).wrapping_sub(2_u32) as u8;
        if prg_mode == 0 {
            nes_load_prgrom_8k(
                0_u8,
                u16::from(
                    nes.nes_mapper.state.mapper191_ref().bank_values[6]
                        % nes.nes_mapper.state.mapper191_ref().prg_bank_count,
                ),
                nes,
            );
            nes_load_prgrom_8k(
                1_u8,
                u16::from(
                    nes.nes_mapper.state.mapper191_ref().bank_values[7]
                        % nes.nes_mapper.state.mapper191_ref().prg_bank_count,
                ),
                nes,
            );
            nes_load_prgrom_8k(2_u8, slast as u16, nes);
            nes_load_prgrom_8k(3_u8, last as u16, nes);
        } else {
            nes_load_prgrom_8k(0_u8, slast as u16, nes);
            nes_load_prgrom_8k(
                1_u8,
                u16::from(
                    nes.nes_mapper.state.mapper191_ref().bank_values[7]
                        % nes.nes_mapper.state.mapper191_ref().prg_bank_count,
                ),
                nes,
            );
            nes_load_prgrom_8k(
                2_u8,
                u16::from(
                    nes.nes_mapper.state.mapper191_ref().bank_values[6]
                        % nes.nes_mapper.state.mapper191_ref().prg_bank_count,
                ),
                nes,
            );
            nes_load_prgrom_8k(3_u8, last as u16, nes);
        }
        if nes.nes_mapper.state.mapper191_ref().chr_bank_count as u32 == 0_u32 {
            return;
        }
        let mut bv: [u8; 8] = [0; 8];
        let mut i: u8 = 0_u8;
        while (i as u32) < 8_u32 {
            bv[i as usize] = nes.nes_mapper.state.mapper191_ref().bank_values[i as usize];
            i = i.wrapping_add(1);
        }
        if chr_mode == 0 {
            let b0: u8 = (bv[0_usize] as u32 & 0xfe_u32) as u8;
            let b1: u8 = (bv[1_usize] as u32 & 0xfe_u32) as u8;
            if b0 as u32 >= 8_u32 {
                mapper191_map_chr_ram(nes, 0, 0);
                mapper191_map_chr_ram(nes, 1, 1024);
            } else {
                nes_load_chrrom_1k(
                    0_u8,
                    u16::from(b0 % nes.nes_mapper.state.mapper191_ref().chr_bank_count),
                    nes,
                );
                nes_load_chrrom_1k(
                    1_u8,
                    (b0 as u32)
                        .wrapping_add(1_u32)
                        .wrapping_rem(nes.nes_mapper.state.mapper191_ref().chr_bank_count as u32)
                        as u8 as u16,
                    nes,
                );
            }
            if b1 as u32 >= 8_u32 {
                mapper191_map_chr_ram(nes, 2, 0);
                mapper191_map_chr_ram(nes, 3, 1024);
            } else {
                nes_load_chrrom_1k(
                    2_u8,
                    u16::from(b1 % nes.nes_mapper.state.mapper191_ref().chr_bank_count),
                    nes,
                );
                nes_load_chrrom_1k(
                    3_u8,
                    (b1 as u32)
                        .wrapping_add(1_u32)
                        .wrapping_rem(nes.nes_mapper.state.mapper191_ref().chr_bank_count as u32)
                        as u8 as u16,
                    nes,
                );
            }
            let mut i_0: u8 = 0_u8;
            while (i_0 as u32) < 4_u32 {
                let b: u8 = bv[(2_u32).wrapping_add(i_0 as u32) as usize];
                if b as u32 >= 8_u32 {
                    mapper191_map_chr_ram(
                        nes,
                        (4_u32).wrapping_add(i_0 as u32) as usize,
                        (b as u32 & 1_u32).wrapping_mul(1024_u32),
                    );
                } else {
                    nes_load_chrrom_1k(
                        (4_u32).wrapping_add(i_0 as u32) as u8,
                        u16::from(b % nes.nes_mapper.state.mapper191_ref().chr_bank_count),
                        nes,
                    );
                }
                i_0 = i_0.wrapping_add(1);
            }
        } else {
            let mut i_1: u8 = 0_u8;
            while (i_1 as u32) < 4_u32 {
                let b_0: u8 = bv[(2_u32).wrapping_add(i_1 as u32) as usize];
                if b_0 as u32 >= 8_u32 {
                    mapper191_map_chr_ram(
                        nes,
                        i_1 as usize,
                        (b_0 as u32 & 1_u32).wrapping_mul(1024_u32),
                    );
                } else {
                    nes_load_chrrom_1k(
                        i_1,
                        u16::from(b_0 % nes.nes_mapper.state.mapper191_ref().chr_bank_count),
                        nes,
                    );
                }
                i_1 = i_1.wrapping_add(1);
            }
            let b0_0: u8 = (bv[0_usize] as u32 & 0xfe_u32) as u8;
            let b1_0: u8 = (bv[1_usize] as u32 & 0xfe_u32) as u8;
            if b0_0 as u32 >= 8_u32 {
                mapper191_map_chr_ram(nes, 4, 0);
                mapper191_map_chr_ram(nes, 5, 1024);
            } else {
                nes_load_chrrom_1k(
                    4_u8,
                    u16::from(b0_0 % nes.nes_mapper.state.mapper191_ref().chr_bank_count),
                    nes,
                );
                nes_load_chrrom_1k(
                    5_u8,
                    (b0_0 as u32)
                        .wrapping_add(1_u32)
                        .wrapping_rem(nes.nes_mapper.state.mapper191_ref().chr_bank_count as u32)
                        as u8 as u16,
                    nes,
                );
            }
            if b1_0 as u32 >= 8_u32 {
                mapper191_map_chr_ram(nes, 6, 0);
                mapper191_map_chr_ram(nes, 7, 1024);
            } else {
                nes_load_chrrom_1k(
                    6_u8,
                    u16::from(b1_0 % nes.nes_mapper.state.mapper191_ref().chr_bank_count),
                    nes,
                );
                nes_load_chrrom_1k(
                    7_u8,
                    (b1_0 as u32)
                        .wrapping_add(1_u32)
                        .wrapping_rem(nes.nes_mapper.state.mapper191_ref().chr_bank_count as u32)
                        as u8 as u16,
                    nes,
                );
            }
        };
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper191() = mapper191_t {
            bank_select: 0,
            bank_values: [0; 8],
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            prg_bank_count: (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2) as u8,
            chr_bank_count: (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8) as u8,
            chr_ram: [0; 2048],
        };
        nes.nes_mapper.state.mapper191().bank_values[6] = 0;
        nes.nes_mapper.state.mapper191().bank_values[7] = 1;
        mapper191_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xe001_u32 {
            32768 => {
                nes.nes_mapper.state.mapper191().bank_select = data;
                mapper191_update_banks(nes);
            }
            32769 => {
                let reg: u8 =
                    (nes.nes_mapper.state.mapper191_ref().bank_select as u32 & 0x7_u32) as u8;
                nes.nes_mapper.state.mapper191().bank_values[reg as usize] = data;
                mapper191_update_banks(nes);
            }
            40960 => {
                nes.nes_mapper.state.mapper191().mirroring = (data as u32 & 1_u32) as u8;
                if nes.nes_rom.four_screen == 0 {
                    nes_ppu_screen_mirrors(
                        nes,
                        if nes.nes_mapper.state.mapper191_ref().mirroring != 0 {
                            NES_MIRROR_HORIZONTAL
                        } else {
                            NES_MIRROR_VERTICAL
                        },
                    );
                }
            }
            49152 => {
                nes.nes_mapper.state.mapper191().irq_latch = data;
            }
            49153 => {
                nes.nes_mapper.state.mapper191().irq_reload = 1_u8;
            }
            57344 => {
                nes.nes_mapper.state.mapper191().irq_enabled = 0_u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            57345 => {
                nes.nes_mapper.state.mapper191().irq_enabled = 1_u8;
            }
            40961 | _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_hsync(nes: &mut nes) {
    unsafe {
        if !nes.nes_ppu.mask.show_background() && !nes.nes_ppu.mask.show_sprites() {
            return;
        }
        if nes.nes_mapper.state.mapper191_ref().irq_counter == 0
            || nes.nes_mapper.state.mapper191_ref().irq_reload != 0
        {
            nes.nes_mapper.state.mapper191().irq_counter =
                nes.nes_mapper.state.mapper191().irq_latch;
        } else {
            nes.nes_mapper.state.mapper191().irq_counter =
                nes.nes_mapper.state.mapper191().irq_counter.wrapping_sub(1);
        }
        if nes.nes_mapper.state.mapper191_ref().irq_counter == 0
            && nes.nes_mapper.state.mapper191_ref().irq_enabled != 0
        {
            nes_cpu_irq(nes);
        }
        nes.nes_mapper.state.mapper191().irq_reload = 0_u8;
    }
}
pub(crate) unsafe fn mapper191_state_reapply(nes: &mut nes) {
    unsafe {
        mapper191_update_banks(nes);
    }
}
pub unsafe fn nes_mapper191_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M191Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M191Write);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M191Hsync);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M191StateReapply);
    NES_OK
}
