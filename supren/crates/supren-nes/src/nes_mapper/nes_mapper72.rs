/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k};

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut mapper72_reg_t {
    // SAFETY: see above.
    unsafe { s.mapper72() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper72_reg_t {
    // SAFETY: see above.
    unsafe { s.mapper72_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper72_reg_t {
    pub prg: u8,
    pub chr: u8,
}
pub const NES_OK: i32 = 0_i32;
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    *state(&mut nes.nes_mapper.state) = mapper72_reg_t { prg: 0, chr: 0 };
    nes_load_prgrom_16k(0_u8, 0_u16, nes);
    nes_load_prgrom_16k(
        1_u8,
        u16::from(nes.nes_rom.prg_rom_size).wrapping_sub(1),
        nes,
    );
    if nes.nes_rom.chr_rom_size > 0 {
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, _address: u16, data: u8) {
    if data & 0x80 != 0 {
        state(&mut nes.nes_mapper.state).prg = data & 0xf;
        nes_load_prgrom_16k(0_u8, state_ref(&nes.nes_mapper.state).prg as u16, nes);
    }
    if data & 0x40 != 0 {
        state(&mut nes.nes_mapper.state).chr = data & 0xf;
        if nes.nes_rom.chr_rom_size > 0 {
            nes_load_chrrom_8k(0_u8, state_ref(&nes.nes_mapper.state).chr as u16, nes);
        }
    }
}
pub unsafe fn nes_mapper72_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M72Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M72Write);
    NES_OK
}
