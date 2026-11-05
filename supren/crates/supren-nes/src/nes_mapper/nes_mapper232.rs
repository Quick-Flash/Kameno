/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::nes::Machine;
use crate::nes_mapper::{nes_load_chrrom_8k, nes_load_prgrom_16k};

use crate::mapper_state::MapperState;

/// This mapper's registers. Its code runs only while it is selected:
/// `nes_load_mapper` selects it before `init`, and its hooks and exported
/// functions are only reached for this mapper.
#[inline(always)]
fn state(s: &mut MapperState) -> &mut Mapper232Registers {
    // SAFETY: see above.
    unsafe { s.mapper232() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &Mapper232Registers {
    // SAFETY: see above.
    unsafe { s.mapper232_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper232Registers {
    pub outer: u8,
    pub inner: u8,
}
pub const NES_OK: i32 = 0_i32;
fn mapper232_update(nes: &mut Machine) {
    let m = state_ref(&nes.mapper.state);
    let base: u8 = m.outer << 2;
    let inner: u8 = base | m.inner & 0x3;
    let last: u8 = base | 0x3;
    nes_load_prgrom_16k(0_u8, inner as u16, nes);
    nes_load_prgrom_16k(1_u8, last as u16, nes);
}
pub(crate) fn nes_mapper_init(nes: &mut Machine) {
    *state(&mut nes.mapper.state) = Mapper232Registers { outer: 3, inner: 0 };
    mapper232_update(nes);
    nes_load_chrrom_8k(0_u8, 0_u16, nes);
}
pub(crate) fn nes_mapper_write(nes: &mut Machine, address: u16, data: u8) {
    let m = state(&mut nes.mapper.state);
    if address < 0xc000 {
        m.outer = (data >> 3) & 0x3;
    } else {
        m.inner = data & 0x3;
    }
    mapper232_update(nes);
}
pub fn nes_mapper232_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::M232Init);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::M232Write);
    NES_OK
}
