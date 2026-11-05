/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

pub const NES_OK: i32 = 0_i32;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper240;
impl MapperHooks for Mapper240 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        v.load_prgrom_32k(0_u8, 0_u16);
        v.load_chrrom_8k(0_u8, 0_u16);
    }

    fn apu(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if (0x4020..=0x5fff).contains(&address) {
            v.load_prgrom_32k(0_u8, u16::from(data >> 4 & 0xf));
            v.load_chrrom_8k(0_u8, u16::from(data & 0xf));
        }
    }
}
pub fn nes_mapper240_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    NES_OK
}
