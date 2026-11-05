/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::Machine;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_prgrom_32k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper189_t {
    // SAFETY: see above.
    unsafe { s.mapper189() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper189_t {
    // SAFETY: see above.
    unsafe { s.mapper189_ref() }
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
pub struct mapper189_t {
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
    pub expreg: u8,
}
pub const NES_OK: i32 = 0_i32;
fn mapper189_update_banks(nes: &mut Machine) {
    let m = *state_ref(&nes.mapper.state);
    let mut prg32_count = m.prg_bank_count / 4;
    if prg32_count == 0 {
        prg32_count = 1_u16;
    }
    nes_load_prgrom_32k(0_u8, (u16::from(m.expreg) & 7) % prg32_count, nes);
    if nes.rom.chr_rom_size == 0 {
        return;
    }
    let chr_mode = (m.bank_select >> 7) & 1;
    if chr_mode == 0 {
        nes_load_chrrom_1k(
            0_u8,
            (u16::from(m.bank_values[0_usize]) & 0xfe) % m.chr_bank_count,
            nes,
        );
        nes_load_chrrom_1k(
            1_u8,
            (u16::from(m.bank_values[0_usize]) | 0x1) % m.chr_bank_count,
            nes,
        );
        nes_load_chrrom_1k(
            2_u8,
            (u16::from(m.bank_values[1_usize]) & 0xfe) % m.chr_bank_count,
            nes,
        );
        nes_load_chrrom_1k(
            3_u8,
            (u16::from(m.bank_values[1_usize]) | 0x1) % m.chr_bank_count,
            nes,
        );
        nes_load_chrrom_1k(4_u8, u16::from(m.bank_values[2]) % m.chr_bank_count, nes);
        nes_load_chrrom_1k(5_u8, u16::from(m.bank_values[3]) % m.chr_bank_count, nes);
        nes_load_chrrom_1k(6_u8, u16::from(m.bank_values[4]) % m.chr_bank_count, nes);
        nes_load_chrrom_1k(7_u8, u16::from(m.bank_values[5]) % m.chr_bank_count, nes);
    } else {
        nes_load_chrrom_1k(0_u8, u16::from(m.bank_values[2]) % m.chr_bank_count, nes);
        nes_load_chrrom_1k(1_u8, u16::from(m.bank_values[3]) % m.chr_bank_count, nes);
        nes_load_chrrom_1k(2_u8, u16::from(m.bank_values[4]) % m.chr_bank_count, nes);
        nes_load_chrrom_1k(3_u8, u16::from(m.bank_values[5]) % m.chr_bank_count, nes);
        nes_load_chrrom_1k(
            4_u8,
            (u16::from(m.bank_values[0_usize]) & 0xfe) % m.chr_bank_count,
            nes,
        );
        nes_load_chrrom_1k(
            5_u8,
            (u16::from(m.bank_values[0_usize]) | 0x1) % m.chr_bank_count,
            nes,
        );
        nes_load_chrrom_1k(
            6_u8,
            (u16::from(m.bank_values[1_usize]) & 0xfe) % m.chr_bank_count,
            nes,
        );
        nes_load_chrrom_1k(
            7_u8,
            (u16::from(m.bank_values[1_usize]) | 0x1) % m.chr_bank_count,
            nes,
        );
    };
}
pub(crate) fn nes_mapper_init(nes: &mut Machine) {
    let m = state(&mut nes.mapper.state);
    *m = mapper189_t {
        bank_select: 0,
        bank_values: [0; 8],
        mirroring: 0,
        prg_ram_protect: 0,
        irq_latch: 0,
        irq_counter: 0,
        irq_reload: 0,
        irq_enabled: 0,
        prg_bank_count: nes.rom.prg_rom_size.wrapping_mul(2),
        chr_bank_count: nes.rom.chr_rom_size.wrapping_mul(8),
        expreg: 0,
    };
    m.bank_values[6] = 0;
    m.bank_values[7] = 1;
    mapper189_update_banks(nes);
}
pub(crate) fn nes_mapper_write(nes: &mut Machine, address: u16, data: u8) {
    match address & 0xe001 {
        32768 => {
            state(&mut nes.mapper.state).bank_select = data;
            mapper189_update_banks(nes);
        }
        32769 => {
            let m = state(&mut nes.mapper.state);
            m.bank_values[usize::from(m.bank_select & 0x7)] = data;
            mapper189_update_banks(nes);
        }
        40960 => {
            state(&mut nes.mapper.state).mirroring = data & 1;
            if nes.rom.four_screen == 0 {
                nes_ppu_screen_mirrors(
                    nes,
                    if state_ref(&nes.mapper.state).mirroring != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    },
                );
            }
        }
        40961 => {
            state(&mut nes.mapper.state).prg_ram_protect = data;
        }
        49152 => {
            state(&mut nes.mapper.state).irq_latch = data;
        }
        49153 => {
            let m = state(&mut nes.mapper.state);
            m.irq_counter = 0_u8;
            m.irq_reload = 1_u8;
        }
        57344 => {
            state(&mut nes.mapper.state).irq_enabled = 0_u8;
            nes.cpu.irq_pending = 0_u8;
        }
        57345 => {
            state(&mut nes.mapper.state).irq_enabled = 1_u8;
        }
        _ => {}
    };
}
pub(crate) fn nes_mapper_apu(nes: &mut Machine, address: u16, data: u8) {
    if address < 0x4120 {
        return;
    }
    state(&mut nes.mapper.state).expreg = data | (data >> 4);
    mapper189_update_banks(nes);
}
pub(crate) fn nes_mapper_sram(nes: &mut Machine, _address: u16, data: u8) {
    state(&mut nes.mapper.state).expreg = data | (data >> 4);
    mapper189_update_banks(nes);
}
pub(crate) fn nes_mapper_hsync(nes: &mut Machine) {
    let m = state_ref(&nes.mapper.state);
    if !nes.ppu.mask.show_background() && !nes.ppu.mask.show_sprites() {
        return;
    }
    if m.irq_counter == 0 || m.irq_reload != 0 {
        let m = state(&mut nes.mapper.state);
        m.irq_counter = m.irq_latch;
        m.irq_reload = 0_u8;
    } else {
        let m = state(&mut nes.mapper.state);
        m.irq_counter = m.irq_counter.wrapping_sub(1);
        if m.irq_counter == 0 && m.irq_enabled != 0 {
            nes_cpu_irq(nes);
        }
    };
}
pub fn nes_mapper189_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::M189Init);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::M189Write);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::M189Apu);
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::M189Sram);
    nes.mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M189Hsync);
    NES_OK
}
