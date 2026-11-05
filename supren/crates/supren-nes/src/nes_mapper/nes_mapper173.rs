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
fn state(s: &mut MapperState) -> &mut mapper173_t {
    // SAFETY: see above.
    unsafe { s.mapper173() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper173_t {
    // SAFETY: see above.
    unsafe { s.mapper173_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper173_t {
    pub regs: [u8; 4],
    pub reg_sel: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
fn mapper173_update_banks(nes: &mut nes) {
    let state = *state_ref(&nes.nes_mapper.state);
    let mut prg32: u8 = state.prg_bank_count / 4;
    let mut chr8: u8 = state.chr_bank_count / 8;
    if prg32 == 0 {
        prg32 = 1_u8;
    }
    if chr8 == 0 {
        chr8 = 1_u8;
    }
    nes_load_prgrom_32k(0_u8, u16::from((state.regs[1_usize] >> 2) % prg32), nes);
    nes_load_chrrom_8k(0_u8, u16::from((state.regs[0_usize] >> 2) % chr8), nes);
}
pub(crate) fn nes_mapper_init(nes: &mut nes) {
    *state(&mut nes.nes_mapper.state) = mapper173_t {
        regs: [0; 4],
        reg_sel: 0,
        prg_bank_count: nes.nes_rom.prg_rom_size.wrapping_mul(2) as u8,
        chr_bank_count: nes.nes_rom.chr_rom_size.wrapping_mul(8) as u8,
    };
    mapper173_update_banks(nes);
}
pub(crate) fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    if address & 0xff == 0 {
        state(&mut nes.nes_mapper.state).reg_sel = data & 0x3;
    } else if address & 0xff == 0x1 {
        let d: u8 = data.rotate_right(1);
        let m = state(&mut nes.nes_mapper.state);
        let reg_sel = m.reg_sel;
        m.regs[reg_sel as usize] = d;
        mapper173_update_banks(nes);
    }
}
pub(crate) fn nes_mapper_read_apu(nes: &mut nes, _address: u16) -> u8 {
    let d: u8 = state_ref(&nes.nes_mapper.state).regs[0_usize];
    d.rotate_left(1)
}
pub fn nes_mapper173_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M173Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M173Apu);
    nes.nes_mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::M173ReadApu);
    NES_OK
}
