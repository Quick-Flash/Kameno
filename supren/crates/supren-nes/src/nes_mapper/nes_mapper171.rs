/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::nes;
use crate::nes_mapper::{nes_load_chrrom_4k, nes_load_chrrom_8k, nes_load_prgrom_32k};

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper171_t {
    pub chr: [u8; 2],
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper171_apply(nes: &mut nes) {
    unsafe {
        let chr = nes.nes_mapper.state.mapper171_ref().chr;
        nes_load_chrrom_4k(0_u8, chr[0_usize] as u16, nes);
        nes_load_chrrom_4k(1_u8, chr[1_usize] as u16, nes);
    }
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *nes.nes_mapper.state.mapper171() = mapper171_t { chr: [0; 2] };
        nes_load_prgrom_32k(0_u8, 0_u16, nes);
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
        mapper171_apply(nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    unsafe {
        if (address as u32) < 0xf000_u32 {
            return;
        }
        if address as u32 & 0xf080_u32 == 0xf000_u32 {
            nes.nes_mapper.state.mapper171().chr[0_usize] = data;
        } else {
            nes.nes_mapper.state.mapper171().chr[1_usize] = data;
        }
        mapper171_apply(nes);
    }
}
pub(crate) unsafe fn nes_mapper_state_reapply(nes: &mut nes) {
    unsafe {
        mapper171_apply(nes);
    }
}
pub unsafe fn nes_mapper171_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M171Init);
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M171Write);
    nes.nes_mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::M171StateReapply);
    NES_OK
}
