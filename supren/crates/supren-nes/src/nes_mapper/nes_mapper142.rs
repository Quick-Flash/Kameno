/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;
use crate::nes_rom::nes_prg_rom_byte;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_8k};

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper142_t {
    // SAFETY: see above.
    unsafe { s.mapper142() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper142_t {
    // SAFETY: see above.
    unsafe { s.mapper142_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper142_t {
    pub irq_reload: u16,
    pub irq_counter: u16,
    pub irq_control: u8,
    pub selected: u8,
    pub prg: [u8; 4],
    pub use_rom: u8,
    pub sram: [u8; 0x2000],
}
pub const NES_OK: i32 = 0_i32;
fn mapper142_apply(nes: &mut nes) {
    let total_8k: u16 = nes.nes_rom.prg_rom_size.wrapping_mul(2);
    let last_8k: u16 = (if total_8k != 0 {
        total_8k.wrapping_sub(1) as u32
    } else {
        0_u32
    }) as u16;
    nes_load_prgrom_8k(
        0_u8,
        state_ref(&nes.nes_mapper.state).prg[0_usize] as u16,
        nes,
    );
    nes_load_prgrom_8k(
        1_u8,
        state_ref(&nes.nes_mapper.state).prg[1_usize] as u16,
        nes,
    );
    nes_load_prgrom_8k(
        2_u8,
        state_ref(&nes.nes_mapper.state).prg[2_usize] as u16,
        nes,
    );
    nes_load_prgrom_8k(3_u8, last_8k, nes);
}
pub(crate) fn nes_mapper_init(nes: &mut nes) {
    let state = state(&mut nes.nes_mapper.state);
    state.irq_reload = 0;
    state.irq_counter = 0;
    state.irq_control = 0;
    state.selected = 0xff;
    state.prg = [0; 4];
    state.use_rom = 0;
    nes_load_chrrom_8k(0_u8, 0_u16, nes);
    mapper142_apply(nes);
}
pub(crate) fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    match address & 0xf000 {
        32768 => {
            let m = state(&mut nes.nes_mapper.state);
            m.irq_reload = m.irq_reload & 0xfff0 | u16::from(data) & 0xf;
        }
        36864 => {
            let m = state(&mut nes.nes_mapper.state);
            m.irq_reload = m.irq_reload & 0xff0f | (u16::from(data & 0xf) << 4);
        }
        40960 => {
            let m = state(&mut nes.nes_mapper.state);
            m.irq_reload = m.irq_reload & 0xf0ff | (u16::from(data & 0xf) << 8);
        }
        45056 => {
            let m = state(&mut nes.nes_mapper.state);
            m.irq_reload = m.irq_reload & 0xfff | (u16::from(data & 0xf) << 12);
        }
        49152 => {
            let m = state(&mut nes.nes_mapper.state);
            m.irq_control = data;
            if m.irq_control & 0x2 != 0 {
                m.irq_counter = m.irq_reload;
            }
            nes.nes_cpu.irq_pending = 0_u8;
        }
        53248 => {
            nes.nes_cpu.irq_pending = 0_u8;
        }
        57344 => {
            state(&mut nes.nes_mapper.state).selected = (data & 0x7).wrapping_sub(1);
        }
        61440 => {
            let m = state(&mut nes.nes_mapper.state);
            match m.selected {
                0..=3 => {
                    m.prg[m.selected as usize] = m.prg[m.selected as usize] & 0x10 | data & 0xf;
                }
                4 => {
                    m.use_rom = data & 0x4;
                }
                _ => {}
            }
            mapper142_apply(nes);
        }
        _ => {}
    };
}
pub(crate) fn nes_mapper_read_sram(nes: &mut nes, address: u16) -> u8 {
    let m = state_ref(&nes.nes_mapper.state);
    if m.use_rom == 0 {
        return m.sram[usize::from(address & 0x1fff)];
    }
    let total_8k: u16 = nes.nes_rom.prg_rom_size.wrapping_mul(2);
    let mut page: u16 = u16::from(state_ref(&nes.nes_mapper.state).prg[3_usize] & 0x1f);
    if total_8k != 0 && page >= total_8k {
        page %= total_8k;
    }
    nes_prg_rom_byte(
        nes,
        usize::from(page) * 8192 + usize::from(address & 0x1fff),
    )
    .unwrap_or(0)
}
pub(crate) fn nes_mapper_cpu_clock(nes: &mut nes, cycles: u16) {
    let m = state_ref(&nes.nes_mapper.state);
    if m.irq_control & 0x2 == 0 || cycles == 0 {
        return;
    }
    let next: u32 = (m.irq_counter as u32).wrapping_add(cycles as u32);
    if next >= 0xffff_u32 {
        let m = state(&mut nes.nes_mapper.state);
        m.irq_counter = m.irq_reload;
        m.irq_control &= 0xfd;
        nes_cpu_irq(nes);
    } else {
        state(&mut nes.nes_mapper.state).irq_counter = next as u16;
    };
}
pub(crate) fn nes_mapper_state_reapply(nes: &mut nes) {
    mapper142_apply(nes);
}
pub fn nes_mapper142_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M142Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M142Write);
    nes.nes_mapper.mapper_read_sram = Some(crate::hooks::ReadSramHook::M142ReadSram);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M142CpuClock);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M142StateReapply);
    NES_OK
}
