/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{
    nes_load_chrrom_1k, nes_load_prgrom_8k, nes_load_prgrom_16k, nes_load_prgrom_32k,
};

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
pub struct nes_mapper115_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub prg_ram_protect: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_reg: u8,
    pub chr_reg: u8,
    pub protection_reg: u8,
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper115_load_chr1k(nes: &mut nes, chr_bank_count: u16, slot: u8, bank: u8) {
    unsafe {
        let page: u16 =
            u16::from(bank) | (u16::from(nes.nes_mapper.state.mapper115_ref().chr_reg) << 8);
        if chr_bank_count > 0 {
            nes_load_chrrom_1k(slot, page % chr_bank_count, nes);
        }
    }
}
unsafe fn mapper115_update_banks(nes: &mut nes) {
    unsafe {
        let prg_mode: u8 = (nes.nes_mapper.state.mapper115_ref().bank_select >> 6) & 1;
        let chr_mode: u8 = (nes.nes_mapper.state.mapper115_ref().bank_select >> 7) & 1;
        let prg_count: u16 = (if nes.nes_mapper.state.mapper115_ref().prg_bank_count as u32 != 0_u32
        {
            nes.nes_mapper.state.mapper115_ref().prg_bank_count as u32
        } else {
            1_u32
        }) as u16;
        let last: u16 = (prg_count as u32).wrapping_sub(1_u32) as u16;
        let slast: u16 = (if prg_count as u32 >= 2_u32 {
            (prg_count as u32).wrapping_sub(2_u32)
        } else {
            0_u32
        }) as u16;
        if prg_mode as u32 == 0_u32 {
            nes_load_prgrom_8k(
                0_u8,
                u16::from(nes.nes_mapper.state.mapper115_ref().bank_values[6]) % prg_count,
                nes,
            );
            nes_load_prgrom_8k(
                1_u8,
                u16::from(nes.nes_mapper.state.mapper115_ref().bank_values[7]) % prg_count,
                nes,
            );
            nes_load_prgrom_8k(2_u8, slast, nes);
            nes_load_prgrom_8k(3_u8, last, nes);
        } else {
            nes_load_prgrom_8k(0_u8, slast, nes);
            nes_load_prgrom_8k(
                1_u8,
                u16::from(nes.nes_mapper.state.mapper115_ref().bank_values[7]) % prg_count,
                nes,
            );
            nes_load_prgrom_8k(
                2_u8,
                u16::from(nes.nes_mapper.state.mapper115_ref().bank_values[6]) % prg_count,
                nes,
            );
            nes_load_prgrom_8k(3_u8, last, nes);
        }
        if nes.nes_mapper.state.mapper115_ref().prg_reg as u32 & 0x80_u32 != 0 {
            if nes.nes_mapper.state.mapper115_ref().prg_reg as u32 & 0x20_u32 != 0 {
                nes_load_prgrom_32k(
                    0_u8,
                    u16::from((nes.nes_mapper.state.mapper115_ref().prg_reg & 0xf) >> 1),
                    nes,
                );
            } else {
                nes_load_prgrom_16k(
                    0_u8,
                    (nes.nes_mapper.state.mapper115_ref().prg_reg as u32 & 0xf_u32) as u16,
                    nes,
                );
                nes_load_prgrom_16k(
                    1_u8,
                    (nes.nes_mapper.state.mapper115_ref().prg_reg as u32 & 0xf_u32) as u16,
                    nes,
                );
            }
        }
        if chr_mode as u32 == 0_u32 {
            mapper115_load_chr1k(
                nes,
                nes.nes_mapper.state.mapper115_ref().chr_bank_count,
                0_u8,
                (nes.nes_mapper.state.mapper115_ref().bank_values[0_usize] as u32 & 0xfe_u32) as u8,
            );
            mapper115_load_chr1k(
                nes,
                nes.nes_mapper.state.mapper115_ref().chr_bank_count,
                1_u8,
                (nes.nes_mapper.state.mapper115_ref().bank_values[0_usize] as u32 | 0x1_u32) as u8,
            );
            mapper115_load_chr1k(
                nes,
                nes.nes_mapper.state.mapper115_ref().chr_bank_count,
                2_u8,
                (nes.nes_mapper.state.mapper115_ref().bank_values[1_usize] as u32 & 0xfe_u32) as u8,
            );
            mapper115_load_chr1k(
                nes,
                nes.nes_mapper.state.mapper115_ref().chr_bank_count,
                3_u8,
                (nes.nes_mapper.state.mapper115_ref().bank_values[1_usize] as u32 | 0x1_u32) as u8,
            );
            mapper115_load_chr1k(
                nes,
                nes.nes_mapper.state.mapper115_ref().chr_bank_count,
                4_u8,
                nes.nes_mapper.state.mapper115_ref().bank_values[2_usize],
            );
            mapper115_load_chr1k(
                nes,
                nes.nes_mapper.state.mapper115_ref().chr_bank_count,
                5_u8,
                nes.nes_mapper.state.mapper115_ref().bank_values[3_usize],
            );
            mapper115_load_chr1k(
                nes,
                nes.nes_mapper.state.mapper115_ref().chr_bank_count,
                6_u8,
                nes.nes_mapper.state.mapper115_ref().bank_values[4_usize],
            );
            mapper115_load_chr1k(
                nes,
                nes.nes_mapper.state.mapper115_ref().chr_bank_count,
                7_u8,
                nes.nes_mapper.state.mapper115_ref().bank_values[5_usize],
            );
        } else {
            mapper115_load_chr1k(
                nes,
                nes.nes_mapper.state.mapper115_ref().chr_bank_count,
                0_u8,
                nes.nes_mapper.state.mapper115_ref().bank_values[2_usize],
            );
            mapper115_load_chr1k(
                nes,
                nes.nes_mapper.state.mapper115_ref().chr_bank_count,
                1_u8,
                nes.nes_mapper.state.mapper115_ref().bank_values[3_usize],
            );
            mapper115_load_chr1k(
                nes,
                nes.nes_mapper.state.mapper115_ref().chr_bank_count,
                2_u8,
                nes.nes_mapper.state.mapper115_ref().bank_values[4_usize],
            );
            mapper115_load_chr1k(
                nes,
                nes.nes_mapper.state.mapper115_ref().chr_bank_count,
                3_u8,
                nes.nes_mapper.state.mapper115_ref().bank_values[5_usize],
            );
            mapper115_load_chr1k(
                nes,
                nes.nes_mapper.state.mapper115_ref().chr_bank_count,
                4_u8,
                (nes.nes_mapper.state.mapper115_ref().bank_values[0_usize] as u32 & 0xfe_u32) as u8,
            );
            mapper115_load_chr1k(
                nes,
                nes.nes_mapper.state.mapper115_ref().chr_bank_count,
                5_u8,
                (nes.nes_mapper.state.mapper115_ref().bank_values[0_usize] as u32 | 0x1_u32) as u8,
            );
            mapper115_load_chr1k(
                nes,
                nes.nes_mapper.state.mapper115_ref().chr_bank_count,
                6_u8,
                (nes.nes_mapper.state.mapper115_ref().bank_values[1_usize] as u32 & 0xfe_u32) as u8,
            );
            mapper115_load_chr1k(
                nes,
                nes.nes_mapper.state.mapper115_ref().chr_bank_count,
                7_u8,
                (nes.nes_mapper.state.mapper115_ref().bank_values[1_usize] as u32 | 0x1_u32) as u8,
            );
        };
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper115() = nes_mapper115_t {
            bank_select: 0,
            bank_values: [0; 8],
            mirroring: 0,
            prg_ram_protect: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            prg_reg: 0,
            chr_reg: 0,
            protection_reg: 0,
            prg_bank_count: nes.nes_rom.prg_rom_size.wrapping_mul(2),
            chr_bank_count: nes.nes_rom.chr_rom_size.wrapping_mul(8),
        };
        nes.nes_mapper.state.mapper115().bank_values[6] = 0;
        nes.nes_mapper.state.mapper115().bank_values[7] = 1;
        mapper115_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xe001_u32 {
            32768 => {
                nes.nes_mapper.state.mapper115().bank_select = data;
                mapper115_update_banks(nes);
            }
            32769 => {
                let reg: u8 =
                    (nes.nes_mapper.state.mapper115_ref().bank_select as u32 & 0x7_u32) as u8;
                nes.nes_mapper.state.mapper115().bank_values[reg as usize] = data;
                mapper115_update_banks(nes);
            }
            40960 => {
                nes.nes_mapper.state.mapper115().mirroring = (data as u32 & 0x1_u32) as u8;
                if nes.nes_rom.four_screen == 0 {
                    nes_ppu_screen_mirrors(
                        nes,
                        if nes.nes_mapper.state.mapper115_ref().mirroring != 0 {
                            NES_MIRROR_HORIZONTAL
                        } else {
                            NES_MIRROR_VERTICAL
                        },
                    );
                }
            }
            40961 => {
                nes.nes_mapper.state.mapper115().prg_ram_protect = data;
            }
            49152 => {
                nes.nes_mapper.state.mapper115().irq_latch = data;
            }
            49153 => {
                nes.nes_mapper.state.mapper115().irq_reload = 1_u8;
            }
            57344 => {
                nes.nes_mapper.state.mapper115().irq_enabled = 0_u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            57345 => {
                nes.nes_mapper.state.mapper115().irq_enabled = 1_u8;
            }
            _ => {}
        };
    }
}
unsafe fn mapper115_write_extension(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if (address as u32) < 0x4100_u32 {
            return;
        }
        if address as u32 == 0x5080_u32 {
            nes.nes_mapper.state.mapper115().protection_reg = data;
            return;
        }
        if address as u32 & 0x1_u32 != 0 {
            nes.nes_mapper.state.mapper115().chr_reg = (data as u32 & 0x1_u32) as u8;
        } else {
            nes.nes_mapper.state.mapper115().prg_reg = data;
        }
        mapper115_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        mapper115_write_extension(nes, address, data);
    }
}
pub(crate) unsafe fn nes_mapper_sram(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        mapper115_write_extension(nes, address, data);
    }
}
pub(crate) unsafe fn nes_mapper_read_apu(nes: &mut nes, address: u16) -> u8 {
    unsafe {
        if address as u32 >= 0x5000_u32 && address as u32 <= 0x5fff_u32 {
            return nes.nes_mapper.state.mapper115_ref().protection_reg;
        }
        0_u8
    }
}
pub(crate) unsafe fn nes_mapper_read_sram(nes: &mut nes, address: u16) -> u8 {
    unsafe { nes_mapper_read_apu(nes, address) }
}
pub(crate) unsafe fn nes_mapper_hsync(nes: &mut nes) {
    unsafe {
        if !nes.nes_ppu.mask.show_background() && !nes.nes_ppu.mask.show_sprites() {
            return;
        }
        if nes.nes_mapper.state.mapper115_ref().irq_counter == 0
            || nes.nes_mapper.state.mapper115_ref().irq_reload != 0
        {
            nes.nes_mapper.state.mapper115().irq_counter =
                nes.nes_mapper.state.mapper115().irq_latch;
        } else {
            nes.nes_mapper.state.mapper115().irq_counter =
                nes.nes_mapper.state.mapper115().irq_counter.wrapping_sub(1);
        }
        if nes.nes_mapper.state.mapper115_ref().irq_counter == 0
            && nes.nes_mapper.state.mapper115_ref().irq_enabled != 0
        {
            nes_cpu_irq(nes);
        }
        nes.nes_mapper.state.mapper115().irq_reload = 0_u8;
    }
}
pub(crate) unsafe fn mapper115_state_reapply(nes: &mut nes) {
    unsafe {
        mapper115_update_banks(nes);
    }
}
pub unsafe fn nes_mapper115_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M115Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M115Write);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M115Hsync);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M115Apu);
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M115Sram);
    nes.nes_mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::M115ReadApu);
    nes.nes_mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::M115ReadSram);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M115StateReapply);
    NES_OK
}
