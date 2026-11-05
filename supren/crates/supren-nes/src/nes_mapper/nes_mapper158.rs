/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_8k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper158_t {
    // SAFETY: see above.
    unsafe { s.mapper158() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper158_t {
    // SAFETY: see above.
    unsafe { s.mapper158_ref() }
}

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
pub struct mapper158_t {
    pub bank_select: u8,
    pub bank_values: [u8; 12],
    pub prg_bank_f: u8,
    pub mirroring: u8,
    pub irq_latch: u8,
    pub irq_counter: u8,
    pub irq_reload: u8,
    pub irq_enabled: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper158_update_banks(nes: &mut nes) {
    unsafe {
        let m = *state_ref(&nes.nes_mapper.state);
        let mut prg8: u8 = m.prg_bank_count;
        if prg8 == 0 {
            prg8 = 1_u8;
        }
        let mut chr: u8 = m.chr_bank_count;
        if chr == 0 {
            chr = 1_u8;
        }
        let prg_mode = (m.bank_select >> 6) & 1;
        if prg_mode == 0 {
            nes_load_prgrom_8k(0_u8, u16::from(m.bank_values[6] % prg8), nes);
            nes_load_prgrom_8k(1_u8, u16::from(m.bank_values[7] % prg8), nes);
            nes_load_prgrom_8k(2_u8, u16::from(m.prg_bank_f % prg8), nes);
            nes_load_prgrom_8k(
                3_u8,
                (prg8 as u32).wrapping_sub(1_u32).wrapping_rem(prg8 as u32) as u8 as u16,
                nes,
            );
        } else {
            nes_load_prgrom_8k(0_u8, u16::from(m.prg_bank_f % prg8), nes);
            nes_load_prgrom_8k(1_u8, u16::from(m.bank_values[7] % prg8), nes);
            nes_load_prgrom_8k(2_u8, u16::from(m.bank_values[6] % prg8), nes);
            nes_load_prgrom_8k(
                3_u8,
                (prg8 as u32).wrapping_sub(1_u32).wrapping_rem(prg8 as u32) as u8 as u16,
                nes,
            );
        }
        let chr_mode = (m.bank_select >> 7) & 1;
        if chr_mode == 0 {
            nes_load_chrrom_1k(
                0_u8,
                (m.bank_values[0_usize] as u32 & 0xfe_u32).wrapping_rem(chr as u32) as u8 as u16,
                nes,
            );
            nes_load_chrrom_1k(
                1_u8,
                (m.bank_values[0_usize] as u32 | 0x1_u32).wrapping_rem(chr as u32) as u8 as u16,
                nes,
            );
            nes_load_chrrom_1k(
                2_u8,
                (m.bank_values[1_usize] as u32 & 0xfe_u32).wrapping_rem(chr as u32) as u8 as u16,
                nes,
            );
            nes_load_chrrom_1k(
                3_u8,
                (m.bank_values[1_usize] as u32 | 0x1_u32).wrapping_rem(chr as u32) as u8 as u16,
                nes,
            );
            nes_load_chrrom_1k(4_u8, u16::from(m.bank_values[2] % chr), nes);
            nes_load_chrrom_1k(5_u8, u16::from(m.bank_values[3] % chr), nes);
            nes_load_chrrom_1k(6_u8, u16::from(m.bank_values[4] % chr), nes);
            nes_load_chrrom_1k(7_u8, u16::from(m.bank_values[5] % chr), nes);
        } else {
            nes_load_chrrom_1k(0_u8, u16::from(m.bank_values[2] % chr), nes);
            nes_load_chrrom_1k(1_u8, u16::from(m.bank_values[3] % chr), nes);
            nes_load_chrrom_1k(2_u8, u16::from(m.bank_values[4] % chr), nes);
            nes_load_chrrom_1k(3_u8, u16::from(m.bank_values[5] % chr), nes);
            nes_load_chrrom_1k(
                4_u8,
                (m.bank_values[0_usize] as u32 & 0xfe_u32).wrapping_rem(chr as u32) as u8 as u16,
                nes,
            );
            nes_load_chrrom_1k(
                5_u8,
                (m.bank_values[0_usize] as u32 | 0x1_u32).wrapping_rem(chr as u32) as u8 as u16,
                nes,
            );
            nes_load_chrrom_1k(
                6_u8,
                (m.bank_values[1_usize] as u32 & 0xfe_u32).wrapping_rem(chr as u32) as u8 as u16,
                nes,
            );
            nes_load_chrrom_1k(
                7_u8,
                (m.bank_values[1_usize] as u32 | 0x1_u32).wrapping_rem(chr as u32) as u8 as u16,
                nes,
            );
        }
        if nes.nes_rom.four_screen == 0 {
            nes_ppu_screen_mirrors(
                nes,
                if m.mirroring != 0 {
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
        *state(&mut nes.nes_mapper.state) = mapper158_t {
            bank_select: 0,
            bank_values: [0; 12],
            prg_bank_f: 0,
            mirroring: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            prg_bank_count: (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8,
            chr_bank_count: (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8,
        };
        state(&mut nes.nes_mapper.state).prg_bank_f = nes
            .nes_mapper
            .state
            .mapper158()
            .prg_bank_count
            .wrapping_sub(2);
        mapper158_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        let m = state(&mut nes.nes_mapper.state);
        match address as u32 & 0xe001_u32 {
            32768 => {
                m.bank_select = data;
                mapper158_update_banks(nes);
            }
            32769 => {
                if m.bank_select as u32 & 0xf_u32 == 0xf_u32 {
                    m.prg_bank_f = data;
                } else if (m.bank_select as u32 & 0xf_u32) < 10_u32 {
                    m.bank_values[(m.bank_select as u32 & 0xf_u32) as usize] = data;
                }
                mapper158_update_banks(nes);
            }
            40960 => {
                m.mirroring = (data as u32 & 0x1_u32) as u8;
                mapper158_update_banks(nes);
            }
            49152 => {
                m.irq_latch = data;
            }
            49153 => {
                m.irq_reload = 1_u8;
            }
            57344 => {
                m.irq_enabled = 0_u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            57345 => {
                m.irq_enabled = 1_u8;
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_hsync(nes: &mut nes) {
    let m = state(&mut nes.nes_mapper.state);
    if m.irq_reload != 0 || m.irq_counter == 0 {
        m.irq_counter = m.irq_latch;
        m.irq_reload = 0_u8;
    } else {
        m.irq_counter = m.irq_counter.wrapping_sub(1);
    }
    if m.irq_counter == 0 && m.irq_enabled != 0 {
        nes_cpu_irq(nes);
    }
}
pub unsafe fn nes_mapper158_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M158Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M158Write);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M158Hsync);
    NES_OK
}
