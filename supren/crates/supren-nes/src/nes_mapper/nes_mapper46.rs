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
fn state(s: &mut MapperState) -> &mut mapper46_reg_t {
    // SAFETY: see above.
    unsafe { s.mapper46() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper46_reg_t {
    // SAFETY: see above.
    unsafe { s.mapper46_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper46_reg_t {
    pub outer_prg: u8,
    pub outer_chr: u8,
    pub inner_prg: u8,
    pub inner_chr: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper46_update(nes: &mut nes) {
    let state = *state_ref(&nes.nes_mapper.state);
    let prg: u16 = (u16::from(state.outer_prg) << 1) | (u16::from(state.inner_prg) & 1);
    let chr: u8 = (state.outer_chr << 1) | (state.inner_chr & 1);
    nes_load_prgrom_32k(0_u8, prg, nes);
    if nes.nes_rom.chr_rom_size != 0 {
        nes_load_chrrom_8k(0_u8, chr as u16, nes);
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper46_reg_t {
            outer_prg: 0,
            outer_chr: 0,
            inner_prg: 0,
            inner_chr: 0,
        };
        mapper46_update(nes);
    }
}
pub(crate) unsafe fn nes_mapper_sram(nes: &mut nes, _address: u16, data: u8) {
    unsafe {
        let m = state(&mut nes.nes_mapper.state);
        m.outer_prg = (data as u32 & 0xf_u32) as u8;
        m.outer_chr = (data >> 4) & 0xf;
        mapper46_update(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, _address: u16, data: u8) {
    unsafe {
        let m = state(&mut nes.nes_mapper.state);
        m.inner_prg = (data as u32 & 0x1_u32) as u8;
        m.inner_chr = (data >> 4) & 1;
        mapper46_update(nes);
    }
}
pub unsafe fn nes_mapper46_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M46Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M46Sram);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M46Write);
    NES_OK
}
