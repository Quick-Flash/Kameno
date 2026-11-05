/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::Machine;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_8k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper198_t {
    // SAFETY: see above.
    unsafe { s.mapper198() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper198_t {
    // SAFETY: see above.
    unsafe { s.mapper198_ref() }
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
fn mapper198_update_banks(nes: &mut Machine) {
    let chr_mode: u8 = (state_ref(&nes.mapper.state).bank_select >> 7) & 1;
    nes_load_prgrom_8k(
        0_u8,
        state_ref(&nes.mapper.state).ex_regs[0_usize] as u16,
        nes,
    );
    nes_load_prgrom_8k(
        1_u8,
        state_ref(&nes.mapper.state).ex_regs[1_usize] as u16,
        nes,
    );
    nes_load_prgrom_8k(
        2_u8,
        state_ref(&nes.mapper.state).ex_regs[2_usize] as u16,
        nes,
    );
    nes_load_prgrom_8k(
        3_u8,
        state_ref(&nes.mapper.state).ex_regs[3_usize] as u16,
        nes,
    );
    let m = state_ref(&nes.mapper.state);
    if m.chr_bank_count == 0 {
        return;
    }
    if m.bank_values[0_usize] == 0
        && m.bank_values[1_usize] == 0
        && m.bank_values[2_usize] == 0
        && m.bank_values[3_usize] == 0
        && m.bank_values[4_usize] == 0
        && m.bank_values[5_usize] == 0
    {
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
        return;
    }
    if chr_mode == 0 {
        let m = state_ref(&nes.mapper.state);
        nes_load_chrrom_1k(
            0_u8,
            (u16::from(m.bank_values[0_usize]) & 0xfe) % m.chr_bank_count,
            nes,
        );
        let m = state_ref(&nes.mapper.state);
        nes_load_chrrom_1k(
            1_u8,
            (u16::from(m.bank_values[0_usize]) | 0x1) % m.chr_bank_count,
            nes,
        );
        let m = state_ref(&nes.mapper.state);
        nes_load_chrrom_1k(
            2_u8,
            (u16::from(m.bank_values[1_usize]) & 0xfe) % m.chr_bank_count,
            nes,
        );
        let m = state_ref(&nes.mapper.state);
        nes_load_chrrom_1k(
            3_u8,
            (u16::from(m.bank_values[1_usize]) | 0x1) % m.chr_bank_count,
            nes,
        );
        let m = state_ref(&nes.mapper.state);
        nes_load_chrrom_1k(4, m.bank_values[2_usize] as u16 % m.chr_bank_count, nes);
        let m = state_ref(&nes.mapper.state);
        nes_load_chrrom_1k(5, m.bank_values[3_usize] as u16 % m.chr_bank_count, nes);
        let m = state_ref(&nes.mapper.state);
        nes_load_chrrom_1k(6, m.bank_values[4_usize] as u16 % m.chr_bank_count, nes);
        let m = state_ref(&nes.mapper.state);
        nes_load_chrrom_1k(7, m.bank_values[5_usize] as u16 % m.chr_bank_count, nes);
    } else {
        let m = state_ref(&nes.mapper.state);
        nes_load_chrrom_1k(0_u8, m.bank_values[2_usize] as u16 % m.chr_bank_count, nes);
        let m = state_ref(&nes.mapper.state);
        nes_load_chrrom_1k(1_u8, m.bank_values[3_usize] as u16 % m.chr_bank_count, nes);
        let m = state_ref(&nes.mapper.state);
        nes_load_chrrom_1k(2_u8, m.bank_values[4_usize] as u16 % m.chr_bank_count, nes);
        let m = state_ref(&nes.mapper.state);
        nes_load_chrrom_1k(3_u8, m.bank_values[5_usize] as u16 % m.chr_bank_count, nes);
        let m = state_ref(&nes.mapper.state);
        nes_load_chrrom_1k(
            4_u8,
            (u16::from(m.bank_values[0_usize]) & 0xfe) % m.chr_bank_count,
            nes,
        );
        let m = state_ref(&nes.mapper.state);
        nes_load_chrrom_1k(
            5_u8,
            (u16::from(m.bank_values[0_usize]) | 0x1) % m.chr_bank_count,
            nes,
        );
        let m = state_ref(&nes.mapper.state);
        nes_load_chrrom_1k(
            6_u8,
            (u16::from(m.bank_values[1_usize]) & 0xfe) % m.chr_bank_count,
            nes,
        );
        let m = state_ref(&nes.mapper.state);
        nes_load_chrrom_1k(
            7_u8,
            (u16::from(m.bank_values[1_usize]) | 0x1) % m.chr_bank_count,
            nes,
        );
    };
}
pub(crate) fn nes_mapper_init(nes: &mut Machine) {
    let m = state(&mut nes.mapper.state);
    *m = mapper198_t {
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
    m.prg_bank_count = nes.rom.prg_rom_size.wrapping_mul(2);
    m.chr_bank_count = nes.rom.chr_rom_size.wrapping_mul(8);
    m.bank_values[6_usize] = 0_u8;
    m.bank_values[7_usize] = 1_u8;
    m.ex_regs[0_usize] = 0_u8;
    m.ex_regs[1_usize] = 1_u8;
    m.ex_regs[2_usize] = (if m.prg_bank_count >= 2 {
        (m.prg_bank_count as u32).wrapping_sub(2_u32)
    } else {
        0_u32
    }) as u8;
    m.ex_regs[3_usize] = (if m.prg_bank_count >= 1 {
        (m.prg_bank_count as u32).wrapping_sub(1_u32)
    } else {
        0_u32
    }) as u8;
    if nes.rom.chr_rom_size == 0 {
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
    }
    mapper198_update_banks(nes);
}
pub(crate) fn nes_mapper_write(nes: &mut Machine, address: u16, data: u8) {
    let m = state(&mut nes.mapper.state);
    match address & 0xe001 {
        32768 => {
            m.bank_select = data;
            mapper198_update_banks(nes);
        }
        32769 => {
            let reg: u8 = m.bank_select & 0x7;
            if reg >= 6 {
                m.ex_regs[(reg as u32).wrapping_sub(6_u32) as usize] =
                    (data as u32 & (if data >= 0x40 { 0x4f_u32 } else { 0x3f_u32 })) as u8;
            } else {
                m.bank_values[reg as usize] = data;
            }
            mapper198_update_banks(nes);
        }
        40960 => {
            m.mirroring = data & 1;
            if nes.rom.four_screen == 0 {
                let mirroring = if m.mirroring != 0 {
                    NES_MIRROR_HORIZONTAL
                } else {
                    NES_MIRROR_VERTICAL
                };
                nes_ppu_screen_mirrors(nes, mirroring);
            }
        }
        49152 => {
            m.irq_latch = data;
        }
        49153 => {
            m.irq_reload = 1_u8;
        }
        57344 => {
            m.irq_enabled = 0_u8;
            nes.cpu.irq_pending = 0_u8;
        }
        57345 => {
            m.irq_enabled = 1_u8;
        }
        _ => {}
    };
}
fn mapper198_wram_read(nes: &mut Machine, address: u16) -> u8 {
    state_ref(&nes.mapper.state).wram[(address as usize) & 0xfff]
}
fn mapper198_wram_write(nes: &mut Machine, address: u16, data: u8) {
    state(&mut nes.mapper.state).wram[(address as usize) & 0xfff] = data;
}
pub(crate) fn nes_mapper_apu(nes: &mut Machine, address: u16, data: u8) {
    if (0x5000..=0x5fff).contains(&address) {
        mapper198_wram_write(nes, address, data);
    }
}
pub(crate) fn nes_mapper_read_apu(nes: &mut Machine, address: u16) -> u8 {
    if (0x5000..=0x5fff).contains(&address) {
        return mapper198_wram_read(nes, address);
    }
    0_u8
}
pub(crate) fn nes_mapper_sram(nes: &mut Machine, address: u16, data: u8) {
    mapper198_wram_write(nes, address, data);
}
pub(crate) fn nes_mapper_read_sram(nes: &mut Machine, address: u16) -> u8 {
    mapper198_wram_read(nes, address)
}
pub(crate) fn nes_mapper_hsync(nes: &mut Machine) {
    if nes.ppu.mask.show_background() as i32 == 0_i32 && nes.ppu.mask.show_sprites() as i32 == 0_i32
    {
        return;
    }
    let m = state_ref(&nes.mapper.state);
    if m.irq_counter == 0 || m.irq_reload != 0 {
        let m = state(&mut nes.mapper.state);
        m.irq_counter = m.irq_latch;
    } else {
        let m = state(&mut nes.mapper.state);
        m.irq_counter = m.irq_counter.wrapping_sub(1);
    }
    let m = state_ref(&nes.mapper.state);
    if m.irq_counter == 0 && m.irq_enabled != 0 {
        nes_cpu_irq(nes);
    }
    state(&mut nes.mapper.state).irq_reload = 0_u8;
}
pub(crate) fn nes_mapper_state_reapply(nes: &mut Machine) {
    mapper198_update_banks(nes);
}
pub fn nes_mapper198_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::M198Init);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::M198Write);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::M198Apu);
    nes.mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::M198ReadApu);
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::M198Sram);
    nes.mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::M198ReadSram);
    nes.mapper.mapper_hsync = Some(crate::hooks::HsyncHook::M198Hsync);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M198StateReapply);
    NES_OK
}
