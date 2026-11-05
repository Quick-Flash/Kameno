/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper171 {
    pub chr: [u8; 2],
}
pub const NES_OK: i32 = 0_i32;
impl Mapper171 {
    fn apply(&self, v: &mut MapperView<'_>) {
        let chr = self.chr;
        v.load_chrrom_4k(0_u8, chr[0_usize] as u16);
        v.load_chrrom_4k(1_u8, chr[1_usize] as u16);
    }
}
impl MapperHooks for Mapper171 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper171 { chr: [0; 2] };
        v.load_prgrom_32k(0_u8, 0_u16);
        v.load_chrrom_8k(0_u8, 0_u16);
        self.apply(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if address < 0xf000 {
            return;
        }
        let m = &mut *self;
        if address & 0xf080 == 0xf000 {
            m.chr[0_usize] = data;
        } else {
            m.chr[1_usize] = data;
        }
        self.apply(v);
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.apply(v);
    }
}
pub fn nes_mapper171_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    NES_OK
}
