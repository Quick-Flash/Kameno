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
pub struct mapper47_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
    pub outer: u8,
    pub wram_enable: u8,
    pub wram_write_protect: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper47_update_banks(nes: &mut nes) {
    unsafe {
        let prg_mode: u8 = (nes.nes_mapper.state.mapper47_ref().bank_select >> 6) & 1;
        let chr_mode: u8 = (nes.nes_mapper.state.mapper47_ref().bank_select >> 7) & 1;
        let mut half_prg: u16 =
            (nes.nes_mapper.state.mapper47_ref().prg_bank_count as u32).wrapping_div(2_u32) as u16;
        let mut half_chr: u16 =
            (nes.nes_mapper.state.mapper47_ref().chr_bank_count as u32).wrapping_div(2_u32) as u16;
        if half_prg as u32 == 0_u32 {
            half_prg = 1_u16;
        }
        if half_chr as u32 == 0_u32 {
            half_chr = 1_u16;
        }
        let prg_off: u16 = (nes.nes_mapper.state.mapper47_ref().outer as u32 & 1_u32)
            .wrapping_mul(half_prg as u32) as u16;
        let chr_off: u16 = (nes.nes_mapper.state.mapper47_ref().outer as u32 & 1_u32)
            .wrapping_mul(half_chr as u32) as u16;
        let last: u16 = prg_off.wrapping_add(half_prg).wrapping_sub(1);
        let slast: u16 = prg_off.wrapping_add(half_prg).wrapping_sub(2);
        if prg_mode as u32 == 0_u32 {
            nes_load_prgrom_8k(
                0_u8,
                (prg_off as u32).wrapping_add(
                    nes.nes_mapper.state.mapper47_ref().bank_values[6_usize] as u32 & 0xf_u32,
                ) as u16,
                nes,
            );
            nes_load_prgrom_8k(
                1_u8,
                (prg_off as u32).wrapping_add(
                    nes.nes_mapper.state.mapper47_ref().bank_values[7_usize] as u32 & 0xf_u32,
                ) as u16,
                nes,
            );
            nes_load_prgrom_8k(2_u8, slast, nes);
            nes_load_prgrom_8k(3_u8, last, nes);
        } else {
            nes_load_prgrom_8k(0_u8, slast, nes);
            nes_load_prgrom_8k(
                1_u8,
                (prg_off as u32).wrapping_add(
                    nes.nes_mapper.state.mapper47_ref().bank_values[7_usize] as u32 & 0xf_u32,
                ) as u16,
                nes,
            );
            nes_load_prgrom_8k(
                2_u8,
                (prg_off as u32).wrapping_add(
                    nes.nes_mapper.state.mapper47_ref().bank_values[6_usize] as u32 & 0xf_u32,
                ) as u16,
                nes,
            );
            nes_load_prgrom_8k(3_u8, last, nes);
        }
        if nes.nes_mapper.state.mapper47_ref().chr_bank_count as u32 == 0_u32 {
            return;
        }
        if chr_mode as u32 == 0_u32 {
            nes_load_chrrom_1k(
                0_u8,
                (chr_off as u32).wrapping_add(
                    nes.nes_mapper.state.mapper47_ref().bank_values[0_usize] as u32 & 0x7e_u32,
                ) as u16,
                nes,
            );
            nes_load_chrrom_1k(
                1_u8,
                (chr_off as u32).wrapping_add(
                    nes.nes_mapper.state.mapper47_ref().bank_values[0_usize] as u32 | 0x1_u32,
                ) as u16,
                nes,
            );
            nes_load_chrrom_1k(
                2_u8,
                (chr_off as u32).wrapping_add(
                    nes.nes_mapper.state.mapper47_ref().bank_values[1_usize] as u32 & 0x7e_u32,
                ) as u16,
                nes,
            );
            nes_load_chrrom_1k(
                3_u8,
                (chr_off as u32).wrapping_add(
                    nes.nes_mapper.state.mapper47_ref().bank_values[1_usize] as u32 | 0x1_u32,
                ) as u16,
                nes,
            );
            nes_load_chrrom_1k(
                4_u8,
                (chr_off as u32).wrapping_add(
                    nes.nes_mapper.state.mapper47_ref().bank_values[2_usize] as u32 & 0x7f_u32,
                ) as u16,
                nes,
            );
            nes_load_chrrom_1k(
                5_u8,
                (chr_off as u32).wrapping_add(
                    nes.nes_mapper.state.mapper47_ref().bank_values[3_usize] as u32 & 0x7f_u32,
                ) as u16,
                nes,
            );
            nes_load_chrrom_1k(
                6_u8,
                (chr_off as u32).wrapping_add(
                    nes.nes_mapper.state.mapper47_ref().bank_values[4_usize] as u32 & 0x7f_u32,
                ) as u16,
                nes,
            );
            nes_load_chrrom_1k(
                7_u8,
                (chr_off as u32).wrapping_add(
                    nes.nes_mapper.state.mapper47_ref().bank_values[5_usize] as u32 & 0x7f_u32,
                ) as u16,
                nes,
            );
        } else {
            nes_load_chrrom_1k(
                0_u8,
                (chr_off as u32).wrapping_add(
                    nes.nes_mapper.state.mapper47_ref().bank_values[2_usize] as u32 & 0x7f_u32,
                ) as u16,
                nes,
            );
            nes_load_chrrom_1k(
                1_u8,
                (chr_off as u32).wrapping_add(
                    nes.nes_mapper.state.mapper47_ref().bank_values[3_usize] as u32 & 0x7f_u32,
                ) as u16,
                nes,
            );
            nes_load_chrrom_1k(
                2_u8,
                (chr_off as u32).wrapping_add(
                    nes.nes_mapper.state.mapper47_ref().bank_values[4_usize] as u32 & 0x7f_u32,
                ) as u16,
                nes,
            );
            nes_load_chrrom_1k(
                3_u8,
                (chr_off as u32).wrapping_add(
                    nes.nes_mapper.state.mapper47_ref().bank_values[5_usize] as u32 & 0x7f_u32,
                ) as u16,
                nes,
            );
            nes_load_chrrom_1k(
                4_u8,
                (chr_off as u32).wrapping_add(
                    nes.nes_mapper.state.mapper47_ref().bank_values[0_usize] as u32 & 0x7e_u32,
                ) as u16,
                nes,
            );
            nes_load_chrrom_1k(
                5_u8,
                (chr_off as u32).wrapping_add(
                    nes.nes_mapper.state.mapper47_ref().bank_values[0_usize] as u32 | 0x1_u32,
                ) as u16,
                nes,
            );
            nes_load_chrrom_1k(
                6_u8,
                (chr_off as u32).wrapping_add(
                    nes.nes_mapper.state.mapper47_ref().bank_values[1_usize] as u32 & 0x7e_u32,
                ) as u16,
                nes,
            );
            nes_load_chrrom_1k(
                7_u8,
                (chr_off as u32).wrapping_add(
                    nes.nes_mapper.state.mapper47_ref().bank_values[1_usize] as u32 | 0x1_u32,
                ) as u16,
                nes,
            );
        };
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper47() = mapper47_t {
            bank_select: 0,
            bank_values: [0; 8],
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            prg_bank_count: nes.nes_rom.prg_rom_size.wrapping_mul(2),
            chr_bank_count: nes.nes_rom.chr_rom_size.wrapping_mul(8),
            outer: 0,
            wram_enable: 0,
            wram_write_protect: 0,
        };
        nes.nes_mapper.state.mapper47().bank_values[7] = 1;
        if nes.nes_rom.chr_rom_size == 0 {
            nes_load_chrrom_8k(0, 0, nes);
        }
        mapper47_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xe001_u32 {
            32768 => {
                nes.nes_mapper.state.mapper47().bank_select = data;
                mapper47_update_banks(nes);
            }
            32769 => {
                let reg: u8 =
                    (nes.nes_mapper.state.mapper47_ref().bank_select as u32 & 0x7_u32) as u8;
                nes.nes_mapper.state.mapper47().bank_values[reg as usize] = data;
                mapper47_update_banks(nes);
            }
            40960 => {
                nes.nes_mapper.state.mapper47().mirroring = (data as u32 & 1_u32) as u8;
                if nes.nes_rom.four_screen == 0 {
                    nes_ppu_screen_mirrors(
                        nes,
                        if nes.nes_mapper.state.mapper47_ref().mirroring != 0 {
                            NES_MIRROR_HORIZONTAL
                        } else {
                            NES_MIRROR_VERTICAL
                        },
                    );
                }
            }
            40961 => {
                nes.nes_mapper.state.mapper47().wram_enable = (if data as u32 & 0x80_u32 != 0 {
                    1_u32
                } else {
                    0_u32
                }) as u8;
                nes.nes_mapper.state.mapper47().wram_write_protect = (if data as u32 & 0x40_u32 != 0
                {
                    1_u32
                } else {
                    0_u32
                }) as u8;
            }
            49152 => {
                nes.nes_mapper.state.mapper47().irq_latch = data;
            }
            49153 => {
                nes.nes_mapper.state.mapper47().irq_reload = 1_u8;
            }
            57344 => {
                nes.nes_mapper.state.mapper47().irq_enabled = 0_u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            57345 => {
                nes.nes_mapper.state.mapper47().irq_enabled = 1_u8;
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_sram(nes: &mut nes, _address: u16, data: u8) {
    unsafe {
        if nes.nes_mapper.state.mapper47_ref().wram_enable != 0
            && nes.nes_mapper.state.mapper47_ref().wram_write_protect == 0
        {
            nes.nes_mapper.state.mapper47().outer = (data as u32 & 0x1_u32) as u8;
            mapper47_update_banks(nes);
        }
    }
}
pub(crate) unsafe fn nes_mapper_read_sram(nes: &mut nes, _address: u16) -> u8 {
    unsafe { nes.nes_mapper.state.mapper47_ref().outer }
}
pub(crate) unsafe fn nes_mapper_hsync(nes: &mut nes) {
    unsafe {
        if !nes.nes_ppu.mask.show_background() && !nes.nes_ppu.mask.show_sprites() {
            return;
        }
        if nes.nes_mapper.state.mapper47_ref().irq_counter == 0
            || nes.nes_mapper.state.mapper47_ref().irq_reload != 0
        {
            nes.nes_mapper.state.mapper47().irq_counter = nes.nes_mapper.state.mapper47().irq_latch;
        } else {
            nes.nes_mapper.state.mapper47().irq_counter =
                nes.nes_mapper.state.mapper47().irq_counter.wrapping_sub(1);
        }
        if nes.nes_mapper.state.mapper47_ref().irq_counter == 0
            && nes.nes_mapper.state.mapper47_ref().irq_enabled != 0
        {
            nes_cpu_irq(nes);
        }
        nes.nes_mapper.state.mapper47().irq_reload = 0_u8;
    }
}
pub unsafe fn nes_mapper47_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M47Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M47Write);
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M47Sram);
    nes.nes_mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::M47ReadSram);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M47Hsync);
    NES_OK
}
