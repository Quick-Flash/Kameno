/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper149 {
    pub chr: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper149 {
    fn update(&self, v: &mut MapperView<'_>) {
        if v.rom.chr_rom_size > 0 {
            v.load_chrrom_8k(0_u8, self.chr as u16);
        }
    }
}
impl MapperHooks for Mapper149 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper149 { chr: 0 };
        v.load_prgrom_32k(0_u8, 0_u16);
        v.load_chrrom_8k(0_u8, 0_u16);
        self.update(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, _address: u16, data: u8) {
        self.chr = (data >> 7) & 0x1;
        self.update(v);
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.update(v);
    }
}
pub fn nes_mapper149_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
