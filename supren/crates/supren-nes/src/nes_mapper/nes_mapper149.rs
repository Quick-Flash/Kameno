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
fn state(s: &mut MapperState) -> &mut mapper149_register_t {
    // SAFETY: see above.
    unsafe { s.mapper149() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper149_register_t {
    // SAFETY: see above.
    unsafe { s.mapper149_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper149_register_t {
    pub chr: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper149_update(nes: &mut nes) {
    if nes.nes_rom.chr_rom_size as i32 > 0_i32 {
        nes_load_chrrom_8k(0_u8, state_ref(&nes.nes_mapper.state).chr as u16, nes);
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper149_register_t { chr: 0 };
        nes_load_prgrom_32k(0_u8, 0_u16, nes);
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
        mapper149_update(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, _address: u16, data: u8) {
    unsafe {
        state(&mut nes.nes_mapper.state).chr = ((data as i32 >> 7_i32) as u32 & 0x1_u32) as u8;
        mapper149_update(nes);
    }
}
pub(crate) unsafe fn nes_mapper_state_reapply(nes: &mut nes) {
    unsafe {
        mapper149_update(nes);
    }
}
pub unsafe fn nes_mapper149_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M149Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M149Write);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M149StateReapply);
    NES_OK
}
