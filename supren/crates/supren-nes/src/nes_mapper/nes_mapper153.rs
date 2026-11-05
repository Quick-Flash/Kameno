/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_1k, nes_load_chrrom_8k, nes_load_prgrom_16k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper153_t {
    // SAFETY: see above.
    unsafe { s.mapper153() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper153_t {
    // SAFETY: see above.
    unsafe { s.mapper153_ref() }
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
pub struct mapper153_t {
    pub chr: [u8; 8],
    pub prg_page: u8,
    pub prg_bank_select: u8,
    pub irq_enabled: u8,
    pub irq_reload_low: u8,
    pub irq_reload_high: u8,
    pub irq_reload_pending: u8,
    pub irq_counter: u16,
    pub irq_reload: u16,
    pub prg_page_count: u16,
    pub chr_bank_count: u16,
}
pub const NES_OK: i32 = 0_i32;
fn mapper153_update_banks(nes: &mut nes) {
    let m = *state_ref(&nes.nes_mapper.state);
    if m.prg_page_count == 0 {
        return;
    }
    let first: u16 = (u16::from(m.prg_page) | u16::from(m.prg_bank_select)) % m.prg_page_count;
    let fixed: u16 = (0xf | u16::from(m.prg_bank_select)) % m.prg_page_count;
    nes_load_prgrom_16k(0_u8, first, nes);
    nes_load_prgrom_16k(1_u8, fixed, nes);
    if m.chr_bank_count > 0 {
        let mut i: u8 = 0_u8;
        while i < 8 {
            nes_load_chrrom_1k(i, u16::from(m.chr[i as usize]) % m.chr_bank_count, nes);
            i = i.wrapping_add(1);
        }
    }
}
fn mapper153_rebuild_prg_bank_select(m: &mut mapper153_t) {
    let mut sel: u8 = 0_u8;
    let mut i: u8 = 0_u8;
    while i < 8 {
        sel |= (m.chr[i as usize] & 0x1) << 4;
        i = i.wrapping_add(1);
    }
    m.prg_bank_select = sel & 0x10;
}
pub(crate) fn nes_mapper_init(nes: &mut nes) {
    *state(&mut nes.nes_mapper.state) = mapper153_t {
        chr: [0; 8],
        prg_page: 0,
        prg_bank_select: 0,
        irq_enabled: 0,
        irq_reload_low: 0,
        irq_reload_high: 0,
        irq_reload_pending: 0,
        irq_counter: 0,
        irq_reload: 0,
        prg_page_count: nes.nes_rom.prg_rom_size,
        chr_bank_count: nes.nes_rom.chr_rom_size.wrapping_mul(8),
    };
    nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
    if nes.nes_rom.chr_rom_size == 0 {
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
    }
    mapper153_rebuild_prg_bank_select(state(&mut nes.nes_mapper.state));
    mapper153_update_banks(nes);
}
pub(crate) fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    if address < 0x8000 {
        return;
    }
    match address & 0xf {
        0..=7 => {
            let m = state(&mut nes.nes_mapper.state);
            m.chr[usize::from(address & 0x7)] = data;
            mapper153_rebuild_prg_bank_select(m);
            mapper153_update_banks(nes);
        }
        8 => {
            state(&mut nes.nes_mapper.state).prg_page = data & 0xf;
            mapper153_update_banks(nes);
        }
        9 => match data & 0x3 {
            0 => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
            }
            1 => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_HORIZONTAL);
            }
            2 => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN0);
            }
            _ => {
                nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN1);
            }
        },
        10 => {
            let m = state(&mut nes.nes_mapper.state);
            m.irq_enabled = data & 0x1;
            m.irq_counter = m.irq_reload;
            nes.nes_cpu.irq_pending = 0_u8;
        }
        11 => {
            let m = state(&mut nes.nes_mapper.state);
            m.irq_reload_low = data;
            m.irq_reload = m.irq_reload & 0xff00 | u16::from(data);
        }
        12 => {
            let m = state(&mut nes.nes_mapper.state);
            m.irq_reload_high = data;
            m.irq_reload = m.irq_reload & 0xff | ((data as u16) << 8);
        }
        13 => {
            state(&mut nes.nes_mapper.state).irq_reload_pending =
                (if data & 0x20 != 0 { 1_u32 } else { 0_u32 }) as u8;
        }
        _ => {}
    };
}
pub(crate) fn nes_mapper_cpu_clock(nes: &mut nes, cycles: u16) {
    if state_ref(&nes.nes_mapper.state).irq_enabled == 0 {
        return;
    }
    if state_ref(&nes.nes_mapper.state).irq_counter <= cycles {
        let m = state(&mut nes.nes_mapper.state);
        m.irq_counter = 0_u16;
        m.irq_enabled = 0_u8;
        nes_cpu_irq(nes);
    } else {
        let m = state(&mut nes.nes_mapper.state);
        m.irq_counter = m.irq_counter.wrapping_sub(cycles);
    };
}
pub(crate) fn nes_mapper_state_reapply(nes: &mut nes) {
    mapper153_rebuild_prg_bank_select(state(&mut nes.nes_mapper.state));
    mapper153_update_banks(nes);
}
pub fn nes_mapper153_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M153Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M153Write);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M153CpuClock);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M153StateReapply);
    NES_OK
}
