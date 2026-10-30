/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_8k, nes_load_prgrom_32k};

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
pub struct mapper116_t {
    pub mode: u8,
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub mmc1_shift: u8,
    pub mmc1_count: u8,
    pub mmc1_regs: [u8; 4],
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper116_update_mmc3(nes: &mut nes) {
    unsafe {
        let mut prg8: u8 = nes.nes_mapper.state.mapper116_ref().prg_bank_count;
        if prg8 as u32 == 0_u32 {
            prg8 = 1_u8;
        }
        let mut chr: u8 = nes.nes_mapper.state.mapper116_ref().chr_bank_count;
        if chr as u32 == 0_u32 {
            chr = 1_u8;
        }
        let prg_mode: u8 = (nes.nes_mapper.state.mapper116_ref().bank_select >> 6) & 1;
        if prg_mode as u32 == 0_u32 {
            nes_load_prgrom_8k(
                0_u8,
                (nes.nes_mapper.state.mapper116_ref().bank_values[6] % prg8) as u16,
                nes,
            );
            nes_load_prgrom_8k(
                1_u8,
                (nes.nes_mapper.state.mapper116_ref().bank_values[7] % prg8) as u16,
                nes,
            );
            nes_load_prgrom_8k(
                2_u8,
                (prg8 as u32).wrapping_sub(2_u32).wrapping_rem(prg8 as u32) as u8 as u16,
                nes,
            );
            nes_load_prgrom_8k(
                3_u8,
                (prg8 as u32).wrapping_sub(1_u32).wrapping_rem(prg8 as u32) as u8 as u16,
                nes,
            );
        } else {
            nes_load_prgrom_8k(
                0_u8,
                (prg8 as u32).wrapping_sub(2_u32).wrapping_rem(prg8 as u32) as u8 as u16,
                nes,
            );
            nes_load_prgrom_8k(
                1_u8,
                (nes.nes_mapper.state.mapper116_ref().bank_values[7] % prg8) as u16,
                nes,
            );
            nes_load_prgrom_8k(
                2_u8,
                (nes.nes_mapper.state.mapper116_ref().bank_values[6] % prg8) as u16,
                nes,
            );
            nes_load_prgrom_8k(
                3_u8,
                (prg8 as u32).wrapping_sub(1_u32).wrapping_rem(prg8 as u32) as u8 as u16,
                nes,
            );
        }
        let chr_mode: u8 = (nes.nes_mapper.state.mapper116_ref().bank_select >> 7) & 1;
        if chr_mode as u32 == 0_u32 {
            nes_load_chrrom_1k(
                0_u8,
                u16::from((nes.nes_mapper.state.mapper116_ref().bank_values[0] & 0xfe) % chr),
                nes,
            );
            nes_load_chrrom_1k(
                1_u8,
                u16::from((nes.nes_mapper.state.mapper116_ref().bank_values[0] | 1) % chr),
                nes,
            );
            nes_load_chrrom_1k(
                2_u8,
                u16::from((nes.nes_mapper.state.mapper116_ref().bank_values[1] & 0xfe) % chr),
                nes,
            );
            nes_load_chrrom_1k(
                3_u8,
                u16::from((nes.nes_mapper.state.mapper116_ref().bank_values[1] | 1) % chr),
                nes,
            );
            nes_load_chrrom_1k(
                4_u8,
                u16::from(nes.nes_mapper.state.mapper116_ref().bank_values[2] % chr),
                nes,
            );
            nes_load_chrrom_1k(
                5_u8,
                u16::from(nes.nes_mapper.state.mapper116_ref().bank_values[3] % chr),
                nes,
            );
            nes_load_chrrom_1k(
                6_u8,
                u16::from(nes.nes_mapper.state.mapper116_ref().bank_values[4] % chr),
                nes,
            );
            nes_load_chrrom_1k(
                7_u8,
                u16::from(nes.nes_mapper.state.mapper116_ref().bank_values[5] % chr),
                nes,
            );
        } else {
            nes_load_chrrom_1k(
                0_u8,
                u16::from(nes.nes_mapper.state.mapper116_ref().bank_values[2] % chr),
                nes,
            );
            nes_load_chrrom_1k(
                1_u8,
                u16::from(nes.nes_mapper.state.mapper116_ref().bank_values[3] % chr),
                nes,
            );
            nes_load_chrrom_1k(
                2_u8,
                u16::from(nes.nes_mapper.state.mapper116_ref().bank_values[4] % chr),
                nes,
            );
            nes_load_chrrom_1k(
                3_u8,
                u16::from(nes.nes_mapper.state.mapper116_ref().bank_values[5] % chr),
                nes,
            );
            nes_load_chrrom_1k(
                4_u8,
                u16::from((nes.nes_mapper.state.mapper116_ref().bank_values[0] & 0xfe) % chr),
                nes,
            );
            nes_load_chrrom_1k(
                5_u8,
                u16::from((nes.nes_mapper.state.mapper116_ref().bank_values[0] | 1) % chr),
                nes,
            );
            nes_load_chrrom_1k(
                6_u8,
                u16::from((nes.nes_mapper.state.mapper116_ref().bank_values[1] & 0xfe) % chr),
                nes,
            );
            nes_load_chrrom_1k(
                7_u8,
                u16::from((nes.nes_mapper.state.mapper116_ref().bank_values[1] | 1) % chr),
                nes,
            );
        }
        if nes.nes_rom.four_screen == 0 {
            nes_ppu_screen_mirrors(
                nes,
                if nes.nes_mapper.state.mapper116_ref().mirroring != 0 {
                    NES_MIRROR_HORIZONTAL
                } else {
                    NES_MIRROR_VERTICAL
                },
            );
        }
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper116() = mapper116_t {
            mode: 0,
            bank_select: 0,
            bank_values: [0; 8],
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            mmc1_shift: 0,
            mmc1_count: 0,
            mmc1_regs: [0; 4],
            prg_bank_count: 0,
            chr_bank_count: 0,
        };
        nes.nes_mapper.state.mapper116().prg_bank_count =
            (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8;
        nes.nes_mapper.state.mapper116().chr_bank_count =
            (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8;
        nes.nes_mapper.state.mapper116().mode = 1_u8;
        mapper116_update_mmc3(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if data as u32 & 0x80_u32 != 0 {
            nes.nes_mapper.state.mapper116().mode = (data >> 5) & 0x3;
        }
        if nes.nes_mapper.state.mapper116_ref().mode as u32 == 1_u32 {
            match address as u32 & 0xe001_u32 {
                32768 => {
                    nes.nes_mapper.state.mapper116().bank_select = data;
                    mapper116_update_mmc3(nes);
                }
                32769 => {
                    if (nes.nes_mapper.state.mapper116_ref().bank_select as u32 & 0x7_u32) < 8_u32 {
                        {
                            let m = nes.nes_mapper.state.mapper116();
                            m.bank_values[(m.bank_select as u32 & 0x7_u32) as usize] = data;
                        }
                    }
                    mapper116_update_mmc3(nes);
                }
                40960 => {
                    nes.nes_mapper.state.mapper116().mirroring = (data as u32 & 0x1_u32) as u8;
                    mapper116_update_mmc3(nes);
                }
                49152 => {
                    nes.nes_mapper.state.mapper116().irq_latch = data;
                }
                49153 => {
                    nes.nes_mapper.state.mapper116().irq_reload = 1_u8;
                }
                57344 => {
                    nes.nes_mapper.state.mapper116().irq_enabled = 0_u8;
                    nes.nes_cpu.irq_pending = 0_u8;
                }
                57345 => {
                    nes.nes_mapper.state.mapper116().irq_enabled = 1_u8;
                }
                _ => {}
            }
        } else {
            nes_load_prgrom_32k(0_u8, 0_u16, nes);
        };
    }
}
pub(crate) unsafe fn nes_mapper_hsync(nes: &mut nes) {
    unsafe {
        if nes.nes_mapper.state.mapper116_ref().mode as u32 != 1_u32 {
            return;
        }
        if nes.nes_mapper.state.mapper116_ref().irq_reload != 0
            || nes.nes_mapper.state.mapper116_ref().irq_counter == 0
        {
            nes.nes_mapper.state.mapper116().irq_counter =
                nes.nes_mapper.state.mapper116().irq_latch;
            nes.nes_mapper.state.mapper116().irq_reload = 0_u8;
        } else {
            nes.nes_mapper.state.mapper116().irq_counter =
                nes.nes_mapper.state.mapper116().irq_counter.wrapping_sub(1);
        }
        if nes.nes_mapper.state.mapper116_ref().irq_counter == 0
            && nes.nes_mapper.state.mapper116_ref().irq_enabled != 0
        {
            nes_cpu_irq(nes);
        }
    }
}
pub unsafe fn nes_mapper116_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M116Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M116Write);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M116Hsync);
    NES_OK
}
