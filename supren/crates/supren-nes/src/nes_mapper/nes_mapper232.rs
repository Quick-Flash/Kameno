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
fn state(s: &mut MapperState) -> &mut mapper232_reg_t {
    // SAFETY: see above.
    unsafe { s.mapper232() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &mapper232_reg_t {
    // SAFETY: see above.
    unsafe { s.mapper232_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct mapper232_reg_t {
    pub outer: u8,
    pub inner: u8,
}
pub const NES_OK: i32 = 0_i32;
unsafe fn mapper232_update(nes: &mut nes) {
    let m = state_ref(&nes.nes_mapper.state);
    let base: u8 = ((m.outer as i32) << 2_i32) as u8;
    let inner: u8 = (base as u32 | m.inner as u32 & 0x3_u32) as u8;
    let last: u8 = (base as u32 | 0x3_u32) as u8;
    nes_load_prgrom_16k(0_u8, inner as u16, nes);
    nes_load_prgrom_16k(1_u8, last as u16, nes);
}
pub(crate) unsafe fn nes_mapper_init(nes: &mut nes) {
    unsafe {
        *state(&mut nes.nes_mapper.state) = mapper232_reg_t { outer: 3, inner: 0 };
        mapper232_update(nes);
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
    }
}
pub(crate) unsafe fn nes_mapper_write(nes: &mut nes, address: u16, data: u8) {
    let m = state(&mut nes.nes_mapper.state);
    unsafe {
        if (address as u32) < 0xc000_u32 {
            m.outer = ((data as i32 >> 3_i32) as u32 & 0x3_u32) as u8;
        } else {
            m.inner = (data as u32 & 0x3_u32) as u8;
        }
        mapper232_update(nes);
    }
}
pub unsafe fn nes_mapper232_init(nes: &mut nes) -> i32 {
    nes.nes_mapper.mapper_init = Some(crate::hooks::InitHook::M232Init);
    nes.nes_mapper.mapper_deinit = None;
    nes.nes_mapper.mapper_write = Some(crate::hooks::WriteHook::M232Write);
    NES_OK
}
