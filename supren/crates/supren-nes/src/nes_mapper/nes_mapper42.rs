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
unsafe fn mapper42_update_banks(nes: &mut nes) {
    let state = *state_ref(&nes.nes_mapper.state);
    let last: u8 = (state.prg_bank_count as u32).wrapping_sub(1_u32) as u8;
    let slast: u8 = (if state.prg_bank_count as u32 >= 2_u32 {
        (state.prg_bank_count as u32).wrapping_sub(2_u32)
    } else {
        0_u32
    }) as u8;
    nes_load_prgrom_8k(0_u8, (state.prg_bank % state.prg_bank_count) as u16, nes);
    nes_load_prgrom_8k(1_u8, (last as u32).wrapping_sub(3_u32) as u8 as u16, nes);
    nes_load_prgrom_8k(2_u8, slast as u16, nes);
    nes_load_prgrom_8k(3_u8, last as u16, nes);
    if state.chr_bank_count as u32 > 0_u32 {
        let mut chr8: u8 = (state.chr_bank_count as u32).wrapping_div(8_u32) as u8;
        if chr8 as u32 == 0_u32 {
            chr8 = 1_u8;
        }
        nes_load_chrrom_8k(0_u8, (state.chr_bank % chr8) as u16, nes);
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper42_t {
            chr_bank: 0,
            prg_bank: 0,
            prg_bank_count: (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8,
            chr_bank_count: (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8,
            irq_enable: 0,
            irq_counter: 0,
        };
        if state_ref(&nes.nes_mapper.state).chr_bank_count as u32 == 0_u32 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        mapper42_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if address as u32 >= 0xe000_u32 {
            let m = state(&mut nes.nes_mapper.state);
            m.chr_bank = (data as u32 & 0xf_u32) as u8;
            m.prg_bank = (data >> 4) & 0xf;
            mapper42_update_banks(nes);
        } else if address as u32 >= 0x8000_u32 && address as u32 & 0x2000_u32 != 0 {
            if data as u32 & 1_u32 != 0 {
                let m = state(&mut nes.nes_mapper.state);
                m.irq_enable = 1_u8;
                m.irq_counter = 0_u16;
            } else {
                state(&mut nes.nes_mapper.state).irq_enable = 0_u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
        }
    }
}
pub(crate) unsafe fn nes_mapper_cpu_clock(nes: &mut nes, cycles: u16) {
    unsafe {
        if state_ref(&nes.nes_mapper.state).irq_enable == 0 {
            return;
        }
        state(&mut nes.nes_mapper.state).irq_counter = nes
            .nes_mapper
            .state
            .mapper42()
            .irq_counter
            .wrapping_add(cycles);
        if state_ref(&nes.nes_mapper.state).irq_counter as u32 >= 0x8000_u32 {
            let m = state(&mut nes.nes_mapper.state);
            m.irq_counter = (m.irq_counter as u32 & 0x7fff_u32) as u16;
            nes_cpu_irq(nes);
        }
    }
}
pub unsafe fn nes_mapper42_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M42Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M42Write);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M42CpuClock);
    NES_OK
}
