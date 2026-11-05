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
fn state(s: &mut MapperState) -> &mut mapper133_t {
    // SAFETY: see above.
    unsafe { s.mapper133() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper133_t {
    // SAFETY: see above.
    unsafe { s.mapper133_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper133_t {
    pub reg: u8,
    pub prg_bank_count: u8,
    pub chr_bank_count: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper133_update_banks(nes: &mut nes) {
    let reg = state_ref(&nes.nes_mapper.state).reg;
    nes_load_prgrom_32k(0_u8, u16::from((reg >> 2) & 1), nes);
    nes_load_chrrom_8k(0_u8, (reg as u32 & 0x3_u32) as u8 as u16, nes);
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper133_t {
            reg: 0,
            prg_bank_count: (nes.nes_rom.prg_rom_size as u32).wrapping_mul(2_u32) as u8,
            chr_bank_count: (nes.nes_rom.chr_rom_size as u32).wrapping_mul(8_u32) as u8,
        };
        mapper133_update_banks(nes);
    }
}
unsafe fn mapper133_apply(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if address as u32 & 0x6100_u32 != 0x4100_u32 {
            return;
        }
        state(&mut nes.nes_mapper.state).reg = data;
        mapper133_update_banks(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        mapper133_apply(nes, address, data);
    }
}
pub(crate) unsafe fn nes_mapper_apu(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        mapper133_apply(nes, address, data);
    }
}
pub unsafe fn nes_mapper133_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M133Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M133Write);
    nes.nes_mapper.mapper_apu = Some(crate::hooks::ApuHook::M133Apu);
    NES_OK
}
