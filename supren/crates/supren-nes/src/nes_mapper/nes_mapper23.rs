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
pub struct mapper23_register_t {
    pub prg: [u8; 2],
    pub chr: [u8; 8],
    pub mirror: u8,
    pub prg_swap: u8,
    pub irq_enable: u8,
    pub irq_enable_ack: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_cycle_mode: u8,
    pub irq_cycle_accum: u16,
    pub vrc2b_mode: u8,
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper23_decode_addr(vrc2b_mode: u8, address: u16) -> u16 {
    let sub = if vrc2b_mode != 0 {
        address & 0x3
    } else {
        (address >> 2) & 0x3
    };
    (address & 0xf000) | sub
}
unsafe fn mapper23_update_prg(nes: &mut nes) {
    unsafe {
        let prg_banks = nes.nes_rom.prg_rom_size.wrapping_mul(2);
        if prg_banks == 0 {
            return;
        }
        let fixed_8k = if prg_banks > 1 {
            prg_banks.wrapping_sub(2)
        } else {
            0
        };
        if nes.nes_mapper.state.mapper23_ref().prg_swap & 0x2 != 0 {
            nes_load_prgrom_8k(0_u8, fixed_8k, nes);
            nes_load_prgrom_8k(
                2_u8,
                u16::from(nes.nes_mapper.state.mapper23_ref().prg[0]) % prg_banks,
                nes,
            );
        } else {
            nes_load_prgrom_8k(
                0_u8,
                u16::from(nes.nes_mapper.state.mapper23_ref().prg[0]) % prg_banks,
                nes,
            );
            nes_load_prgrom_8k(2_u8, fixed_8k, nes);
        }
        nes_load_prgrom_8k(
            1_u8,
            u16::from(nes.nes_mapper.state.mapper23_ref().prg[1]) % prg_banks,
            nes,
        );
        nes_load_prgrom_8k(3_u8, prg_banks.wrapping_sub(1), nes);
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper23() = mapper23_register_t {
            prg: [0; 2],
            chr: [0; 8],
            mirror: 0,
            prg_swap: 0,
            irq_enable: 0,
            irq_enable_ack: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_cycle_mode: 0,
            irq_cycle_accum: 0,
            vrc2b_mode: 0,
        };
        nes.nes_mapper.state.mapper23().prg[0_usize] = 0_u8;
        nes.nes_mapper.state.mapper23().prg[1_usize] = 1_u8;
        nes.nes_mapper.state.mapper23().vrc2b_mode = if nes.nes_rom.rom_crc == 0x39b68aa3_u32 {
            1
        } else {
            0
        };
        mapper23_update_prg(nes);
        if nes.nes_rom.chr_rom_size == 0 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        } else {
            for i in 0..8_u8 {
                nes_load_chrrom_1k(i, 0_u16, nes);
            }
        }
    }
}
unsafe fn mapper23_write_chr(nes: &mut nes, reg: u16, data: u8) {
    unsafe {
        if nes.nes_rom.chr_rom_size == 0 {
            return;
        }
        let nibble = reg & 1;
        let sub = (reg >> 1) & 1;
        let block = (reg >> 12).wrapping_sub(0xb);
        let idx = usize::from(block * 2 + sub);
        if nibble == 0 {
            nes.nes_mapper.state.mapper23().chr[idx] =
                (nes.nes_mapper.state.mapper23().chr[idx] & 0xf0) | (data & 0x0f);
        } else {
            nes.nes_mapper.state.mapper23().chr[idx] =
                (nes.nes_mapper.state.mapper23().chr[idx] & 0x0f) | ((data & 0x0f) << 4);
        }
        let chr_banks = nes.nes_rom.chr_rom_size.wrapping_mul(8);
        nes_load_chrrom_1k(
            idx as u8,
            u16::from(nes.nes_mapper.state.mapper23_ref().chr[idx]) % chr_banks,
            nes,
        );
    }
}
static mut vrc4_mirror_table: [u32; 4] = [
    NES_MIRROR_VERTICAL,
    NES_MIRROR_HORIZONTAL,
    NES_MIRROR_ONE_SCREEN0,
    NES_MIRROR_ONE_SCREEN1,
];
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        let reg: u16 =
            mapper23_decode_addr(nes.nes_mapper.state.mapper23_ref().vrc2b_mode, address);
        match reg & 0xf003 {
            32768..=32771 => {
                nes.nes_mapper.state.mapper23().prg[0] = data & 0x1f;
                mapper23_update_prg(nes);
            }
            40960..=40963 => {
                nes.nes_mapper.state.mapper23().prg[1] = data & 0x1f;
                mapper23_update_prg(nes);
            }
            36864 | 36865 => {
                nes.nes_mapper.state.mapper23().mirror = data & 0x3;
                if data != 0xff && nes.nes_rom.four_screen == 0 {
                    let mirror_type =
                        vrc4_mirror_table[nes.nes_mapper.state.mapper23_ref().mirror as usize];
                    nes_ppu_screen_mirrors(nes, mirror_type);
                }
            }
            36866 | 36867 => {
                nes.nes_mapper.state.mapper23().prg_swap = data & 0x2;
                mapper23_update_prg(nes);
            }
            45056 | 45057 | 45058 | 45059 | 49152 | 49153 | 49154 | 49155 | 53248 | 53249
            | 53250 | 53251 | 57344 | 57345 | 57346 | 57347 => {
                mapper23_write_chr(nes, reg, data);
            }
            61440 => {
                nes.nes_cpu.irq_pending = 0_u8;
                nes.nes_mapper.state.mapper23().irq_latch =
                    (nes.nes_mapper.state.mapper23().irq_latch & 0xf0) | (data & 0x0f);
            }
            61441 => {
                nes.nes_cpu.irq_pending = 0_u8;
                nes.nes_mapper.state.mapper23().irq_latch =
                    (nes.nes_mapper.state.mapper23().irq_latch & 0x0f) | ((data & 0x0f) << 4);
            }
            61442 => {
                nes.nes_cpu.irq_pending = 0_u8;
                nes.nes_mapper.state.mapper23().irq_cycle_accum = 0_u16;
                nes.nes_mapper.state.mapper23().irq_counter =
                    nes.nes_mapper.state.mapper23().irq_latch;
                nes.nes_mapper.state.mapper23().irq_cycle_mode = data & 0x4;
                nes.nes_mapper.state.mapper23().irq_enable = data & 0x2;
                nes.nes_mapper.state.mapper23().irq_enable_ack = data & 0x1;
            }
            61443 => {
                nes.nes_cpu.irq_pending = 0_u8;
                nes.nes_mapper.state.mapper23().irq_enable =
                    nes.nes_mapper.state.mapper23().irq_enable_ack;
            }
            _ => {}
        };
    }
}
unsafe fn mapper23_irq_tick(nes: &mut nes) {
    unsafe {
        if nes.nes_mapper.state.mapper23_ref().irq_counter == 0xff {
            nes.nes_mapper.state.mapper23().irq_counter = nes.nes_mapper.state.mapper23().irq_latch;
            nes_cpu_irq(nes);
        } else {
            nes.nes_mapper.state.mapper23().irq_counter =
                nes.nes_mapper.state.mapper23().irq_counter.wrapping_add(1);
        };
    }
}
pub(crate) unsafe fn nes_mapper_cpu_clock(nes: &mut nes, mut cycles: u16) {
    unsafe {
        if nes.nes_mapper.state.mapper23_ref().irq_enable == 0 {
            return;
        }
        if nes.nes_mapper.state.mapper23_ref().irq_cycle_mode != 0 {
            loop {
                let fresh0 = cycles;
                cycles = cycles.wrapping_sub(1);
                if !(fresh0 != 0) {
                    break;
                }
                mapper23_irq_tick(nes);
            }
            return;
        }
        nes.nes_mapper.state.mapper23().irq_cycle_accum = nes
            .nes_mapper
            .state
            .mapper23()
            .irq_cycle_accum
            .wrapping_add(cycles.wrapping_mul(3));
        while nes.nes_mapper.state.mapper23_ref().irq_cycle_accum >= 341 {
            nes.nes_mapper.state.mapper23().irq_cycle_accum -= 341;
            mapper23_irq_tick(nes);
        }
    }
}
pub unsafe fn nes_mapper23_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M23Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M23Write);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M23CpuClock);
    NES_OK
}
