/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_32k};

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper172_t {
    // SAFETY: see above.
    unsafe { s.mapper172() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper172_t {
    // SAFETY: see above.
    unsafe { s.mapper172_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper172_t {
    pub regs: [u8; 4],
    pub reg_sel: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper172_update_banks(nes: &mut nes) {
    let state = *state_ref(&nes.nes_mapper.state);
    let mut prg32: u8 = (state.prg_bank_count as u32).wrapping_div(4_u32) as u8;
    let mut chr8: u8 = (state.chr_bank_count as u32).wrapping_div(8_u32) as u8;
    if prg32 as u32 == 0_u32 {
        prg32 = 1_u8;
    }
    if chr8 as u32 == 0_u32 {
        chr8 = 1_u8;
    }
    nes_load_prgrom_32k(
        0_u8,
        ((state.regs[1_usize] as i32 >> 2_u32) % prg32 as i32) as u16,
        nes,
    );
    nes_load_chrrom_8k(
        0_u8,
        ((state.regs[0_usize] as i32 >> 2_u32) % chr8 as i32) as u8 as u16,
        nes,
    );
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper172_t {
            regs: [0; 4],
            reg_sel: 0,
            prg_bank_count: (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8,
            chr_bank_count: (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8,
        };
        mapper172_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if address as u32 & 0xff_u32 == 0_u32 {
            state(&mut nes.nes_mapper.state).reg_sel = (data as u32 & 0x3_u32) as u8;
        } else if address as u32 & 0xff_u32 == 0x1_u32 {
            let m = state(&mut nes.nes_mapper.state);
            let reg_sel = m.reg_sel;
            m.regs[reg_sel as usize] = (data as u32 ^ 0xff_u32) as u8;
            mapper172_update_banks(nes);
        }
    }
}
pub(crate) unsafe fn nes_mapper_read_apu(nes: &mut nes, _address: u16) -> u8 {
    (state_ref(&nes.nes_mapper.state).regs[0_usize] as u32 ^ 0xff_u32) as u8
}
pub unsafe fn nes_mapper172_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M172Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M172Apu);
    nes.nes_mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::M172ReadApu);
    NES_OK
}
