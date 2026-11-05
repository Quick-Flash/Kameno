/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k};

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper73_register_t {
    // SAFETY: see above.
    unsafe { s.mapper73() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper73_register_t {
    // SAFETY: see above.
    unsafe { s.mapper73_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper73_register_t {
    pub irq_latch: u16,
    pub irq_counter: u16,
    pub irq_enable: u8,
    pub irq_enable_after_ack: u8,
    pub irq_mode: u8,
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    *state(&mut nes.nes_mapper.state) = mapper73_register_t {
        irq_latch: 0,
        irq_counter: 0,
        irq_enable: 0,
        irq_enable_after_ack: 0,
        irq_mode: 0,
    };
    nes_load_prgrom_16k(0, 0, nes);
    nes_load_prgrom_16k(1, nes.nes_rom.prg_rom_size.wrapping_sub(1), nes);
    nes_load_chrrom_8k(0, 0, nes);
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    match address as u32 & 0xf000_u32 {
        32768 => {
            let m = state(&mut nes.nes_mapper.state);
            m.irq_latch =
                (m.irq_latch as u32 & 0xfff0_u32 | (data as u32 & 0xf_u32) as u16 as u32) as u16;
        }
        36864 => {
            let m = state(&mut nes.nes_mapper.state);
            m.irq_latch = (m.irq_latch as u32 & 0xff0f_u32
                | ((data as u32 & 0xf_u32) << 4_i32) as u16 as u32)
                as u16;
        }
        40960 => {
            let m = state(&mut nes.nes_mapper.state);
            m.irq_latch = (m.irq_latch as u32 & 0xf0ff_u32
                | ((data as u32 & 0xf_u32) << 8_i32) as u16 as u32)
                as u16;
        }
        45056 => {
            let m = state(&mut nes.nes_mapper.state);
            m.irq_latch = (m.irq_latch as u32 & 0xfff_u32
                | ((data as u32 & 0xf_u32) << 12_i32) as u16 as u32)
                as u16;
        }
        49152 => {
            let m = state(&mut nes.nes_mapper.state);
            m.irq_enable_after_ack = (data as u32 & 0x1_u32) as u8;
            m.irq_mode = (data >> 2) & 1;
            if data as u32 & 0x2_u32 != 0 {
                let m = state(&mut nes.nes_mapper.state);
                m.irq_enable = 1_u8;
                m.irq_counter = m.irq_latch;
            } else {
                state(&mut nes.nes_mapper.state).irq_enable = 0_u8;
            }
        }
        53248 => {
            let m = state(&mut nes.nes_mapper.state);
            m.irq_enable = m.irq_enable_after_ack;
            nes.nes_cpu.irq_pending = 0_u8;
            if state_ref(&nes.nes_mapper.state).irq_enable_after_ack != 0 {
                let m = state(&mut nes.nes_mapper.state);
                m.irq_counter = m.irq_latch;
            }
        }
        61440 => {
            nes_load_prgrom_16k(0_u8, (data as u32 & 0xf_u32) as u16, nes);
        }
        _ => {}
    };
}
pub(crate) unsafe fn nes_mapper_cpu_clock(nes: &mut nes, cycles: u16) {
    unsafe {
        if state_ref(&nes.nes_mapper.state).irq_enable == 0 {
            return;
        }
        if state_ref(&nes.nes_mapper.state).irq_mode == 0 {
            let lo: u8 = state_ref(&nes.nes_mapper.state).irq_counter as u8;
            if u16::from(lo) <= cycles {
                let m = state(&mut nes.nes_mapper.state);
                m.irq_counter = m.irq_latch;
                m.irq_enable = m.irq_enable_after_ack;
                nes_cpu_irq(nes);
            } else {
                let m = state(&mut nes.nes_mapper.state);
                m.irq_counter = (m.irq_counter & 0xff00) | u16::from(lo.wrapping_sub(cycles as u8));
            }
        } else if state_ref(&nes.nes_mapper.state).irq_counter <= cycles {
            let m = state(&mut nes.nes_mapper.state);
            m.irq_counter = m.irq_latch;
            m.irq_enable = m.irq_enable_after_ack;
            nes_cpu_irq(nes);
        } else {
            state(&mut nes.nes_mapper.state).irq_counter = nes
                .nes_mapper
                .state
                .mapper73()
                .irq_counter
                .wrapping_sub(cycles);
        };
    }
}
pub unsafe fn nes_mapper73_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M73Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M73Write);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M73CpuClock);
    NES_OK
}
