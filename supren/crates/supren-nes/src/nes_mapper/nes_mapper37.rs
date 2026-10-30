/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_8k};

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
pub struct mapper37_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub outer: u8,
    pub wram_enable: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper37_update_banks(nes: &mut nes) {
    unsafe {
        let ex: u8 = nes.nes_mapper.state.mapper37_ref().outer;
        let prg_mode = (nes.nes_mapper.state.mapper37_ref().bank_select >> 6) & 1;
        let chr_mode = (nes.nes_mapper.state.mapper37_ref().bank_select >> 7) & 1;
        let prg_base = (ex.wrapping_shl(2) & 0x10) | (if ex & 3 == 3 { 8 } else { 0 });
        let prg_mask = ex.wrapping_shl(1) | 7;
        let total_prg = nes.nes_rom.prg_rom_size.wrapping_mul(2);
        let last = total_prg.wrapping_sub(1) as u8;
        let slast = total_prg.wrapping_sub(2) as u8;
        if prg_mode == 0 {
            nes_load_prgrom_8k(
                0_u8,
                u16::from(
                    prg_base | (nes.nes_mapper.state.mapper37_ref().bank_values[6] & prg_mask),
                ),
                nes,
            );
            nes_load_prgrom_8k(
                1_u8,
                u16::from(
                    prg_base | (nes.nes_mapper.state.mapper37_ref().bank_values[7] & prg_mask),
                ),
                nes,
            );
            nes_load_prgrom_8k(2_u8, u16::from(prg_base | (slast & prg_mask)), nes);
            nes_load_prgrom_8k(3_u8, u16::from(prg_base | (last & prg_mask)), nes);
        } else {
            nes_load_prgrom_8k(0_u8, u16::from(prg_base | (slast & prg_mask)), nes);
            nes_load_prgrom_8k(
                1_u8,
                u16::from(
                    prg_base | (nes.nes_mapper.state.mapper37_ref().bank_values[7] & prg_mask),
                ),
                nes,
            );
            nes_load_prgrom_8k(
                2_u8,
                u16::from(
                    prg_base | (nes.nes_mapper.state.mapper37_ref().bank_values[6] & prg_mask),
                ),
                nes,
            );
            nes_load_prgrom_8k(3_u8, u16::from(prg_base | (last & prg_mask)), nes);
        }
        if nes.nes_rom.chr_rom_size == 0 {
            return;
        }
        let chr_hi = u16::from(ex.wrapping_shl(5) & 0x80);
        if chr_mode == 0 {
            nes_load_chrrom_1k(
                0_u8,
                chr_hi | u16::from(nes.nes_mapper.state.mapper37_ref().bank_values[0] & 0xfe),
                nes,
            );
            nes_load_chrrom_1k(
                1_u8,
                chr_hi | u16::from(nes.nes_mapper.state.mapper37_ref().bank_values[0] | 1),
                nes,
            );
            nes_load_chrrom_1k(
                2_u8,
                chr_hi | u16::from(nes.nes_mapper.state.mapper37_ref().bank_values[1] & 0xfe),
                nes,
            );
            nes_load_chrrom_1k(
                3_u8,
                chr_hi | u16::from(nes.nes_mapper.state.mapper37_ref().bank_values[1] | 1),
                nes,
            );
            nes_load_chrrom_1k(
                4_u8,
                chr_hi | u16::from(nes.nes_mapper.state.mapper37_ref().bank_values[2]),
                nes,
            );
            nes_load_chrrom_1k(
                5_u8,
                chr_hi | u16::from(nes.nes_mapper.state.mapper37_ref().bank_values[3]),
                nes,
            );
            nes_load_chrrom_1k(
                6_u8,
                chr_hi | u16::from(nes.nes_mapper.state.mapper37_ref().bank_values[4]),
                nes,
            );
            nes_load_chrrom_1k(
                7_u8,
                chr_hi | u16::from(nes.nes_mapper.state.mapper37_ref().bank_values[5]),
                nes,
            );
        } else {
            nes_load_chrrom_1k(
                0_u8,
                chr_hi | u16::from(nes.nes_mapper.state.mapper37_ref().bank_values[2]),
                nes,
            );
            nes_load_chrrom_1k(
                1_u8,
                chr_hi | u16::from(nes.nes_mapper.state.mapper37_ref().bank_values[3]),
                nes,
            );
            nes_load_chrrom_1k(
                2_u8,
                chr_hi | u16::from(nes.nes_mapper.state.mapper37_ref().bank_values[4]),
                nes,
            );
            nes_load_chrrom_1k(
                3_u8,
                chr_hi | u16::from(nes.nes_mapper.state.mapper37_ref().bank_values[5]),
                nes,
            );
            nes_load_chrrom_1k(
                4_u8,
                chr_hi | u16::from(nes.nes_mapper.state.mapper37_ref().bank_values[0] & 0xfe),
                nes,
            );
            nes_load_chrrom_1k(
                5_u8,
                chr_hi | u16::from(nes.nes_mapper.state.mapper37_ref().bank_values[0] | 1),
                nes,
            );
            nes_load_chrrom_1k(
                6_u8,
                chr_hi | u16::from(nes.nes_mapper.state.mapper37_ref().bank_values[1] & 0xfe),
                nes,
            );
            nes_load_chrrom_1k(
                7_u8,
                chr_hi | u16::from(nes.nes_mapper.state.mapper37_ref().bank_values[1] | 1),
                nes,
            );
        };
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper37() = mapper37_t {
            bank_select: 0,
            bank_values: [0, 0, 0, 0, 0, 0, 0, 1],
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            outer: 0,
            wram_enable: 0,
        };
        if nes.nes_rom.chr_rom_size == 0 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        mapper37_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address & 0xe001 {
            32768 => {
                nes.nes_mapper.state.mapper37().bank_select = data;
                mapper37_update_banks(nes);
            }
            32769 => {
                let reg = nes.nes_mapper.state.mapper37_ref().bank_select & 0x7;
                nes.nes_mapper.state.mapper37().bank_values[usize::from(reg)] = data;
                mapper37_update_banks(nes);
            }
            40960 => {
                nes.nes_mapper.state.mapper37().mirroring = data & 1;
                if nes.nes_rom.four_screen == 0 {
                    nes_ppu_screen_mirrors(
                        nes,
                        if nes.nes_mapper.state.mapper37_ref().mirroring != 0 {
                            NES_MIRROR_HORIZONTAL
                        } else {
                            NES_MIRROR_VERTICAL
                        },
                    );
                }
            }
            40961 => {
                nes.nes_mapper.state.mapper37().wram_enable = u8::from(data & 0x80 != 0);
            }
            49152 => {
                nes.nes_mapper.state.mapper37().irq_latch = data;
            }
            49153 => {
                nes.nes_mapper.state.mapper37().irq_reload = 1_u8;
            }
            57344 => {
                nes.nes_mapper.state.mapper37().irq_enabled = 0_u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            57345 => {
                nes.nes_mapper.state.mapper37().irq_enabled = 1_u8;
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_sram(nes: &mut nes, _address: u16, data: u8) {
    unsafe {
        if nes.nes_mapper.state.mapper37_ref().wram_enable == 0 {
            return;
        }
        nes.nes_mapper.state.mapper37().outer = data & 0x7;
        mapper37_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_hsync(nes: &mut nes) {
    unsafe {
        if !nes.nes_ppu.mask.show_background() && !nes.nes_ppu.mask.show_sprites() {
            return;
        }
        if nes.nes_mapper.state.mapper37_ref().irq_counter == 0
            || nes.nes_mapper.state.mapper37_ref().irq_reload != 0
        {
            nes.nes_mapper.state.mapper37().irq_reload = 0_u8;
            nes.nes_mapper.state.mapper37().irq_counter = nes.nes_mapper.state.mapper37().irq_latch;
        } else {
            nes.nes_mapper.state.mapper37().irq_counter =
                nes.nes_mapper.state.mapper37().irq_counter.wrapping_sub(1);
        }
        if nes.nes_mapper.state.mapper37_ref().irq_counter == 0
            && nes.nes_mapper.state.mapper37_ref().irq_enabled != 0
        {
            nes_cpu_irq(nes);
        }
    }
}
pub unsafe fn nes_mapper37_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M37Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M37Write);
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M37Sram);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M37Hsync);
    NES_OK
}
