/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

pub const NES_OK: i32 = 0_i32;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper179;
impl MapperHooks for Mapper179 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        v.load_prgrom_8k(0_u8, 0_u16);
        v.load_prgrom_8k(1_u8, 1_u16);
        v.load_prgrom_8k(2_u8, 2_u16);
        v.load_prgrom_8k(3_u8, 3_u16);
        if v.rom.chr_rom_size > 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
    }

    fn apu(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if address & 0xf000 != 0x5000 {
            return;
        }
        v.load_prgrom_8k(0_u8, u16::from(data & 0x7));
    }
}
pub fn nes_mapper179_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    NES_OK
}
