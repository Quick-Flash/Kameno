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
pub struct mapper245_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub prg_ram_protect: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
    pub chr_ram: [u8; 8192],
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper245_load_prg8k(nes: &mut nes, count: u16, slot: u8, page: u16) {
    if count as u32 == 0_u32 {
        return;
    }
    nes_load_prgrom_8k(slot, (page as i32 % count as i32) as u16, nes);
}
unsafe fn mapper245_load_chr1k(nes: &mut nes, m: &mapper245_t, slot: u8, bank: u16) {
    if m.chr_bank_count as u32 > 0_u32 {
        nes_load_chrrom_1k(slot, (bank as i32 % m.chr_bank_count as i32) as u16, nes);
    }
}
unsafe fn mapper245_update_banks(nes: &mut nes) {
    unsafe {
        let m = *nes.nes_mapper.state.mapper245_ref();
        let prg_mode: u8 = ((m.bank_select as i32 >> 6_i32) as u32 & 1_u32) as u8;
        let chr_mode: u8 = ((m.bank_select as i32 >> 7_i32) as u32 & 1_u32) as u8;
        let or_value: u8 = (if m.bank_values[0_usize] as u32 & 0x2_u32 != 0 {
            0x40_u32
        } else {
            0_u32
        }) as u8;
        let r6: u16 = (m.bank_values[6_usize] as u32 & 0x3f_u32 | or_value as u32) as u16;
        let r7: u16 = (m.bank_values[7_usize] as u32 & 0x3f_u32 | or_value as u32) as u16;
        let count: u16 = (if m.prg_bank_count as u32 != 0_u32 {
            m.prg_bank_count as u32
        } else {
            1_u32
        }) as u16;
        let last_block_page: u16 = (if count as u32 >= 0x40_u32 {
            (0x3f_u32 | or_value as u32) as u16 as i32
        } else {
            (count as u32).wrapping_sub(1_u32) as u16 as i32
        }) as u16;
        if prg_mode as u32 == 0_u32 {
            mapper245_load_prg8k(nes, count, 0_u8, r6);
            mapper245_load_prg8k(nes, count, 1_u8, r7);
            mapper245_load_prg8k(
                nes,
                count,
                2_u8,
                (last_block_page as u32).wrapping_sub(1_u32) as u16,
            );
            mapper245_load_prg8k(nes, count, 3_u8, last_block_page);
        } else {
            mapper245_load_prg8k(
                nes,
                count,
                0_u8,
                (last_block_page as u32).wrapping_sub(1_u32) as u16,
            );
            mapper245_load_prg8k(nes, count, 1_u8, r7);
            mapper245_load_prg8k(nes, count, 2_u8, r6);
            mapper245_load_prg8k(nes, count, 3_u8, last_block_page);
        }
        if nes.nes_rom.chr_rom_size as u32 == 0_u32 {
            let mut i: u8 = 0;
            while (i as u32) < 4_u32 {
                let page_offset = u32::from(i) * 1024;
                let (lower, upper) = if chr_mode as u32 != 0_u32 {
                    (4096 + page_offset, page_offset)
                } else {
                    (page_offset, 4096 + page_offset)
                };
                nes.chr_offsets[i as usize] = lower;
                nes.chr_offsets[i as usize + 4] = upper;
                nes.nes_ppu.banks.pattern[i as usize] = crate::nes::PpuPatternBank::Delegated;
                nes.nes_ppu.banks.pattern[i as usize + 4] = crate::nes::PpuPatternBank::Delegated;
                i = i.wrapping_add(1);
            }
            return;
        }
        if chr_mode as u32 == 0_u32 {
            mapper245_load_chr1k(
                nes,
                &m,
                0_u8,
                (m.bank_values[0_usize] as u32 & 0xfe_u32) as u16,
            );
            mapper245_load_chr1k(
                nes,
                &m,
                1_u8,
                (m.bank_values[0_usize] as u32 | 0x1_u32) as u16,
            );
            mapper245_load_chr1k(
                nes,
                &m,
                2_u8,
                (m.bank_values[1_usize] as u32 & 0xfe_u32) as u16,
            );
            mapper245_load_chr1k(
                nes,
                &m,
                3_u8,
                (m.bank_values[1_usize] as u32 | 0x1_u32) as u16,
            );
            mapper245_load_chr1k(nes, &m, 4_u8, m.bank_values[2_usize] as u16);
            mapper245_load_chr1k(nes, &m, 5_u8, m.bank_values[3_usize] as u16);
            mapper245_load_chr1k(nes, &m, 6_u8, m.bank_values[4_usize] as u16);
            mapper245_load_chr1k(nes, &m, 7_u8, m.bank_values[5_usize] as u16);
        } else {
            mapper245_load_chr1k(nes, &m, 0_u8, m.bank_values[2_usize] as u16);
            mapper245_load_chr1k(nes, &m, 1_u8, m.bank_values[3_usize] as u16);
            mapper245_load_chr1k(nes, &m, 2_u8, m.bank_values[4_usize] as u16);
            mapper245_load_chr1k(nes, &m, 3_u8, m.bank_values[5_usize] as u16);
            mapper245_load_chr1k(
                nes,
                &m,
                4_u8,
                (m.bank_values[0_usize] as u32 & 0xfe_u32) as u16,
            );
            mapper245_load_chr1k(
                nes,
                &m,
                5_u8,
                (m.bank_values[0_usize] as u32 | 0x1_u32) as u16,
            );
            mapper245_load_chr1k(
                nes,
                &m,
                6_u8,
                (m.bank_values[1_usize] as u32 & 0xfe_u32) as u16,
            );
            mapper245_load_chr1k(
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
        *nes.nes_mapper.state.mapper245() = mapper245_t {
            bank_select: 0,
            bank_values: [0; 8],
            mirroring: 0,
            prg_ram_protect: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            prg_bank_count: 0,
            chr_bank_count: 0,
            chr_ram: [0; 8192],
        };
        nes.nes_mapper.state.mapper245().prg_bank_count =
            (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
        nes.nes_mapper.state.mapper245().chr_bank_count =
            (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
        nes.nes_mapper.state.mapper245().bank_values[6_usize] = 0_u8;
        nes.nes_mapper.state.mapper245().bank_values[7_usize] = 1_u8;
        mapper245_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xe001_u32 {
            32768 => {
                nes.nes_mapper.state.mapper245().bank_select = data;
                mapper245_update_banks(nes);
            }
            32769 => {
                let reg: u8 =
                    (nes.nes_mapper.state.mapper245_ref().bank_select as u32 & 0x7_u32) as u8;
                nes.nes_mapper.state.mapper245().bank_values[reg as usize] = data;
                mapper245_update_banks(nes);
            }
            40960 => {
                nes.nes_mapper.state.mapper245().mirroring = (data as u32 & 0x1_u32) as u8;
                if nes.nes_rom.four_screen as i32 == 0_i32 {
                    let mirroring = if nes.nes_mapper.state.mapper245_ref().mirroring != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    };
                    nes_ppu_screen_mirrors(nes, mirroring);
                }
            }
            40961 => {
                nes.nes_mapper.state.mapper245().prg_ram_protect = data;
            }
            49152 => {
                nes.nes_mapper.state.mapper245().irq_latch = data;
            }
            49153 => {
                nes.nes_mapper.state.mapper245().irq_reload = 1_u8;
            }
            57344 => {
                nes.nes_mapper.state.mapper245().irq_enabled = 0_u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            57345 => {
                nes.nes_mapper.state.mapper245().irq_enabled = 1_u8;
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_hsync(nes: &mut nes) {
    unsafe {
        if nes.nes_ppu.mask.show_background() as i32 == 0_i32
            && nes.nes_ppu.mask.show_sprites() as i32 == 0_i32
        {
            return;
        }
        if nes.nes_mapper.state.mapper245_ref().irq_counter as i32 == 0_i32
            || nes.nes_mapper.state.mapper245_ref().irq_reload as i32 != 0
        {
            nes.nes_mapper.state.mapper245().irq_counter =
                nes.nes_mapper.state.mapper245().irq_latch;
        } else {
            nes.nes_mapper.state.mapper245().irq_counter =
                nes.nes_mapper.state.mapper245().irq_counter.wrapping_sub(1);
        }
        if nes.nes_mapper.state.mapper245_ref().irq_counter as i32 == 0_i32
            && nes.nes_mapper.state.mapper245_ref().irq_enabled as i32 != 0
        {
            nes_cpu_irq(nes);
        }
        nes.nes_mapper.state.mapper245().irq_reload = 0_u8;
    }
}
pub(crate) unsafe fn mapper245_state_reapply(nes: &mut nes) {
    unsafe {
        mapper245_update_banks(nes);
    }
}
pub unsafe fn nes_mapper245_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M245Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M245Write);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M245Hsync);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M245StateReapply);
    NES_OK
}
