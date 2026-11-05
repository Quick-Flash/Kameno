/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_cpu::nes_cpu_irq;

use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k, nes_load_prgrom_32k};

use crate::nes_ppu::nes_ppu_screen_mirrors;

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper105_t {
    // SAFETY: see above.
    unsafe { s.mapper105() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper105_t {
    // SAFETY: see above.
    unsafe { s.mapper105_ref() }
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
pub struct mapper105_t {
    pub shift: u8,
    pub shift_count: u8,
    pub regs: [u8; 4],
    pub irq_counter: u32,
    pub irq_enabled: u8,
    pub init_state: u8,
    pub prg16_count: u16,
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_OK: i32 = 0_i32;
pub const MAPPER105_IRQ_PERIOD: u32 = 0x20000000_u32;
pub(crate) unsafe fn nes_mapper_deinit(nes: &mut nes) {
    let _ = nes;
}
unsafe fn mapper105_update_banks(nes: &mut nes) {
    unsafe {
        let m = state(&mut nes.nes_mapper.state);
        if m.init_state as u32 == 0_u32 && m.regs[1] as u32 & 0x10_u32 == 0 {
            m.init_state = 1_u8;
        } else if m.init_state as u32 == 1_u32 && m.regs[1] as u32 & 0x10_u32 != 0 {
            m.init_state = 2_u8;
        }
        if state_ref(&nes.nes_mapper.state).regs[1_usize] as u32 & 0x10_u32 != 0 {
            let m = state(&mut nes.nes_mapper.state);
            m.irq_enabled = 0_u8;
            m.irq_counter = 0_u32;
            nes.nes_cpu.irq_pending = 0_u8;
        } else {
            state(&mut nes.nes_mapper.state).irq_enabled = 1_u8;
        }
        if (state_ref(&nes.nes_mapper.state).init_state as u32) < 2_u32 {
            nes_load_prgrom_32k(0_u8, 0_u16, nes);
        } else if state_ref(&nes.nes_mapper.state).regs[1_usize] as u32 & 0x8_u32 != 0 {
            let m = state_ref(&nes.nes_mapper.state);
            let prg_reg: u8 = (m.regs[3_usize] as u32 & 0x7_u32 | 0x8_u32) as u8;
            let prg_mode = (m.regs[0] >> 2) & 0x3;
            match prg_mode {
                0 | 1 => {
                    nes_load_prgrom_32k(0_u8, ((prg_reg as u32 & 0xe_u32) >> 1_u32) as u16, nes);
                }
                2 => {
                    nes_load_prgrom_16k(
                        0_u8,
                        (0x8_u32).wrapping_rem(state_ref(&nes.nes_mapper.state).prg16_count as u32)
                            as u16,
                        nes,
                    );
                    nes_load_prgrom_16k(
                        1,
                        u16::from(prg_reg) % state_ref(&nes.nes_mapper.state).prg16_count,
                        nes,
                    );
                }
                _ => {
                    nes_load_prgrom_16k(
                        0,
                        u16::from(prg_reg) % state_ref(&nes.nes_mapper.state).prg16_count,
                        nes,
                    );
                    nes_load_prgrom_16k(
                        1_u8,
                        (state_ref(&nes.nes_mapper.state).prg16_count as u32).wrapping_sub(1_u32)
                            as u16,
                        nes,
                    );
                }
            }
        } else {
            nes_load_prgrom_32k(
                0_u8,
                ((state_ref(&nes.nes_mapper.state).regs[1_usize] as u32 & 0x6_u32) >> 1_u32) as u16,
                nes,
            );
        }
        if nes.nes_rom.four_screen == 0 {
            match state_ref(&nes.nes_mapper.state).regs[0_usize] as u32 & 0x3_u32 {
                0 => {
                    nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN0);
                }
                1 => {
                    nes_ppu_screen_mirrors(nes, NES_MIRROR_ONE_SCREEN1);
                }
                2 => {
                    nes_ppu_screen_mirrors(nes, NES_MIRROR_VERTICAL);
                }
                _ => {
                    nes_ppu_screen_mirrors(nes, NES_MIRROR_HORIZONTAL);
                }
            }
        }
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper105_t {
            shift: 0,
            shift_count: 0,
            regs: [0xc, 0x10, 0, 0],
            irq_counter: 0,
            irq_enabled: 0,
            init_state: 0,
            prg16_count: nes.nes_rom.prg_rom_size.max(1),
        };
        mapper105_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if data as u32 & 0x80_u32 != 0 {
            let m = state(&mut nes.nes_mapper.state);
            m.shift = 0_u8;
            m.shift_count = 0_u8;
            m.regs[0_usize] = (m.regs[0_usize] as u32 | 0xc_u32) as u8;
            mapper105_update_banks(nes);
            return;
        }
        let m = state(&mut nes.nes_mapper.state);
        m.shift = (m.shift >> 1) | ((data & 1) << 4);
        m.shift_count = m.shift_count.wrapping_add(1);
        if state_ref(&nes.nes_mapper.state).shift_count as u32 == 5_u32 {
            let reg = ((address >> 13) & 0x3) as u8;
            let m = state(&mut nes.nes_mapper.state);
            m.regs[reg as usize] = (m.shift as u32 & 0x1f_u32) as u8;
            m.shift = 0_u8;
            m.shift_count = 0_u8;
            mapper105_update_banks(nes);
        }
    }
}
pub(crate) unsafe fn nes_mapper_cpu_clock(nes: &mut nes, cycles: u16) {
    unsafe {
        if state_ref(&nes.nes_mapper.state).irq_enabled == 0 {
            return;
        }
        state(&mut nes.nes_mapper.state).irq_counter = nes
            .nes_mapper
            .state
            .mapper105()
            .irq_counter
            .wrapping_add(cycles as u32);
        if state_ref(&nes.nes_mapper.state).irq_counter >= MAPPER105_IRQ_PERIOD {
            state(&mut nes.nes_mapper.state).irq_enabled = 0_u8;
            nes_cpu_irq(nes);
        }
    }
}
pub unsafe fn nes_mapper105_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M105Init);
    nes.nes_mapper.mapper_deinit = Some(crate::hooks::DeinitHook::M105Deinit);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M105Write);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M105CpuClock);
    NES_OK
}
