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
pub struct mapper12_t {
    pub bank_select: u8,
    pub bank_values: [u8; 8],
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u16,
    pub chr_selection: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper12_chr(nes: &mut nes, slot: u8, mut page: u16) {
    unsafe {
        let state = *nes.nes_mapper.state.mapper12_ref();
        if slot < 4 && state.chr_selection & 0x01 != 0
            || slot >= 4 && state.chr_selection & 0x10 != 0
        {
            page = page.wrapping_add(0x100);
        }
        if state.chr_bank_count != 0 {
            page %= state.chr_bank_count;
        }
        nes_load_chrrom_1k(slot, page, nes);
    }
}
unsafe fn mapper12_update_banks(nes: &mut nes) {
    unsafe {
        let state = *nes.nes_mapper.state.mapper12_ref();
        let prg_mode = state.bank_select & 0x40 == 0;
        let chr_mode = state.bank_select & 0x80 == 0;
        let last = state.prg_bank_count.wrapping_sub(1);
        let slast = state.prg_bank_count.wrapping_sub(2);
        if prg_mode {
            nes_load_prgrom_8k(
                0_u8,
                u16::from(state.bank_values[6]) % u16::from(state.prg_bank_count),
                nes,
            );
            nes_load_prgrom_8k(
                1_u8,
                u16::from(state.bank_values[7]) % u16::from(state.prg_bank_count),
                nes,
            );
            nes_load_prgrom_8k(2_u8, u16::from(slast), nes);
            nes_load_prgrom_8k(3_u8, u16::from(last), nes);
        } else {
            nes_load_prgrom_8k(0_u8, u16::from(slast), nes);
            nes_load_prgrom_8k(
                1_u8,
                u16::from(state.bank_values[7]) % u16::from(state.prg_bank_count),
                nes,
            );
            nes_load_prgrom_8k(
                2_u8,
                u16::from(state.bank_values[6]) % u16::from(state.prg_bank_count),
                nes,
            );
            nes_load_prgrom_8k(3_u8, u16::from(last), nes);
        }
        if state.chr_bank_count == 0 {
            return;
        }
        if chr_mode {
            mapper12_chr(nes, 0_u8, u16::from(state.bank_values[0] & 0xfe));
            mapper12_chr(nes, 1_u8, u16::from(state.bank_values[0] | 0x01));
            mapper12_chr(nes, 2_u8, u16::from(state.bank_values[1] & 0xfe));
            mapper12_chr(nes, 3_u8, u16::from(state.bank_values[1] | 0x01));
            mapper12_chr(nes, 4_u8, state.bank_values[2] as u16);
            mapper12_chr(nes, 5_u8, state.bank_values[3] as u16);
            mapper12_chr(nes, 6_u8, state.bank_values[4] as u16);
            mapper12_chr(nes, 7_u8, state.bank_values[5] as u16);
        } else {
            mapper12_chr(nes, 0_u8, state.bank_values[2] as u16);
            mapper12_chr(nes, 1_u8, state.bank_values[3] as u16);
            mapper12_chr(nes, 2_u8, state.bank_values[4] as u16);
            mapper12_chr(nes, 3_u8, state.bank_values[5] as u16);
            mapper12_chr(nes, 4_u8, u16::from(state.bank_values[0] & 0xfe));
            mapper12_chr(nes, 5_u8, u16::from(state.bank_values[0] | 0x01));
            mapper12_chr(nes, 6_u8, u16::from(state.bank_values[1] & 0xfe));
            mapper12_chr(nes, 7_u8, u16::from(state.bank_values[1] | 0x01));
        };
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        let state = nes.nes_mapper.state.mapper12();
        *state = mapper12_t {
            bank_select: 0,
            bank_values: [0, 0, 0, 0, 0, 0, 0, 1],
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            prg_bank_count: nes
                .nes_rom
                .prg_rom_size
                .wrapping_mul(2)
                .min(u16::from(u8::MAX)) as u8,
            chr_bank_count: nes.nes_rom.chr_rom_size.wrapping_mul(8),
            chr_selection: 0,
        };
        if nes.nes_rom.chr_rom_size == 0 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        mapper12_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address & 0xe001 {
            32768 => {
                nes.nes_mapper.state.mapper12().bank_select = data;
                mapper12_update_banks(nes);
            }
            32769 => {
                let reg = nes.nes_mapper.state.mapper12_ref().bank_select & 0x07;
                nes.nes_mapper.state.mapper12().bank_values[usize::from(reg)] = data;
                mapper12_update_banks(nes);
            }
            40960 => {
                nes.nes_mapper.state.mapper12().mirroring = data & 1;
                if nes.nes_rom.four_screen == 0 {
                    nes_ppu_screen_mirrors(
                        nes,
                        if nes.nes_mapper.state.mapper12_ref().mirroring != 0 {
                            NES_MIRROR_HORIZONTAL
                        } else {
                            NES_MIRROR_VERTICAL
                        },
                    );
                }
            }
            49152 => {
                nes.nes_mapper.state.mapper12().irq_latch = data;
            }
            49153 => {
                nes.nes_mapper.state.mapper12().irq_reload = 1_u8;
            }
            57344 => {
                nes.nes_mapper.state.mapper12().irq_enabled = 0_u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            57345 => {
                nes.nes_mapper.state.mapper12().irq_enabled = 1_u8;
            }
            40961 | _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, _address: u16, data: u8) {
    unsafe {
        nes.nes_mapper.state.mapper12().chr_selection = data;
        mapper12_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_hsync(nes: &mut nes) {
    unsafe {
        if !nes.nes_ppu.mask.show_background() && !nes.nes_ppu.mask.show_sprites() {
            return;
        }
        if nes.nes_mapper.state.mapper12_ref().irq_counter == 0
            || nes.nes_mapper.state.mapper12_ref().irq_reload != 0
        {
            nes.nes_mapper.state.mapper12().irq_counter = nes.nes_mapper.state.mapper12().irq_latch;
        } else {
            nes.nes_mapper.state.mapper12().irq_counter =
                nes.nes_mapper.state.mapper12().irq_counter.wrapping_sub(1);
        }
        if nes.nes_mapper.state.mapper12_ref().irq_counter == 0
            && nes.nes_mapper.state.mapper12_ref().irq_enabled != 0
        {
            nes_cpu_irq(nes);
        }
        nes.nes_mapper.state.mapper12().irq_reload = 0_u8;
    }
}
pub unsafe fn nes_mapper12_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M12Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M12Write);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M12Apu);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M12Hsync);
    NES_OK
}
