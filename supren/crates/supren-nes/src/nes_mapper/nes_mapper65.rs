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
fn state(s: &mut MapperState) -> &mut nes_mapper65_t {
    // SAFETY: see above.
    unsafe { s.mapper65() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &nes_mapper65_t {
    // SAFETY: see above.
    unsafe { s.mapper65_ref() }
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
pub struct nes_mapper65_t {
    pub prg: [u8; 3],
    pub chr: [u8; 8],
    pub irq_enable: u8,
    pub irq_counter: i32,
    pub irq_reload: u16,
}
pub const NES_OK: i32 = 0_i32;
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = nes_mapper65_t {
            prg: [0; 3],
            chr: [0; 8],
            irq_enable: 0,
            irq_counter: 0,
            irq_reload: 0,
        };
        let num_8k = nes.nes_rom.prg_rom_size.wrapping_mul(2);
        state(&mut nes.nes_mapper.state).prg[2_usize] = (num_8k as u32).wrapping_sub(2_u32) as u8;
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
        nes_load_prgrom_8k(3_u8, num_8k.wrapping_sub(1), nes);
        let mut i: u8 = 0_u8;
        while i < 8 {
            state(&mut nes.nes_mapper.state).chr[i as usize] = 0_u8;
            nes_load_chrrom_1k(
                i,
                state_ref(&nes.nes_mapper.state).chr[i as usize] as u16,
                nes,
            );
            i = i.wrapping_add(1);
        }
        let mirror_type = if nes.nes_rom.mirroring_type != 0 {
            NES_MIRROR_VERTICAL
        } else {
            NES_MIRROR_HORIZONTAL
        };
        nes_ppu_screen_mirrors(nes, mirror_type);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        let num_8k = nes.nes_rom.prg_rom_size.wrapping_mul(2);
        if address & 0xfff8 == 0xb000 {
            let slot = (address & 7) as u8;
            state(&mut nes.nes_mapper.state).chr[slot as usize] = data;
            nes_load_chrrom_1k(slot, data as u16, nes);
            return;
        }
        match address {
            32768 => {
                state(&mut nes.nes_mapper.state).prg[0_usize] = data;
                nes_load_prgrom_8k(0_u8, u16::from(data) % num_8k, nes);
            }
            36865 => {
                nes_ppu_screen_mirrors(
                    nes,
                    if data & 0x80 != 0 {
                        NES_MIRROR_HORIZONTAL
                    } else {
                        NES_MIRROR_VERTICAL
                    },
                );
            }
            36867 => {
                state(&mut nes.nes_mapper.state).irq_enable = (if data as u32 & 0x80_u32 != 0 {
                    1_u32
                } else {
                    0_u32
                }) as u8;
                nes.nes_cpu.irq_pending = 0_u8;
            }
            36868 => {
                let m = state(&mut nes.nes_mapper.state);
                m.irq_counter = i32::from(m.irq_reload);
            }
            36869 => {
                let m = state(&mut nes.nes_mapper.state);
                m.irq_reload = (m.irq_reload & 0x00ff) | (u16::from(data) << 8);
            }
            36870 => {
                let m = state(&mut nes.nes_mapper.state);
                m.irq_reload = (m.irq_reload & 0xff00) | u16::from(data);
            }
            40960 => {
                state(&mut nes.nes_mapper.state).prg[1_usize] = data;
                nes_load_prgrom_8k(1_u8, u16::from(data) % num_8k, nes);
            }
            49152 => {
                state(&mut nes.nes_mapper.state).prg[2_usize] = data;
                nes_load_prgrom_8k(2_u8, u16::from(data) % num_8k, nes);
            }
            _ => {}
        };
    }
}
pub(crate) unsafe fn nes_mapper_cpu_clock(nes: &mut nes, cycles: u16) {
    if state_ref(&nes.nes_mapper.state).irq_enable == 0 {
        return;
    }
    state(&mut nes.nes_mapper.state).irq_counter -= cycles as i32;
    if state_ref(&nes.nes_mapper.state).irq_counter < -(4_i32) {
        let m = state(&mut nes.nes_mapper.state);
        m.irq_enable = 0_u8;
        m.irq_counter = -(1_i32);
        nes_cpu_irq(nes);
    }
}
pub unsafe fn nes_mapper65_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M65Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M65Write);
    nes.nes_mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::M65CpuClock);
    NES_OK
}
