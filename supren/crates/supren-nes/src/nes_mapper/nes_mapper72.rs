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
fn state(s: &mut MapperState) -> &mut Mapper72Registers {
    // SAFETY: see above.
    unsafe { s.mapper72() }
}

#[inline(always)]
fn state_ref(s: &MapperState) -> &Mapper72Registers {
    // SAFETY: see above.
    unsafe { s.mapper72_ref() }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper72Registers {
    pub prg: u8,
    pub chr: u8,
}
pub const NES_OK: i32 = 0_i32;
pub(crate) fn nes_mapper_init(nes: &mut Machine) {
    *state(&mut nes.mapper.state) = Mapper72Registers { prg: 0, chr: 0 };
    nes_load_prgrom_16k(0_u8, 0_u16, nes);
    nes_load_prgrom_16k(1_u8, u16::from(nes.rom.prg_rom_size).wrapping_sub(1), nes);
    if nes.rom.chr_rom_size > 0 {
        nes_load_chrrom_8k(0_u8, 0_u16, nes);
    }
}
pub(crate) fn nes_mapper_write(nes: &mut Machine, _address: u16, data: u8) {
    if data & 0x80 != 0 {
        state(&mut nes.mapper.state).prg = data & 0xf;
        nes_load_prgrom_16k(0_u8, state_ref(&nes.mapper.state).prg as u16, nes);
    }
    if data & 0x40 != 0 {
        state(&mut nes.mapper.state).chr = data & 0xf;
        if nes.rom.chr_rom_size > 0 {
            nes_load_chrrom_8k(0_u8, state_ref(&nes.mapper.state).chr as u16, nes);
        }
    }
}
pub fn nes_mapper72_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::M72Init);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::M72Write);
    NES_OK
}
