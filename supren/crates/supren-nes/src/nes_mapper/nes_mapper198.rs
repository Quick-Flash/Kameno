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
pub struct mapper198_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub ex_regs: [u8; 4],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
    pub wram: [u8; MAPPER198_WRAM_SIZE as usize],
}
pub const NES_OK: i32 = 0_i32;
pub const MAPPER198_WRAM_SIZE: u32 = 0x1000_u32;
unsafe fn mapper198_update_banks(nes: &mut nes) {
    unsafe {
        let chr_mode: u8 = ((nes.nes_mapper.state.mapper198_ref().bank_select as i32 >> 7_i32)
            as u32
            & 1_u32) as u8;
        nes_load_prgrom_8k(
            0_u8,
            nes.nes_mapper.state.mapper198_ref().ex_regs[0_usize] as u16,
            nes,
        );
        nes_load_prgrom_8k(
            1_u8,
            nes.nes_mapper.state.mapper198_ref().ex_regs[1_usize] as u16,
            nes,
        );
        nes_load_prgrom_8k(
            2_u8,
            nes.nes_mapper.state.mapper198_ref().ex_regs[2_usize] as u16,
            nes,
        );
        nes_load_prgrom_8k(
            3_u8,
            nes.nes_mapper.state.mapper198_ref().ex_regs[3_usize] as u16,
            nes,
        );
        if nes.nes_mapper.state.mapper198_ref().chr_bank_count as u32 == 0_u32 {
            return;
        }
        if nes.nes_mapper.state.mapper198_ref().bank_values[0_usize] as u32 == 0_u32
            && nes.nes_mapper.state.mapper198_ref().bank_values[1_usize] as u32 == 0_u32
            && nes.nes_mapper.state.mapper198_ref().bank_values[2_usize] as u32 == 0_u32
            && nes.nes_mapper.state.mapper198_ref().bank_values[3_usize] as u32 == 0_u32
            && nes.nes_mapper.state.mapper198_ref().bank_values[4_usize] as u32 == 0_u32
            && nes.nes_mapper.state.mapper198_ref().bank_values[5_usize] as u32 == 0_u32
        {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
            return;
        }
        if chr_mode as u32 == 0_u32 {
            nes_load_chrrom_1k(
                0_u8,
                (nes.nes_mapper.state.mapper198_ref().bank_values[0_usize] as u32 & 0xfe_u32)
                    .wrapping_rem(nes.nes_mapper.state.mapper198_ref().chr_bank_count as u32)
                    as u16,
                nes,
            );
            nes_load_chrrom_1k(
                1_u8,
                (nes.nes_mapper.state.mapper198_ref().bank_values[0_usize] as u32 | 0x1_u32)
                    .wrapping_rem(nes.nes_mapper.state.mapper198_ref().chr_bank_count as u32)
                    as u16,
                nes,
            );
            nes_load_chrrom_1k(
                2_u8,
                (nes.nes_mapper.state.mapper198_ref().bank_values[1_usize] as u32 & 0xfe_u32)
                    .wrapping_rem(nes.nes_mapper.state.mapper198_ref().chr_bank_count as u32)
                    as u16,
                nes,
            );
            nes_load_chrrom_1k(
                3_u8,
                (nes.nes_mapper.state.mapper198_ref().bank_values[1_usize] as u32 | 0x1_u32)
                    .wrapping_rem(nes.nes_mapper.state.mapper198_ref().chr_bank_count as u32)
                    as u16,
                nes,
            );
            nes_load_chrrom_1k(
                4,
                nes.nes_mapper.state.mapper198_ref().bank_values[2_usize] as u16
                    % nes.nes_mapper.state.mapper198_ref().chr_bank_count,
                nes,
            );
            nes_load_chrrom_1k(
                5,
                nes.nes_mapper.state.mapper198_ref().bank_values[3_usize] as u16
                    % nes.nes_mapper.state.mapper198_ref().chr_bank_count,
                nes,
            );
            nes_load_chrrom_1k(
                6,
                nes.nes_mapper.state.mapper198_ref().bank_values[4_usize] as u16
                    % nes.nes_mapper.state.mapper198_ref().chr_bank_count,
                nes,
            );
            nes_load_chrrom_1k(
                7,
                nes.nes_mapper.state.mapper198_ref().bank_values[5_usize] as u16
                    % nes.nes_mapper.state.mapper198_ref().chr_bank_count,
                nes,
            );
        } else {
            nes_load_chrrom_1k(
                0_u8,
                nes.nes_mapper.state.mapper198_ref().bank_values[2_usize] as u16
                    % nes.nes_mapper.state.mapper198_ref().chr_bank_count,
                nes,
            );
            nes_load_chrrom_1k(
                1_u8,
                nes.nes_mapper.state.mapper198_ref().bank_values[3_usize] as u16
                    % nes.nes_mapper.state.mapper198_ref().chr_bank_count,
                nes,
            );
            nes_load_chrrom_1k(
                2_u8,
                nes.nes_mapper.state.mapper198_ref().bank_values[4_usize] as u16
                    % nes.nes_mapper.state.mapper198_ref().chr_bank_count,
                nes,
            );
            nes_load_chrrom_1k(
                3_u8,
                nes.nes_mapper.state.mapper198_ref().bank_values[5_usize] as u16
                    % nes.nes_mapper.state.mapper198_ref().chr_bank_count,
                nes,
            );
            nes_load_chrrom_1k(
                4_u8,
                (nes.nes_mapper.state.mapper198_ref().bank_values[0_usize] as u32 & 0xfe_u32)
                    .wrapping_rem(nes.nes_mapper.state.mapper198_ref().chr_bank_count as u32)
                    as u16,
                nes,
            );
            nes_load_chrrom_1k(
                5_u8,
                (nes.nes_mapper.state.mapper198_ref().bank_values[0_usize] as u32 | 0x1_u32)
                    .wrapping_rem(nes.nes_mapper.state.mapper198_ref().chr_bank_count as u32)
                    as u16,
                nes,
            );
            nes_load_chrrom_1k(
                6_u8,
                (nes.nes_mapper.state.mapper198_ref().bank_values[1_usize] as u32 & 0xfe_u32)
                    .wrapping_rem(nes.nes_mapper.state.mapper198_ref().chr_bank_count as u32)
                    as u16,
                nes,
            );
            nes_load_chrrom_1k(
                7_u8,
                (nes.nes_mapper.state.mapper198_ref().bank_values[1_usize] as u32 | 0x1_u32)
                    .wrapping_rem(nes.nes_mapper.state.mapper198_ref().chr_bank_count as u32)
                    as u16,
                nes,
            );
        };
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper198() = mapper198_t {
            bank_select: 0,
            bank_values: [0; 8],
            ex_regs: [0; 4],
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            prg_bank_count: 0,
            chr_bank_count: 0,
            wram: [0; MAPPER198_WRAM_SIZE as usize],
        };
        nes.nes_mapper.state.mapper198().prg_bank_count =
            (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u16;
        nes.nes_mapper.state.mapper198().chr_bank_count =
            (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16;
        nes.nes_mapper.state.mapper198().bank_values[6_usize] = 0_u8;
        nes.nes_mapper.state.mapper198().bank_values[7_usize] = 1_u8;
        nes.nes_mapper.state.mapper198().ex_regs[0_usize] = 0_u8;
        nes.nes_mapper.state.mapper198().ex_regs[1_usize] = 1_u8;
        nes.nes_mapper.state.mapper198().ex_regs[2_usize] =
            (if nes.nes_mapper.state.mapper198().prg_bank_count as u32 >= 2_u32 {
                (nes.nes_mapper.state.mapper198().prg_bank_count as u32).wrapping_sub(2_u32)
            } else {
                0_u32
            }) as u8;
        nes.nes_mapper.state.mapper198().ex_regs[3_usize] =
            (if nes.nes_mapper.state.mapper198().prg_bank_count as u32 >= 1_u32 {
                (nes.nes_mapper.state.mapper198().prg_bank_count as u32).wrapping_sub(1_u32)
            } else {
                0_u32
            }) as u8;
        if nes.nes_rom.chr_rom_size as u32 == 0_u32 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        mapper198_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xe001_u32 {
            32768 => {
                nes.nes_mapper.state.mapper198().bank_select = data;
                mapper198_update_banks(nes);
            }
            32769 => {
                let reg: u8 =
                    (nes.nes_mapper.state.mapper198_ref().bank_select as u32 & 0x7_u32) as u8;
                if reg as u32 >= 6_u32 {
                    nes.nes_mapper.state.mapper198().ex_regs
                        [(reg as u32).wrapping_sub(6_u32) as usize] = (data as u32
                        & (if data as u32 >= 0x40_u32 {
                            0x4f_u32
                        } else {
                            0x3f_u32
                        }))
                        as u8;
                } else {
                    nes.nes_mapper.state.mapper198().bank_values[reg as usize] = data;
                }
                mapper198_update_banks(nes);
            }
            40960 => {
                nes.nes_mapper.state.mapper198().mirroring = (data as u32 & 1_u32) as u8;
                if nes.nes_rom.four_screen as i32 == 0_i32 {
                    let mirroring = if nes.nes_mapper.state.mapper198_ref().mirroring != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    };
                    nes_ppu_screen_mirrors(nes, mirroring);
                }
            }
            49152 => {
                nes.nes_mapper.state.mapper198().irq_latch = data;
            }
            49153 => {
                nes.nes_mapper.state.mapper198().irq_reload = 1_u8;
            }
            57344 => {
                nes.nes_mapper.state.mapper198().irq_enabled = 0_u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            57345 => {
                nes.nes_mapper.state.mapper198().irq_enabled = 1_u8;
            }
            _ => {}
        };
    }
}
unsafe fn mapper198_wram_read(nes: &mut nes, address: u16) -> u8 {
    unsafe { nes.nes_mapper.state.mapper198_ref().wram[(address as usize) & 0xfff] }
}
unsafe fn mapper198_wram_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        nes.nes_mapper.state.mapper198().wram[(address as usize) & 0xfff] = data;
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if address as u32 >= 0x5000_u32 && address as u32 <= 0x5fff_u32 {
            mapper198_wram_write(nes, address, data);
        }
    }
}
pub(crate) unsafe fn nes_mapper_read_apu(nes: &mut nes, address: u16) -> u8 {
    unsafe {
        if address as u32 >= 0x5000_u32 && address as u32 <= 0x5fff_u32 {
            return mapper198_wram_read(nes, address);
        }
        0_u8
    }
}
pub(crate) unsafe fn nes_mapper_sram(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        mapper198_wram_write(nes, address, data);
    }
}
pub(crate) unsafe fn nes_mapper_read_sram(nes: &mut nes, address: u16) -> u8 {
    unsafe { mapper198_wram_read(nes, address) }
}
pub(crate) unsafe fn nes_mapper_hsync(nes: &mut nes) {
    unsafe {
        if nes.nes_ppu.mask.show_background() as i32 == 0_i32
            && nes.nes_ppu.mask.show_sprites() as i32 == 0_i32
        {
            return;
        }
        if nes.nes_mapper.state.mapper198_ref().irq_counter as u32 == 0_u32
            || nes.nes_mapper.state.mapper198_ref().irq_reload as i32 != 0
        {
            nes.nes_mapper.state.mapper198().irq_counter =
                nes.nes_mapper.state.mapper198().irq_latch;
        } else {
            nes.nes_mapper.state.mapper198().irq_counter =
                nes.nes_mapper.state.mapper198().irq_counter.wrapping_sub(1);
        }
        if nes.nes_mapper.state.mapper198_ref().irq_counter as u32 == 0_u32
            && nes.nes_mapper.state.mapper198_ref().irq_enabled as i32 != 0
        {
            nes_cpu_irq(nes);
        }
        nes.nes_mapper.state.mapper198().irq_reload = 0_u8;
    }
}
pub(crate) unsafe fn nes_mapper_state_reapply(nes: &mut nes) {
    unsafe {
        mapper198_update_banks(nes);
    }
}
pub unsafe fn nes_mapper198_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M198Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M198Write);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M198Apu);
    nes.nes_mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::M198ReadApu);
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M198Sram);
    nes.nes_mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::M198ReadSram);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M198Hsync);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M198StateReapply);
    NES_OK
}
