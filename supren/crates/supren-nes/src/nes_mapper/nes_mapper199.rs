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
pub struct mapper199_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
    pub ex_regs: [u8; 4],
    pub chr_ram: [u8; MAPPER199_CHR_RAM_SIZE as usize],
}
pub const NES_OK: i32 = 0_i32;
pub const MAPPER199_CHR_RAM_SIZE: u32 = 0x2000_u32;
unsafe fn mapper199_load_chr1k(nes: &mut nes, chr_bank_count: u16, slot: u8, page: u16) {
    if (page as u32) < 8_u32 {
        let slot = usize::from(slot);
        nes.chr_offsets[slot] = u32::from(page) * 1024;
        nes.nes_ppu.banks.pattern[slot] = crate::nes::PpuPatternBank::Delegated;
        return;
    }
    if chr_bank_count as u32 > 0_u32 {
        nes_load_chrrom_1k(slot, (page as i32 % chr_bank_count as i32) as u16, nes);
    }
}
unsafe fn mapper199_update_banks(nes: &mut nes) {
    unsafe {
        let m = *nes.nes_mapper.state.mapper199_ref();
        let prg_mode: u8 = ((m.bank_select as i32 >> 6_i32) as u32 & 1_u32) as u8;
        let chr_mode: u8 = ((m.bank_select as i32 >> 7_i32) as u32 & 1_u32) as u8;
        let count: u16 = (if m.prg_bank_count as u32 != 0_u32 {
            m.prg_bank_count as u32
        } else {
            1_u32
        }) as u16;
        let slast: u16 = (if count as u32 >= 2_u32 {
            (count as u32).wrapping_sub(2_u32)
        } else {
            0_u32
        }) as u16;
        if prg_mode as u32 == 0_u32 {
            nes_load_prgrom_8k(
                0_u8,
                (m.bank_values[6_usize] as i32 % count as i32) as u16,
                nes,
            );
            nes_load_prgrom_8k(
                1_u8,
                (m.bank_values[7_usize] as i32 % count as i32) as u16,
                nes,
            );
        } else {
            nes_load_prgrom_8k(
                1_u8,
                (m.bank_values[7_usize] as i32 % count as i32) as u16,
                nes,
            );
            nes_load_prgrom_8k(0_u8, slast, nes);
        }
        nes_load_prgrom_8k(2_u8, m.ex_regs[0_usize] as u16, nes);
        nes_load_prgrom_8k(3_u8, m.ex_regs[1_usize] as u16, nes);
        if chr_mode as u32 == 0_u32 {
            mapper199_load_chr1k(
                nes,
                m.chr_bank_count,
                0_u8,
                (m.bank_values[0_usize] as u32 & 0xfe_u32) as u16,
            );
            mapper199_load_chr1k(nes, m.chr_bank_count, 1_u8, m.ex_regs[2_usize] as u16);
            mapper199_load_chr1k(
                nes,
                m.chr_bank_count,
                2_u8,
                (m.bank_values[1_usize] as u32 & 0xfe_u32) as u16,
            );
            mapper199_load_chr1k(nes, m.chr_bank_count, 3_u8, m.ex_regs[3_usize] as u16);
            mapper199_load_chr1k(nes, m.chr_bank_count, 4_u8, m.bank_values[2_usize] as u16);
            mapper199_load_chr1k(nes, m.chr_bank_count, 5_u8, m.bank_values[3_usize] as u16);
            mapper199_load_chr1k(nes, m.chr_bank_count, 6_u8, m.bank_values[4_usize] as u16);
            mapper199_load_chr1k(nes, m.chr_bank_count, 7_u8, m.bank_values[5_usize] as u16);
        } else {
            mapper199_load_chr1k(nes, m.chr_bank_count, 0_u8, m.bank_values[2_usize] as u16);
            mapper199_load_chr1k(nes, m.chr_bank_count, 1_u8, m.ex_regs[2_usize] as u16);
            mapper199_load_chr1k(nes, m.chr_bank_count, 2_u8, m.bank_values[3_usize] as u16);
            mapper199_load_chr1k(nes, m.chr_bank_count, 3_u8, m.ex_regs[3_usize] as u16);
            mapper199_load_chr1k(
                nes,
                m.chr_bank_count,
                4_u8,
                (m.bank_values[0_usize] as u32 & 0xfe_u32) as u16,
            );
            mapper199_load_chr1k(
                nes,
                m.chr_bank_count,
                5_u8,
                (m.bank_values[0_usize] as u32 | 0x1_u32) as u16,
            );
            mapper199_load_chr1k(
                nes,
                m.chr_bank_count,
                6_u8,
                (m.bank_values[1_usize] as u32 & 0xfe_u32) as u16,
            );
            mapper199_load_chr1k(
                nes,
                m.chr_bank_count,
                7_u8,
                (m.bank_values[1_usize] as u32 | 0x1_u32) as u16,
            );
        };
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper199() = mapper199_t {
            bank_select: 0,
            bank_values: [0; 8],
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            prg_bank_count: 0,
            chr_bank_count: 0,
            ex_regs: [0; 4],
            chr_ram: [0; MAPPER199_CHR_RAM_SIZE as usize],
        };
        nes.nes_mapper.state.mapper199().prg_bank_count =
            (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
        nes.nes_mapper.state.mapper199().chr_bank_count =
            (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
        nes.nes_mapper.state.mapper199().bank_values[6_usize] = 0_u8;
        nes.nes_mapper.state.mapper199().bank_values[7_usize] = 1_u8;
        nes.nes_mapper.state.mapper199().ex_regs[0_usize] = 0xfe_u8;
        nes.nes_mapper.state.mapper199().ex_regs[1_usize] = 0xff_u8;
        nes.nes_mapper.state.mapper199().ex_regs[2_usize] = 1_u8;
        nes.nes_mapper.state.mapper199().ex_regs[3_usize] = 3_u8;
        mapper199_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xe001_u32 {
            32768 => {
                nes.nes_mapper.state.mapper199().bank_select = data;
                mapper199_update_banks(nes);
            }
            32769 => {
                if nes.nes_mapper.state.mapper199_ref().bank_select as u32 & 0x8_u32 != 0 {
                    {
                        let m = nes.nes_mapper.state.mapper199();
                        m.ex_regs[(m.bank_select as u32 & 0x3_u32) as usize] = data;
                    }
                } else {
                    {
                        let m = nes.nes_mapper.state.mapper199();
                        m.bank_values[(m.bank_select as u32 & 0x7_u32) as usize] = data;
                    }
                }
                mapper199_update_banks(nes);
            }
            40960 => {
                nes.nes_mapper.state.mapper199().mirroring = (data as u32 & 0x3_u32) as u8;
                if nes.nes_rom.four_screen as i32 == 0_i32 {
                    static mut table: [u32; 4] = [
                        NES_MIRROR_VERTICAL,
                        NES_MIRROR_HORIZONTAL,
                        NES_MIRROR_ONE_SCREEN0,
                        NES_MIRROR_ONE_SCREEN1,
                    ];
                    let mirror_type =
                        table[nes.nes_mapper.state.mapper199_ref().mirroring as usize];
                    nes_ppu_screen_mirrors(nes, mirror_type);
                }
            }
            49152 => {
                nes.nes_mapper.state.mapper199().irq_latch = data;
            }
            49153 => {
                nes.nes_mapper.state.mapper199().irq_reload = 1_u8;
            }
            57344 => {
                nes.nes_mapper.state.mapper199().irq_enabled = 0_u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            57345 => {
                nes.nes_mapper.state.mapper199().irq_enabled = 1_u8;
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
        if nes.nes_mapper.state.mapper199_ref().irq_counter as u32 == 0_u32
            || nes.nes_mapper.state.mapper199_ref().irq_reload as i32 != 0
        {
            nes.nes_mapper.state.mapper199().irq_counter =
                nes.nes_mapper.state.mapper199().irq_latch;
        } else {
            nes.nes_mapper.state.mapper199().irq_counter =
                nes.nes_mapper.state.mapper199().irq_counter.wrapping_sub(1);
        }
        if nes.nes_mapper.state.mapper199_ref().irq_counter as u32 == 0_u32
            && nes.nes_mapper.state.mapper199_ref().irq_enabled as i32 != 0
        {
            nes_cpu_irq(nes);
        }
        nes.nes_mapper.state.mapper199().irq_reload = 0_u8;
    }
}
pub(crate) unsafe fn nes_mapper_state_reapply(nes: &mut nes) {
    unsafe {
        mapper199_update_banks(nes);
    }
}
pub unsafe fn nes_mapper199_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M199Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M199Write);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M199Hsync);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M199StateReapply);
    NES_OK
}
