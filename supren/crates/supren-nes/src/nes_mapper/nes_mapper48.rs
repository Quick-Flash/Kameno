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
pub struct mapper48_t {
    pub prg: [u8; 2],
    pub chr2: [u8; 2],
    pub chr1: [u8; 4],
    pub mirror: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper48_update_banks(nes: &mut nes) {
    unsafe {
        let last: u8 =
            (nes.nes_mapper.state.mapper48_ref().prg_bank_count as u32).wrapping_sub(1_u32) as u8;
        let slast: u8 =
            (nes.nes_mapper.state.mapper48_ref().prg_bank_count as u32).wrapping_sub(2_u32) as u8;
        nes_load_prgrom_8k(
            0_u8,
            (nes.nes_mapper.state.mapper48_ref().prg[0]
                % nes.nes_mapper.state.mapper48_ref().prg_bank_count) as u16,
            nes,
        );
        nes_load_prgrom_8k(
            1_u8,
            (nes.nes_mapper.state.mapper48_ref().prg[1]
                % nes.nes_mapper.state.mapper48_ref().prg_bank_count) as u16,
            nes,
        );
        nes_load_prgrom_8k(2_u8, slast as u16, nes);
        nes_load_prgrom_8k(3_u8, last as u16, nes);
        if nes.nes_mapper.state.mapper48_ref().chr_bank_count as u32 == 0_u32 {
            return;
        }
        nes_load_chrrom_1k(
            0_u8,
            (nes.nes_mapper.state.mapper48_ref().chr2[0_usize] as u32)
                .wrapping_mul(2_u32)
                .wrapping_rem(nes.nes_mapper.state.mapper48_ref().chr_bank_count as u32)
                as u8 as u16,
            nes,
        );
        nes_load_chrrom_1k(
            1_u8,
            (nes.nes_mapper.state.mapper48_ref().chr2[0_usize] as u32)
                .wrapping_mul(2_u32)
                .wrapping_add(1_u32)
                .wrapping_rem(nes.nes_mapper.state.mapper48_ref().chr_bank_count as u32)
                as u8 as u16,
            nes,
        );
        nes_load_chrrom_1k(
            2_u8,
            (nes.nes_mapper.state.mapper48_ref().chr2[1_usize] as u32)
                .wrapping_mul(2_u32)
                .wrapping_rem(nes.nes_mapper.state.mapper48_ref().chr_bank_count as u32)
                as u8 as u16,
            nes,
        );
        nes_load_chrrom_1k(
            3_u8,
            (nes.nes_mapper.state.mapper48_ref().chr2[1_usize] as u32)
                .wrapping_mul(2_u32)
                .wrapping_add(1_u32)
                .wrapping_rem(nes.nes_mapper.state.mapper48_ref().chr_bank_count as u32)
                as u8 as u16,
            nes,
        );
        let mut i: u8 = 0_u8;
        while (i as u32) < 4_u32 {
            nes_load_chrrom_1k(
                (4_u32).wrapping_add(i as u32) as u8,
                (nes.nes_mapper.state.mapper48_ref().chr1[i as usize]
                    % nes.nes_mapper.state.mapper48_ref().chr_bank_count) as u16,
                nes,
            );
            i = i.wrapping_add(1);
        }
        if nes.nes_rom.four_screen == 0 {
            nes_ppu_screen_mirrors(
                nes,
                (if nes.nes_mapper.state.mapper48_ref().mirror as u32 & 0x40_u32 != 0 {
                    NES_MIRROR_HORIZONTAL
                } else {
                    NES_MIRROR_VERTICAL
                }) as u32,
            );
        }
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper48() = mapper48_t {
            prg: [0; 2],
            chr2: [0; 2],
            chr1: [0; 4],
            mirror: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_enabled: 0,
            prg_bank_count: (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8,
            chr_bank_count: (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8,
        };
        mapper48_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xe003_u32 {
            32768 => {
                nes.nes_mapper.state.mapper48().prg[0_usize] = (data as u32 & 0x3f_u32) as u8;
                mapper48_update_banks(nes);
            }
            32769 => {
                nes.nes_mapper.state.mapper48().prg[1_usize] = (data as u32 & 0x3f_u32) as u8;
                mapper48_update_banks(nes);
            }
            32770 => {
                nes.nes_mapper.state.mapper48().chr2[0_usize] = data;
                mapper48_update_banks(nes);
            }
            32771 => {
                nes.nes_mapper.state.mapper48().chr2[1_usize] = data;
                mapper48_update_banks(nes);
            }
            40960 => {
                nes.nes_mapper.state.mapper48().chr1[0_usize] = data;
                mapper48_update_banks(nes);
            }
            40961 => {
                nes.nes_mapper.state.mapper48().chr1[1_usize] = data;
                mapper48_update_banks(nes);
            }
            40962 => {
                nes.nes_mapper.state.mapper48().chr1[2_usize] = data;
                mapper48_update_banks(nes);
            }
            40963 => {
                nes.nes_mapper.state.mapper48().chr1[3_usize] = data;
                mapper48_update_banks(nes);
            }
            49152 => {
                nes.nes_mapper.state.mapper48().mirror = data;
                mapper48_update_banks(nes);
            }
            49153 => {
                nes.nes_mapper.state.mapper48().irq_latch = data;
            }
            49154 => {
                nes.nes_mapper.state.mapper48().irq_counter =
                    nes.nes_mapper.state.mapper48().irq_latch;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            49155 => {
                nes.nes_mapper.state.mapper48().irq_enabled = 1_u8;
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_hsync(nes: &mut nes) {
    unsafe {
        if nes.nes_mapper.state.mapper48_ref().irq_enabled == 0 {
            return;
        }
        if nes.nes_mapper.state.mapper48_ref().irq_counter as u32 == 0xff_u32 {
            nes.nes_mapper.state.mapper48().irq_counter = nes.nes_mapper.state.mapper48().irq_latch;
            nes.nes_mapper.state.mapper48().irq_enabled = 0_u8;
            nes_cpu_irq(nes);
        } else {
            nes.nes_mapper.state.mapper48().irq_counter =
                nes.nes_mapper.state.mapper48().irq_counter.wrapping_add(1);
        };
    }
}
pub unsafe fn nes_mapper48_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M48Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M48Write);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M48Hsync);
    NES_OK
}
