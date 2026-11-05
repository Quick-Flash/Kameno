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
fn state(s: &mut MapperState) -> &mut mapper41_t {
    // SAFETY: see above.
    unsafe { s.mapper41() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper41_t {
    // SAFETY: see above.
    unsafe { s.mapper41_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper41_t {
    pub outer: u8,
    pub inner_chr: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
fn mapper41_update_banks(nes: &mut nes) {
    let state = *state_ref(&nes.nes_mapper.state);
    let mut prg32: u8 = state.prg_bank_count / 4;
    let mut chr8: u8 = state.chr_bank_count / 8;
    if prg32 == 0 {
        prg32 = 1_u8;
    }
    if chr8 == 0 {
        chr8 = 1_u8;
    }
    let prg: u8 = (state.outer & 0x7) % prg32;
    let chr_outer: u8 = (state.outer >> 3) & 0x7;
    let chr: u8 = (chr_outer as u32)
        .wrapping_mul(4_u32)
        .wrapping_add(if state.outer & 0x40 != 0 {
            state.inner_chr as u32 & 0x3_u32
        } else {
            0_u32
        })
        .wrapping_rem(chr8 as u32) as u8;
    nes_load_prgrom_32k(0_u8, prg as u16, nes);
    nes_load_chrrom_8k(0_u8, chr as u16, nes);
}
pub(crate) fn nes_mapper_init(nes: &mut nes) {
    *state(&mut nes.nes_mapper.state) = mapper41_t {
        outer: 0,
        inner_chr: 0,
        prg_bank_count: nes.nes_rom.prg_rom_size.wrapping_mul(2) as u8,
        chr_bank_count: nes.nes_rom.chr_rom_size.wrapping_mul(8) as u8,
    };
    mapper41_update_banks(nes);
}
pub(crate) fn nes_mapper_sram(nes: &mut nes, address: u16, data: u8) {
    if address <= 0x67ff {
        state(&mut nes.nes_mapper.state).outer = data & 0x7f;
        mapper41_update_banks(nes);
    }
}
pub(crate) fn nes_mapper_write(nes: &mut nes, _address: u16, data: u8) {
    if state_ref(&nes.nes_mapper.state).outer & 0x40 != 0 {
        state(&mut nes.nes_mapper.state).inner_chr = data & 0x3;
        mapper41_update_banks(nes);
    }
}
pub fn nes_mapper41_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M41Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_sram = Some(crate::hooks::SramHook::M41Sram);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M41Write);
    NES_OK
}
