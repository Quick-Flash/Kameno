/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_8k};

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper42_t {
    // SAFETY: see above.
    unsafe { s.mapper42() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper42_t {
    // SAFETY: see above.
    unsafe { s.mapper42_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper42_t {
    pub chr_bank: u8,
    pub prg_bank: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
    pub irq_enable: u8,
    pub irq_counter: u16,
}
pub const NES_OK: i32 = 0_i32;
fn mapper42_update_banks(nes: &mut nes) {
    let state = *state_ref(&nes.nes_mapper.state);
    let last: u8 = state.prg_bank_count.wrapping_sub(1);
    let slast: u8 = (if state.prg_bank_count >= 2 {
        (state.prg_bank_count as u32).wrapping_sub(2_u32)
    } else {
        0_u32
    }) as u8;
    nes_load_prgrom_8k(0_u8, (state.prg_bank % state.prg_bank_count) as u16, nes);
    nes_load_prgrom_8k(1_u8, u16::from(last.wrapping_sub(3)), nes);
    nes_load_prgrom_8k(2_u8, slast as u16, nes);
    nes_load_prgrom_8k(3_u8, last as u16, nes);
    if state.chr_bank_count > 0 {
        let mut chr8: u8 = state.chr_bank_count / 8;
        if chr8 == 0 {
            chr8 = 1_u8;
        }
        nes_load_chrrom_8k(0_u8, (state.chr_bank % chr8) as u16, nes);
    }
}
pub(crate) fn nes_mapper_init(nes: &mut nes) {
    *state(&mut nes.nes_mapper.state) = mapper42_t {
        chr_bank: 0,
        prg_bank: 0,
        prg_bank_count: nes.nes_rom.prg_rom_size.wrapping_mul(2) as u8,
        chr_bank_count: nes.nes_rom.chr_rom_size.wrapping_mul(8) as u8,
        irq_enable: 0,
        irq_counter: 0,
    };
    if state_ref(&nes.nes_mapper.state).chr_bank_count == 0 {
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
    }
    mapper42_update_banks(nes);
}
pub(crate) fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    if address >= 0xe000 {
        let m = state(&mut nes.nes_mapper.state);
        m.chr_bank = data & 0xf;
        m.prg_bank = (data >> 4) & 0xf;
        mapper42_update_banks(nes);
    } else if address >= 0x8000 && address & 0x2000 != 0 {
        if data & 1 != 0 {
            let m = state(&mut nes.nes_mapper.state);
            m.irq_enable = 1_u8;
            m.irq_counter = 0_u16;
        } else {
            state(&mut nes.nes_mapper.state).irq_enable = 0_u8;
            nes.nes_cpu.irq_pending = 0_u8;
        }
    }
}
pub(crate) fn nes_mapper_cpu_clock(nes: &mut nes, cycles: u16) {
    if state_ref(&nes.nes_mapper.state).irq_enable == 0 {
        return;
    }
    // SAFETY: this mapper is selected, so its state variant is active (see `state`).
    state(&mut nes.nes_mapper.state).irq_counter = unsafe { nes.nes_mapper.state.mapper42() }
        .irq_counter
        .wrapping_add(cycles);
    if state_ref(&nes.nes_mapper.state).irq_counter >= 0x8000 {
        let m = state(&mut nes.nes_mapper.state);
        m.irq_counter &= 0x7fff;
        nes_cpu_irq(nes);
    }
}
pub fn nes_mapper42_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M42Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M42Write);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M42CpuClock);
    NES_OK
}
