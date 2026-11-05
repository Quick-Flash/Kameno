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
fn state(s: &mut MapperState) -> &mut mapper136_t {
    // SAFETY: see above.
    unsafe { s.mapper136() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper136_t {
    // SAFETY: see above.
    unsafe { s.mapper136_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper136_t {
    pub regs: [u8; 8],
    pub reg_sel: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper136_update_banks(nes: &mut nes) {
    let m = *state_ref(&nes.nes_mapper.state);
    let mut prg32: u8 = (m.prg_bank_count as u32).wrapping_div(4_u32) as u8;
    let mut chr8: u8 = (m.chr_bank_count as u32).wrapping_div(8_u32) as u8;
    if prg32 as u32 == 0_u32 {
        prg32 = 1_u8;
    }
    if chr8 as u32 == 0_u32 {
        chr8 = 1_u8;
    }
    nes_load_prgrom_32k(
        0_u8,
        (m.regs[4_usize] as u32 & 0x3_u32).wrapping_rem(prg32 as u32) as u16,
        nes,
    );
    nes_load_chrrom_8k(
        0_u8,
        (m.regs[0_usize] as u32 & 0x7_u32).wrapping_rem(chr8 as u32) as u8 as u16,
        nes,
    );
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper136_t {
            regs: [0; 8],
            reg_sel: 0,
            prg_bank_count: (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8,
            chr_bank_count: (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8,
        };
        mapper136_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, _data: u8) {
    state(&mut nes.nes_mapper.state).reg_sel = (address as u32 & 0x7_u32) as u8;
}
pub(crate) unsafe fn nes_mapper_sram(nes: &mut nes, _address: u16, data: u8) {
    unsafe {
        let m = state(&mut nes.nes_mapper.state);
        m.regs[m.reg_sel as usize] = data;
        mapper136_update_banks(nes);
    }
}
pub unsafe fn nes_mapper136_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M136Init);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M136Apu);
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M136Sram);
    NES_OK
}
