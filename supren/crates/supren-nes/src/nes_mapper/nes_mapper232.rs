/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper232 {
    pub outer: u8,
    pub inner: u8,
}
pub const NES_OK: i32 = 0_i32;
impl Mapper232 {
    fn update(&self, v: &mut MapperView<'_>) {
        let m = &*self;
        let base: u8 = m.outer << 2;
        let inner: u8 = base | m.inner & 0x3;
        let last: u8 = base | 0x3;
        v.load_prgrom_16k(0_u8, inner as u16);
        v.load_prgrom_16k(1_u8, last as u16);
    }
}
impl MapperHooks for Mapper232 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        *self = Mapper232 { outer: 3, inner: 0 };
        self.update(v);
        v.load_chrrom_8k(0_u8, 0_u16);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        let m = &mut *self;
        if address < 0xc000 {
            m.outer = (data >> 3) & 0x3;
        } else {
            m.inner = data & 0x3;
        }
        self.update(v);
    }
}
pub fn nes_mapper232_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_deinit = None;
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
