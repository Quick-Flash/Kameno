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
pub struct mapper249_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub ex_reg: u8,
    pub prg_bank_count: u16,
    pub chr_bank_count: u16,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper249_permute_chr(page: u16) -> u16 {
    (page & 0x3)
        | ((page >> 1) & 0x4)
        | ((page >> 4) & 0x8)
        | ((page >> 2) & 0x10)
        | ((page << 3) & 0x20)
        | ((page << 2) & 0xc0)
}
unsafe fn mapper249_permute_prg(page: u16) -> u16 {
    unsafe {
        if (page as u32) < 0x20_u32 {
            return (page & 0x1) | ((page >> 3) & 0x2) | ((page >> 1) & 0x4) | ((page << 2) & 0x18);
        }
        mapper249_permute_chr((page as u32).wrapping_sub(0x20_u32) as u16)
    }
}
unsafe fn mapper249_update_banks(nes: &mut nes) {
    unsafe {
        let prg_mode = (nes.nes_mapper.state.mapper249_ref().bank_select >> 6) & 1;
        let chr_mode = (nes.nes_mapper.state.mapper249_ref().bank_select >> 7) & 1;
        let last: u16 =
            (nes.nes_mapper.state.mapper249_ref().prg_bank_count as u32).wrapping_sub(1_u32) as u16;
        let slast: u16 =
            (nes.nes_mapper.state.mapper249_ref().prg_bank_count as u32).wrapping_sub(2_u32) as u16;
        let permute = nes.nes_mapper.state.mapper249_ref().ex_reg & 0x2 != 0;
        let mut prg: [u16; 4] = [0; 4];
        if prg_mode as u32 == 0_u32 {
            prg[0_usize] = u16::from(nes.nes_mapper.state.mapper249_ref().bank_values[6])
                % nes.nes_mapper.state.mapper249_ref().prg_bank_count;
            prg[1_usize] = u16::from(nes.nes_mapper.state.mapper249_ref().bank_values[7])
                % nes.nes_mapper.state.mapper249_ref().prg_bank_count;
            prg[2_usize] = slast;
            prg[3_usize] = last;
        } else {
            prg[0_usize] = slast;
            prg[1_usize] = u16::from(nes.nes_mapper.state.mapper249_ref().bank_values[7])
                % nes.nes_mapper.state.mapper249_ref().prg_bank_count;
            prg[2_usize] = u16::from(nes.nes_mapper.state.mapper249_ref().bank_values[6])
                % nes.nes_mapper.state.mapper249_ref().prg_bank_count;
            prg[3_usize] = last;
        }
        let mut i: u8 = 0_u8;
        while (i as u32) < 4_u32 {
            let page: u16 = if permute {
                mapper249_permute_prg(prg[i as usize])
            } else {
                prg[i as usize]
            };
            nes_load_prgrom_8k(
                i,
                page % nes.nes_mapper.state.mapper249_ref().prg_bank_count,
                nes,
            );
            i = i.wrapping_add(1);
        }
        if nes.nes_mapper.state.mapper249_ref().chr_bank_count as u32 == 0_u32 {
            return;
        }
        let mut chr: [u16; 8] = [0; 8];
        if chr_mode as u32 == 0_u32 {
            chr[0_usize] = (nes.nes_mapper.state.mapper249_ref().bank_values[0_usize] as u32
                & 0xfe_u32) as u16;
            chr[1_usize] =
                (nes.nes_mapper.state.mapper249_ref().bank_values[0_usize] as u32 | 0x1_u32) as u16;
            chr[2_usize] = (nes.nes_mapper.state.mapper249_ref().bank_values[1_usize] as u32
                & 0xfe_u32) as u16;
            chr[3_usize] =
                (nes.nes_mapper.state.mapper249_ref().bank_values[1_usize] as u32 | 0x1_u32) as u16;
            chr[4_usize] = nes.nes_mapper.state.mapper249_ref().bank_values[2_usize] as u16;
            chr[5_usize] = nes.nes_mapper.state.mapper249_ref().bank_values[3_usize] as u16;
            chr[6_usize] = nes.nes_mapper.state.mapper249_ref().bank_values[4_usize] as u16;
            chr[7_usize] = nes.nes_mapper.state.mapper249_ref().bank_values[5_usize] as u16;
        } else {
            chr[0_usize] = nes.nes_mapper.state.mapper249_ref().bank_values[2_usize] as u16;
            chr[1_usize] = nes.nes_mapper.state.mapper249_ref().bank_values[3_usize] as u16;
            chr[2_usize] = nes.nes_mapper.state.mapper249_ref().bank_values[4_usize] as u16;
            chr[3_usize] = nes.nes_mapper.state.mapper249_ref().bank_values[5_usize] as u16;
            chr[4_usize] = (nes.nes_mapper.state.mapper249_ref().bank_values[0_usize] as u32
                & 0xfe_u32) as u16;
            chr[5_usize] =
                (nes.nes_mapper.state.mapper249_ref().bank_values[0_usize] as u32 | 0x1_u32) as u16;
            chr[6_usize] = (nes.nes_mapper.state.mapper249_ref().bank_values[1_usize] as u32
                & 0xfe_u32) as u16;
            chr[7_usize] =
                (nes.nes_mapper.state.mapper249_ref().bank_values[1_usize] as u32 | 0x1_u32) as u16;
        }
        let mut i_0: u8 = 0_u8;
        while (i_0 as u32) < 8_u32 {
            let page_0: u16 = if permute {
                mapper249_permute_chr(chr[i_0 as usize])
            } else {
                chr[i_0 as usize]
            };
            nes_load_chrrom_1k(
                i_0,
                page_0 % nes.nes_mapper.state.mapper249_ref().chr_bank_count,
                nes,
            );
            i_0 = i_0.wrapping_add(1);
        }
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper249() = mapper249_t {
            bank_select: 0,
            bank_values: [0, 0, 0, 0, 0, 0, 0, 1],
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            ex_reg: 0,
            prg_bank_count: nes.nes_rom.prg_rom_size.wrapping_mul(2),
            chr_bank_count: (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u16,
        };
        nes.nes_mapper.state.mapper249().ex_reg = 0x2_u8;
        if nes.nes_rom.chr_rom_size as u32 == 0_u32 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        mapper249_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if address as u32 == 0x5000_u32 {
            nes.nes_mapper.state.mapper249().ex_reg = data;
            mapper249_update_banks(nes);
            return;
        }
        match address as u32 & 0xe001_u32 {
            32768 => {
                nes.nes_mapper.state.mapper249().bank_select = data;
                mapper249_update_banks(nes);
            }
            32769 => {
                let reg: u8 =
                    (nes.nes_mapper.state.mapper249_ref().bank_select as u32 & 0x7_u32) as u8;
                nes.nes_mapper.state.mapper249().bank_values[reg as usize] = data;
                mapper249_update_banks(nes);
            }
            40960 => {
                nes.nes_mapper.state.mapper249().mirroring = (data as u32 & 1_u32) as u8;
                if nes.nes_rom.four_screen == 0 {
                    nes_ppu_screen_mirrors(
                        nes,
                        if nes.nes_mapper.state.mapper249_ref().mirroring != 0 {
                            NES_MIRROR_HORIZONTAL
                        } else {
                            NES_MIRROR_VERTICAL
                        },
                    );
                }
            }
            49152 => {
                nes.nes_mapper.state.mapper249().irq_latch = data;
            }
            49153 => {
                nes.nes_mapper.state.mapper249().irq_reload = 1_u8;
            }
            57344 => {
                nes.nes_mapper.state.mapper249().irq_enabled = 0_u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            57345 => {
                nes.nes_mapper.state.mapper249().irq_enabled = 1_u8;
            }
            40961 | _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_hsync(nes: &mut nes) {
    unsafe {
        if !nes.nes_ppu.mask.show_background() && !nes.nes_ppu.mask.show_sprites() {
            return;
        }
        if nes.nes_mapper.state.mapper249_ref().irq_counter == 0
            || nes.nes_mapper.state.mapper249_ref().irq_reload != 0
        {
            nes.nes_mapper.state.mapper249().irq_counter =
                nes.nes_mapper.state.mapper249().irq_latch;
        } else {
            nes.nes_mapper.state.mapper249().irq_counter =
                nes.nes_mapper.state.mapper249().irq_counter.wrapping_sub(1);
        }
        if nes.nes_mapper.state.mapper249_ref().irq_counter == 0
            && nes.nes_mapper.state.mapper249_ref().irq_enabled != 0
        {
            nes_cpu_irq(nes);
        }
        nes.nes_mapper.state.mapper249().irq_reload = 0_u8;
    }
}
pub(crate) unsafe fn nes_mapper_state_reapply(nes: &mut nes) {
    unsafe {
        mapper249_update_banks(nes);
    }
}
pub unsafe fn nes_mapper249_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M249Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M249Write);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M249Hsync);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M249StateReapply);
    NES_OK
}
