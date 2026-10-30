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
pub struct mapper119_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
    pub chr_ram: [u8; 8192],
    pub chr_ram_select: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper119_load_chr1k(nes: &mut nes, slot: u8, bank: u8) {
    unsafe {
        if nes.nes_mapper.state.mapper119_ref().chr_ram_select != 0 {
            let slot = usize::from(slot);
            nes.chr_offsets[slot] = u32::from(bank & 0x7) << 10;
            nes.nes_ppu.banks.pattern[slot] = crate::nes::PpuPatternBank::Delegated;
        } else if nes.nes_mapper.state.mapper119_ref().chr_bank_count as u32 > 0_u32 {
            nes_load_chrrom_1k(
                slot,
                u16::from(bank % nes.nes_mapper.state.mapper119_ref().chr_bank_count),
                nes,
            );
        }
    }
}
unsafe fn mapper119_update_banks(nes: &mut nes) {
    unsafe {
        let prg_mode = (nes.nes_mapper.state.mapper119_ref().bank_select >> 6) & 1;
        let chr_mode = (nes.nes_mapper.state.mapper119_ref().bank_select >> 7) & 1;
        let last: u8 =
            (nes.nes_mapper.state.mapper119_ref().prg_bank_count as u32).wrapping_sub(1_u32) as u8;
        let slast: u8 =
            (nes.nes_mapper.state.mapper119_ref().prg_bank_count as u32).wrapping_sub(2_u32) as u8;
        if prg_mode as u32 == 0_u32 {
            nes_load_prgrom_8k(
                0_u8,
                u16::from(
                    nes.nes_mapper.state.mapper119_ref().bank_values[6]
                        % nes.nes_mapper.state.mapper119_ref().prg_bank_count,
                ),
                nes,
            );
            nes_load_prgrom_8k(
                1_u8,
                u16::from(
                    nes.nes_mapper.state.mapper119_ref().bank_values[7]
                        % nes.nes_mapper.state.mapper119_ref().prg_bank_count,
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
                    nes.nes_mapper.state.mapper119_ref().bank_values[7]
                        % nes.nes_mapper.state.mapper119_ref().prg_bank_count,
                ),
                nes,
            );
            nes_load_prgrom_8k(
                2_u8,
                u16::from(
                    nes.nes_mapper.state.mapper119_ref().bank_values[6]
                        % nes.nes_mapper.state.mapper119_ref().prg_bank_count,
                ),
                nes,
            );
            nes_load_prgrom_8k(3_u8, last as u16, nes);
        }
        if chr_mode as u32 == 0_u32 {
            mapper119_load_chr1k(
                nes,
                0_u8,
                (nes.nes_mapper.state.mapper119_ref().bank_values[0_usize] as u32 & 0xfe_u32) as u8,
            );
            mapper119_load_chr1k(
                nes,
                1_u8,
                (nes.nes_mapper.state.mapper119_ref().bank_values[0_usize] as u32 | 0x1_u32) as u8,
            );
            mapper119_load_chr1k(
                nes,
                2_u8,
                (nes.nes_mapper.state.mapper119_ref().bank_values[1_usize] as u32 & 0xfe_u32) as u8,
            );
            mapper119_load_chr1k(
                nes,
                3_u8,
                (nes.nes_mapper.state.mapper119_ref().bank_values[1_usize] as u32 | 0x1_u32) as u8,
            );
            mapper119_load_chr1k(
                nes,
                4_u8,
                nes.nes_mapper.state.mapper119_ref().bank_values[2_usize],
            );
            mapper119_load_chr1k(
                nes,
                5_u8,
                nes.nes_mapper.state.mapper119_ref().bank_values[3_usize],
            );
            mapper119_load_chr1k(
                nes,
                6_u8,
                nes.nes_mapper.state.mapper119_ref().bank_values[4_usize],
            );
            mapper119_load_chr1k(
                nes,
                7_u8,
                nes.nes_mapper.state.mapper119_ref().bank_values[5_usize],
            );
        } else {
            mapper119_load_chr1k(
                nes,
                0_u8,
                nes.nes_mapper.state.mapper119_ref().bank_values[2_usize],
            );
            mapper119_load_chr1k(
                nes,
                1_u8,
                nes.nes_mapper.state.mapper119_ref().bank_values[3_usize],
            );
            mapper119_load_chr1k(
                nes,
                2_u8,
                nes.nes_mapper.state.mapper119_ref().bank_values[4_usize],
            );
            mapper119_load_chr1k(
                nes,
                3_u8,
                nes.nes_mapper.state.mapper119_ref().bank_values[5_usize],
            );
            mapper119_load_chr1k(
                nes,
                4_u8,
                (nes.nes_mapper.state.mapper119_ref().bank_values[0_usize] as u32 & 0xfe_u32) as u8,
            );
            mapper119_load_chr1k(
                nes,
                5_u8,
                (nes.nes_mapper.state.mapper119_ref().bank_values[0_usize] as u32 | 0x1_u32) as u8,
            );
            mapper119_load_chr1k(
                nes,
                6_u8,
                (nes.nes_mapper.state.mapper119_ref().bank_values[1_usize] as u32 & 0xfe_u32) as u8,
            );
            mapper119_load_chr1k(
                nes,
                7_u8,
                (nes.nes_mapper.state.mapper119_ref().bank_values[1_usize] as u32 | 0x1_u32) as u8,
            );
        };
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper119() = mapper119_t {
            bank_select: 0,
            bank_values: [0; 8],
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            prg_bank_count: (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2) as u8,
            chr_bank_count: (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8) as u8,
            chr_ram: [0; 8192],
            chr_ram_select: 0,
        };
        nes.nes_mapper.state.mapper119().bank_values[6] = 0;
        nes.nes_mapper.state.mapper119().bank_values[7] = 1;
        mapper119_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xe001_u32 {
            32768 => {
                nes.nes_mapper.state.mapper119().bank_select = data;
                nes.nes_mapper.state.mapper119().chr_ram_select = (if data as u32 & 0x40_u32 != 0 {
                    1_u32
                } else {
                    0_u32
                }) as u8;
                mapper119_update_banks(nes);
            }
            32769 => {
                let reg: u8 =
                    (nes.nes_mapper.state.mapper119_ref().bank_select as u32 & 0x7_u32) as u8;
                nes.nes_mapper.state.mapper119().bank_values[reg as usize] = data;
                mapper119_update_banks(nes);
            }
            40960 => {
                nes.nes_mapper.state.mapper119().mirroring = (data as u32 & 1_u32) as u8;
                if nes.nes_rom.four_screen == 0 {
                    nes_ppu_screen_mirrors(
                        nes,
                        if nes.nes_mapper.state.mapper119_ref().mirroring != 0 {
                            NES_MIRROR_HORIZONTAL
                        } else {
                            NES_MIRROR_VERTICAL
                        },
                    );
                }
            }
            49152 => {
                nes.nes_mapper.state.mapper119().irq_latch = data;
            }
            49153 => {
                nes.nes_mapper.state.mapper119().irq_reload = 1_u8;
            }
            57344 => {
                nes.nes_mapper.state.mapper119().irq_enabled = 0_u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            57345 => {
                nes.nes_mapper.state.mapper119().irq_enabled = 1_u8;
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
        if nes.nes_mapper.state.mapper119_ref().irq_counter == 0
            || nes.nes_mapper.state.mapper119_ref().irq_reload != 0
        {
            nes.nes_mapper.state.mapper119().irq_counter =
                nes.nes_mapper.state.mapper119().irq_latch;
        } else {
            nes.nes_mapper.state.mapper119().irq_counter =
                nes.nes_mapper.state.mapper119().irq_counter.wrapping_sub(1);
        }
        if nes.nes_mapper.state.mapper119_ref().irq_counter == 0
            && nes.nes_mapper.state.mapper119_ref().irq_enabled != 0
        {
            nes_cpu_irq(nes);
        }
        nes.nes_mapper.state.mapper119().irq_reload = 0_u8;
    }
}
pub(crate) unsafe fn mapper119_state_reapply(nes: &mut nes) {
    unsafe {
        mapper119_update_banks(nes);
    }
}
pub unsafe fn nes_mapper119_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M119Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M119Write);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M119Hsync);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M119StateReapply);
    NES_OK
}
