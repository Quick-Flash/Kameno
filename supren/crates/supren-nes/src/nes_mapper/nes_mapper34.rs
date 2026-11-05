/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

pub const NES_OK: i32 = 0_i32;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper34;
impl MapperHooks for Mapper34 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        v.load_prgrom_32k(0_u8, 0_u16);
        v.load_chrrom_8k(0_u8, 0_u16);
    }

    fn write(&mut self, v: &mut MapperView<'_>, _address: u16, data: u8) {
        v.load_prgrom_32k(0_u8, u16::from(data & 0x03));
    }

    fn sram(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        match address {
            32765 => {
                v.load_prgrom_32k(0_u8, u16::from(data & 1));
            }
            32766 => {
                v.load_chrrom_4k(0_u8, u16::from(data & 0x0f));
            }
            32767 => {
                v.load_chrrom_4k(1_u8, u16::from(data & 0x0f));
            }
            _ => {}
        };
    }
}
pub fn nes_mapper34_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::Typed);
    NES_OK
}
