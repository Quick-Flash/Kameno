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
pub struct mapper45_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
    pub regs: [u8; 4],
    pub latch_pos: u8,
    pub protect_index: u8,
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
#[inline]
unsafe fn mapper45_prg_bank(m: &mapper45_t, bank: u16) -> u16 {
    let mask: u16 = 0x3f ^ (u16::from(m.regs[3]) & 0x3f);
    let page: u16 = (bank & mask) | u16::from(m.regs[1]);
    if m.prg_bank_count != 0 {
        page % m.prg_bank_count
    } else {
        0
    }
}
#[inline]
unsafe fn mapper45_chr_bank(m: &mapper45_t, bank: u16) -> u16 {
    let chr_mask_bits: u8 = m.regs[2] & 0xf;
    let chr_mask: u16 = if chr_mask_bits < 8 {
        0
    } else {
        0xff >> (0xf - chr_mask_bits)
    };
    let page: u16 = (bank & chr_mask) | u16::from(m.regs[0]) | (u16::from(m.regs[2] & 0xf0) << 4);
    if m.chr_bank_count != 0 {
        page % m.chr_bank_count
    } else {
        0
    }
}
unsafe fn mapper45_load_chrrom_1k(nes: &mut nes, m: &mapper45_t, slot: u8, bank: u16) {
    unsafe {
        nes_load_chrrom_1k(slot, mapper45_chr_bank(m, bank), nes);
    }
}
unsafe fn mapper45_update_banks(nes: &mut nes) {
    unsafe {
        let m = *nes.nes_mapper.state.mapper45_ref();
        let prg_mode: u8 = (m.bank_select >> 6) & 1;
        let chr_mode: u8 = (m.bank_select >> 7) & 1;
        if prg_mode as u32 == 0_u32 {
            nes_load_prgrom_8k(
                0_u8,
                mapper45_prg_bank(&m, m.bank_values[6_usize] as u16),
                nes,
            );
            nes_load_prgrom_8k(
                1_u8,
                mapper45_prg_bank(&m, m.bank_values[7_usize] as u16),
                nes,
            );
            nes_load_prgrom_8k(2_u8, mapper45_prg_bank(&m, 0x3e_u16), nes);
            nes_load_prgrom_8k(3_u8, mapper45_prg_bank(&m, 0x3f_u16), nes);
        } else {
            nes_load_prgrom_8k(0_u8, mapper45_prg_bank(&m, 0x3e_u16), nes);
            nes_load_prgrom_8k(
                1_u8,
                mapper45_prg_bank(&m, m.bank_values[7_usize] as u16),
                nes,
            );
            nes_load_prgrom_8k(
                2_u8,
                mapper45_prg_bank(&m, m.bank_values[6_usize] as u16),
                nes,
            );
            nes_load_prgrom_8k(3_u8, mapper45_prg_bank(&m, 0x3f_u16), nes);
        }
        if m.chr_bank_count as u32 == 0_u32 {
            return;
        }
        if chr_mode as u32 == 0_u32 {
            mapper45_load_chrrom_1k(
                nes,
                &m,
                0_u8,
                (m.bank_values[0_usize] as u32 & 0xfe_u32) as u16,
            );
            mapper45_load_chrrom_1k(
                nes,
                &m,
                1_u8,
                (m.bank_values[0_usize] as u32 | 0x1_u32) as u16,
            );
            mapper45_load_chrrom_1k(
                nes,
                &m,
                2_u8,
                (m.bank_values[1_usize] as u32 & 0xfe_u32) as u16,
            );
            mapper45_load_chrrom_1k(
                nes,
                &m,
                3_u8,
                (m.bank_values[1_usize] as u32 | 0x1_u32) as u16,
            );
            mapper45_load_chrrom_1k(nes, &m, 4_u8, m.bank_values[2_usize] as u16);
            mapper45_load_chrrom_1k(nes, &m, 5_u8, m.bank_values[3_usize] as u16);
            mapper45_load_chrrom_1k(nes, &m, 6_u8, m.bank_values[4_usize] as u16);
            mapper45_load_chrrom_1k(nes, &m, 7_u8, m.bank_values[5_usize] as u16);
        } else {
            mapper45_load_chrrom_1k(nes, &m, 0_u8, m.bank_values[2_usize] as u16);
            mapper45_load_chrrom_1k(nes, &m, 1_u8, m.bank_values[3_usize] as u16);
            mapper45_load_chrrom_1k(nes, &m, 2_u8, m.bank_values[4_usize] as u16);
            mapper45_load_chrrom_1k(nes, &m, 3_u8, m.bank_values[5_usize] as u16);
            mapper45_load_chrrom_1k(
                nes,
                &m,
                4_u8,
                (m.bank_values[0_usize] as u32 & 0xfe_u32) as u16,
            );
            mapper45_load_chrrom_1k(
                nes,
                &m,
                5_u8,
                (m.bank_values[0_usize] as u32 | 0x1_u32) as u16,
            );
            mapper45_load_chrrom_1k(
                nes,
                &m,
                6_u8,
                (m.bank_values[1_usize] as u32 & 0xfe_u32) as u16,
            );
            mapper45_load_chrrom_1k(
                nes,
                &m,
                7_u8,
                (m.bank_values[1_usize] as u32 | 0x1_u32) as u16,
            );
        };
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper45() = mapper45_t {
            bank_select: 0,
            bank_values: [0; 8],
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            prg_bank_count: 0,
            chr_bank_count: 0,
            regs: [0; 4],
            latch_pos: 0,
            protect_index: 0,
        };
        nes.nes_mapper.state.mapper45().prg_bank_count =
            (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
        nes.nes_mapper.state.mapper45().chr_bank_count =
            (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
        nes.nes_mapper.state.mapper45().bank_values[0_usize] = 0_u8;
        nes.nes_mapper.state.mapper45().bank_values[1_usize] = 2_u8;
        nes.nes_mapper.state.mapper45().bank_values[2_usize] = 4_u8;
        nes.nes_mapper.state.mapper45().bank_values[3_usize] = 5_u8;
        nes.nes_mapper.state.mapper45().bank_values[4_usize] = 6_u8;
        nes.nes_mapper.state.mapper45().bank_values[5_usize] = 7_u8;
        nes.nes_mapper.state.mapper45().bank_values[6_usize] = 0_u8;
        nes.nes_mapper.state.mapper45().bank_values[7_usize] = 1_u8;
        nes.nes_mapper.state.mapper45().regs[2_usize] = 0xf_u8;
        if nes.nes_rom.chr_rom_size as u32 == 0_u32 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        mapper45_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xe001_u32 {
            32768 => {
                nes.nes_mapper.state.mapper45().bank_select = data;
                mapper45_update_banks(nes);
            }
            32769 => {
                let reg: u8 =
                    (nes.nes_mapper.state.mapper45_ref().bank_select as u32 & 0x7_u32) as u8;
                nes.nes_mapper.state.mapper45().bank_values[reg as usize] = data;
                mapper45_update_banks(nes);
            }
            40960 => {
                nes.nes_mapper.state.mapper45().mirroring = (data as u32 & 1_u32) as u8;
                if nes.nes_rom.four_screen == 0 {
                    let mirroring = if nes.nes_mapper.state.mapper45_ref().mirroring != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    };
                    nes_ppu_screen_mirrors(nes, mirroring);
                }
            }
            49152 => {
                nes.nes_mapper.state.mapper45().irq_latch = data;
            }
            49153 => {
                nes.nes_mapper.state.mapper45().irq_reload = 1_u8;
            }
            57344 => {
                nes.nes_mapper.state.mapper45().irq_enabled = 0_u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            57345 => {
                nes.nes_mapper.state.mapper45().irq_enabled = 1_u8;
            }
            40961 | _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_sram(nes: &mut nes, _address: u16, data: u8) {
    unsafe {
        if nes.nes_mapper.state.mapper45_ref().regs[3_usize] as u32 & 0x40_u32 == 0_u32 {
            {
                let m = nes.nes_mapper.state.mapper45();
                m.regs[(m.latch_pos as u32 & 3_u32) as usize] = data;
            }
            nes.nes_mapper.state.mapper45().latch_pos =
                ((nes.nes_mapper.state.mapper45().latch_pos as u32).wrapping_add(1_u32) & 3_u32)
                    as u8;
            mapper45_update_banks(nes);
        }
    }
}
pub(crate) unsafe fn nes_mapper_read_apu(nes: &mut nes, address: u16) -> u8 {
    unsafe {
        if address as u32 & 0xf000_u32 == 0x5000_u32 {
            let bit: u16 = ((1_u32)
                << (nes.nes_mapper.state.mapper45_ref().protect_index as u32 & 7_u32)
                    .wrapping_add(4_u32)) as u16;
            return if address & (bit | bit.wrapping_sub(1)) != 0 {
                1
            } else {
                0
            };
        }
        0_u8
    }
}
pub(crate) unsafe fn nes_mapper_hsync(nes: &mut nes) {
    unsafe {
        if !nes.nes_ppu.mask.show_background() && !nes.nes_ppu.mask.show_sprites() {
            return;
        }
        if nes.nes_mapper.state.mapper45_ref().irq_counter == 0
            || nes.nes_mapper.state.mapper45_ref().irq_reload != 0
        {
            nes.nes_mapper.state.mapper45().irq_counter = nes.nes_mapper.state.mapper45().irq_latch;
        } else {
            nes.nes_mapper.state.mapper45().irq_counter =
                nes.nes_mapper.state.mapper45().irq_counter.wrapping_sub(1);
        }
        if nes.nes_mapper.state.mapper45_ref().irq_counter == 0
            && nes.nes_mapper.state.mapper45_ref().irq_enabled != 0
        {
            nes_cpu_irq(nes);
        }
        nes.nes_mapper.state.mapper45().irq_reload = 0_u8;
    }
}
pub unsafe fn nes_mapper45_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M45Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M45Write);
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M45Sram);
    nes.nes_mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::M45ReadApu);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M45Hsync);
    NES_OK
}
