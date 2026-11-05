/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_apu::nes_apu_expansion_write;

use crate::nes_cpu::nes_cpu_irq;
use crate::nes_rom::nes_prg_rom_byte;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_8k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut nes_mapper69_t {
    // SAFETY: see above.
    unsafe { s.mapper69() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &nes_mapper69_t {
    // SAFETY: see above.
    unsafe { s.mapper69_ref() }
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
pub struct nes_mapper69_t {
    pub reg_select: u8,
    pub prg: [u8; 3],
    pub chr: [u8; 8],
    pub prg6_bank: u8,
    pub prg6_ram_en: u8,
    pub irq_timer_en: u8,
    pub irq_counter_en: u8,
    pub irq_counter: u16,
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_APU_EXP_S5B: i32 = 2_i32;
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper69_update_prg(nes: &mut nes) {
    let prg_banks: u16 = u16::from(nes.nes_rom.prg_rom_size).wrapping_mul(2);
    nes_load_prgrom_8k(
        0_u8,
        u16::from(state_ref(&nes.nes_mapper.state).prg[0]) % prg_banks,
        nes,
    );
    nes_load_prgrom_8k(
        1_u8,
        u16::from(state_ref(&nes.nes_mapper.state).prg[1]) % prg_banks,
        nes,
    );
    nes_load_prgrom_8k(
        2_u8,
        u16::from(state_ref(&nes.nes_mapper.state).prg[2]) % prg_banks,
        nes,
    );
    nes_load_prgrom_8k(3_u8, prg_banks.wrapping_sub(1), nes);
}
unsafe fn mapper69_update_chr(nes: &mut nes) {
    if nes.nes_rom.chr_rom_size == 0 {
        return;
    }
    let chr_banks: u16 = u16::from(nes.nes_rom.chr_rom_size).wrapping_mul(8);
    let mut i: u8 = 0;
    while i < 8 {
        nes_load_chrrom_1k(
            i,
            u16::from(state_ref(&nes.nes_mapper.state).chr[i as usize]) % chr_banks,
            nes,
        );
        i += 1;
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = nes_mapper69_t {
            reg_select: 0,
            prg: [0, 1, 2],
            chr: [0, 1, 2, 3, 4, 5, 6, 7],
            prg6_bank: 0,
            prg6_ram_en: 0,
            irq_timer_en: 0,
            irq_counter_en: 0,
            irq_counter: 0,
        };
        if nes.nes_rom.chr_rom_size == 0 {
            nes_load_chrrom_8k(0, 0, nes);
        }
        mapper69_update_prg(nes);
        mapper69_update_chr(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        nes_apu_expansion_write(nes, address, data);
        if address < 0xa000 {
            state(&mut nes.nes_mapper.state).reg_select = data & 0xf;
            return;
        }
        if address >= 0xc000 {
            return;
        }
        match state_ref(&nes.nes_mapper.state).reg_select {
            0..=7 => {
                let m = state(&mut nes.nes_mapper.state);
                m.chr[m.reg_select as usize] = data;
                mapper69_update_chr(nes);
            }
            8 => {
                let m = state(&mut nes.nes_mapper.state);
                m.prg6_bank = (data as u32 & 0x3f_u32) as u8;
                m.prg6_ram_en = (data >> 6) & 1;
            }
            9 => {
                state(&mut nes.nes_mapper.state).prg[0] = data & 0x3f;
                mapper69_update_prg(nes);
            }
            10 => {
                state(&mut nes.nes_mapper.state).prg[1] = data & 0x3f;
                mapper69_update_prg(nes);
            }
            11 => {
                state(&mut nes.nes_mapper.state).prg[2] = data & 0x3f;
                mapper69_update_prg(nes);
            }
            12 => match data & 0x3 {
                0 => {
                    nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
                }
                1 => {
                    nes_ppu_screen_mirrors(nes, NES_MIRROR_HORIZONTAL);
                }
                2 => {
                    nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN0);
                }
                3 => {
                    nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN1);
                }
                _ => {}
            },
            13 => {
                let m = state(&mut nes.nes_mapper.state);
                m.irq_timer_en = (data >> 7) & 1;
                m.irq_counter_en = data & 1;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            14 => {
                let m = state(&mut nes.nes_mapper.state);
                m.irq_counter = (m.irq_counter & 0xff00) | u16::from(data);
            }
            15 => {
                let m = state(&mut nes.nes_mapper.state);
                m.irq_counter = (m.irq_counter & 0x00ff) | (u16::from(data) << 8);
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_read_sram(nes: &mut nes, address: u16) -> u8 {
    if state_ref(&nes.nes_mapper.state).prg6_ram_en != 0 {
        return crate::nes_rom::nes_sram_read(&nes.nes_rom, usize::from(address & 0x1fff))
            .unwrap_or(0xff);
    }
    let prg_8k_count = u32::from(nes.nes_rom.prg_rom_size).wrapping_mul(2);
    if prg_8k_count != 0 {
        let bank = u32::from(state_ref(&nes.nes_mapper.state).prg6_bank) % prg_8k_count;
        return nes_prg_rom_byte(nes, (bank as usize) * 8192 + usize::from(address & 0x1fff))
            .unwrap_or(0xff);
    }
    0xff_u8
}
pub(crate) unsafe fn nes_mapper_cpu_clock(nes: &mut nes, cycles: u16) {
    unsafe {
        if state_ref(&nes.nes_mapper.state).irq_timer_en == 0 {
            return;
        }
        let prev: u16 = state_ref(&nes.nes_mapper.state).irq_counter;
        state(&mut nes.nes_mapper.state).irq_counter = nes
            .nes_mapper
            .state
            .mapper69()
            .irq_counter
            .wrapping_sub(cycles);
        let m = state_ref(&nes.nes_mapper.state);
        if m.irq_counter_en != 0 && m.irq_counter > prev {
            nes_cpu_irq(nes);
        }
    }
}
pub unsafe fn nes_mapper69_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M69Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M69Write);
    nes.nes_mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::M69ReadSram);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M69CpuClock);
    nes.nes_mapper.mapper_audio = NES_APU_EXP_S5B as u8;
    NES_OK
}
