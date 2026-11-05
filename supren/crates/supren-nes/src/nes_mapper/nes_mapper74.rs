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
fn state(s: &mut MapperState) -> &mut nes_mapper74_t {
    // SAFETY: see above.
    unsafe { s.mapper74() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &nes_mapper74_t {
    // SAFETY: see above.
    unsafe { s.mapper74_ref() }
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
pub struct nes_mapper74_t {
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
    pub chr_ram: [u8; 2048],
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper74_load_chr1k(nes: &mut nes, slot: u8, bank: u16) {
    if bank == 8 || bank == 9 {
        let slot = usize::from(slot);
        nes.chr_offsets[slot] = u32::from(bank - 8) * 1024;
        nes.nes_ppu.banks.pattern[slot] = crate::nes::PpuPatternBank::Delegated;
    } else if state_ref(&nes.nes_mapper.state).chr_bank_count > 0 {
        nes_load_chrrom_1k(
            slot,
            bank % state_ref(&nes.nes_mapper.state).chr_bank_count,
            nes,
        );
    }
}
unsafe fn mapper74_update_banks(nes: &mut nes) {
    unsafe {
        let m = state_ref(&nes.nes_mapper.state);
        let prg_mode: u8 = (m.bank_select >> 6) & 1;
        let chr_mode: u8 = (m.bank_select >> 7) & 1;
        let last: u16 = (m.prg_bank_count as u32).wrapping_sub(1_u32) as u16;
        let slast: u16 = (m.prg_bank_count as u32).wrapping_sub(2_u32) as u16;
        if prg_mode as u32 == 0_u32 {
            let m = state_ref(&nes.nes_mapper.state);
            nes_load_prgrom_8k(0_u8, u16::from(m.bank_values[6]) % m.prg_bank_count, nes);
            let m = state_ref(&nes.nes_mapper.state);
            nes_load_prgrom_8k(1_u8, u16::from(m.bank_values[7]) % m.prg_bank_count, nes);
            nes_load_prgrom_8k(2_u8, slast, nes);
            nes_load_prgrom_8k(3_u8, last, nes);
        } else {
            nes_load_prgrom_8k(0_u8, slast, nes);
            let m = state_ref(&nes.nes_mapper.state);
            nes_load_prgrom_8k(1_u8, u16::from(m.bank_values[7]) % m.prg_bank_count, nes);
            let m = state_ref(&nes.nes_mapper.state);
            nes_load_prgrom_8k(2_u8, u16::from(m.bank_values[6]) % m.prg_bank_count, nes);
            nes_load_prgrom_8k(3_u8, last, nes);
        }
        if chr_mode as u32 == 0_u32 {
            mapper74_load_chr1k(
                nes,
                0_u8,
                (state_ref(&nes.nes_mapper.state).bank_values[0_usize] as u32 & 0xfe_u32) as u16,
            );
            mapper74_load_chr1k(
                nes,
                1_u8,
                (state_ref(&nes.nes_mapper.state).bank_values[0_usize] as u32 | 0x1_u32) as u16,
            );
            mapper74_load_chr1k(
                nes,
                2_u8,
                (state_ref(&nes.nes_mapper.state).bank_values[1_usize] as u32 & 0xfe_u32) as u16,
            );
            mapper74_load_chr1k(
                nes,
                3_u8,
                (state_ref(&nes.nes_mapper.state).bank_values[1_usize] as u32 | 0x1_u32) as u16,
            );
            mapper74_load_chr1k(
                nes,
                4_u8,
                state_ref(&nes.nes_mapper.state).bank_values[2_usize] as u16,
            );
            mapper74_load_chr1k(
                nes,
                5_u8,
                state_ref(&nes.nes_mapper.state).bank_values[3_usize] as u16,
            );
            mapper74_load_chr1k(
                nes,
                6_u8,
                state_ref(&nes.nes_mapper.state).bank_values[4_usize] as u16,
            );
            mapper74_load_chr1k(
                nes,
                7_u8,
                state_ref(&nes.nes_mapper.state).bank_values[5_usize] as u16,
            );
        } else {
            mapper74_load_chr1k(
                nes,
                0_u8,
                state_ref(&nes.nes_mapper.state).bank_values[2_usize] as u16,
            );
            mapper74_load_chr1k(
                nes,
                1_u8,
                state_ref(&nes.nes_mapper.state).bank_values[3_usize] as u16,
            );
            mapper74_load_chr1k(
                nes,
                2_u8,
                state_ref(&nes.nes_mapper.state).bank_values[4_usize] as u16,
            );
            mapper74_load_chr1k(
                nes,
                3_u8,
                state_ref(&nes.nes_mapper.state).bank_values[5_usize] as u16,
            );
            mapper74_load_chr1k(
                nes,
                4_u8,
                (state_ref(&nes.nes_mapper.state).bank_values[0_usize] as u32 & 0xfe_u32) as u16,
            );
            mapper74_load_chr1k(
                nes,
                5_u8,
                (state_ref(&nes.nes_mapper.state).bank_values[0_usize] as u32 | 0x1_u32) as u16,
            );
            mapper74_load_chr1k(
                nes,
                6_u8,
                (state_ref(&nes.nes_mapper.state).bank_values[1_usize] as u32 & 0xfe_u32) as u16,
            );
            mapper74_load_chr1k(
                nes,
                7_u8,
                (state_ref(&nes.nes_mapper.state).bank_values[1_usize] as u32 | 0x1_u32) as u16,
            );
        };
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = nes_mapper74_t {
            bank_select: 0,
            bank_values: [0; 8],
            mirroring: 0,
            prg_ram_protect: 0,
            irq_latch: 0,
            irq_counter: 0,
            irq_reload: 0,
            irq_enabled: 0,
            prg_bank_count: nes.nes_rom.prg_rom_size.wrapping_mul(2),
            chr_bank_count: nes.nes_rom.chr_rom_size.wrapping_mul(8),
            chr_ram: [0; 2048],
        };
        state(&mut nes.nes_mapper.state).bank_values[7] = 1;
        mapper74_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        match address as u32 & 0xe001_u32 {
            32768 => {
                state(&mut nes.nes_mapper.state).bank_select = data;
                mapper74_update_banks(nes);
            }
            32769 => {
                let m = state(&mut nes.nes_mapper.state);
                let reg: u8 = (m.bank_select as u32 & 0x7_u32) as u8;
                m.bank_values[reg as usize] = data;
                mapper74_update_banks(nes);
            }
            40960 => {
                state(&mut nes.nes_mapper.state).mirroring = (data as u32 & 0x1_u32) as u8;
                if nes.nes_rom.four_screen == 0 {
                    nes_ppu_screen_mirrors(
                        nes,
                        if state_ref(&nes.nes_mapper.state).mirroring != 0 {
                            NES_MIRROR_HORIZONTAL
                        } else {
                            NES_MIRROR_VERTICAL
                        },
                    );
                }
            }
            40961 => {
                state(&mut nes.nes_mapper.state).prg_ram_protect = data;
            }
            49152 => {
                state(&mut nes.nes_mapper.state).irq_latch = data;
            }
            49153 => {
                let m = state(&mut nes.nes_mapper.state);
                m.irq_counter = 0_u8;
                m.irq_reload = 1_u8;
            }
            57344 => {
                state(&mut nes.nes_mapper.state).irq_enabled = 0_u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            57345 => {
                state(&mut nes.nes_mapper.state).irq_enabled = 1_u8;
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_hsync(nes: &mut nes) {
    if !nes.nes_ppu.mask.show_background() && !nes.nes_ppu.mask.show_sprites() {
        return;
    }
    let m = state_ref(&nes.nes_mapper.state);
    if m.irq_counter == 0 || m.irq_reload != 0 {
        let m = state(&mut nes.nes_mapper.state);
        m.irq_counter = m.irq_latch;
        m.irq_reload = 0_u8;
    } else {
        let m = state(&mut nes.nes_mapper.state);
        m.irq_counter = m.irq_counter.wrapping_sub(1);
        let m = state_ref(&nes.nes_mapper.state);
        if m.irq_counter == 0 && m.irq_enabled != 0 {
            nes_cpu_irq(nes);
        }
    };
}
pub(crate) unsafe fn mapper74_state_reapply(nes: &mut nes) {
    unsafe {
        mapper74_update_banks(nes);
    }
}
pub unsafe fn nes_mapper74_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M74Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M74Write);
    nes.nes_mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M74Hsync);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M74StateReapply);
    NES_OK
}
