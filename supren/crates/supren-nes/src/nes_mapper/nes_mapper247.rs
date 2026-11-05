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
fn state(s: &mut MapperState) -> &mut mapper247_t {
    // SAFETY: see above.
    unsafe { s.mapper247() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper247_t {
    // SAFETY: see above.
    unsafe { s.mapper247_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper247_t {
    pub reg: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper247_update_banks(nes: &mut nes) {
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
        ((state.reg as i32 >> 2_u32) as u32 & 0x7_u32).wrapping_rem(prg32 as u32) as u16,
        nes,
    );
    nes_load_chrrom_8k(
        0_u8,
        (state.reg as u32 & 0x3_u32).wrapping_rem(chr8 as u32) as u8 as u16,
        nes,
    );
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    let m = state(&mut nes.nes_mapper.state);
    unsafe {
        *m = mapper247_t {
            reg: 0,
            prg_bank_count: (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8,
            chr_bank_count: (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8,
        };
        if m.chr_bank_count as u32 == 0_u32 {
            nes_load_chrrom_8k(0_u8, 0_u16, nes);
        }
        mapper247_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, _address: u16, data: u8) {
    unsafe {
        state(&mut nes.nes_mapper.state).reg = data;
        mapper247_update_banks(nes);
    }
}
pub unsafe fn nes_mapper247_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M247Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M247Write);
    NES_OK
}
