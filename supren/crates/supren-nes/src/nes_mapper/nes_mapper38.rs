/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

pub const NES_OK: i32 = 0_i32;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper38;
impl MapperHooks for Mapper38 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        v.load_prgrom_32k(0_u8, 0_u16);
        if v.rom.chr_rom_size != 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
    }

    fn sram(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        if address & 0xf000 != 0x7000 {
            return;
        }
        v.load_prgrom_32k(0_u8, u16::from((data >> 2) & 0x3));
        if v.rom.chr_rom_size != 0 {
            v.load_chrrom_8k(0_u8, u16::from(data & 0x3));
        }
    }
}
pub fn nes_mapper38_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_sram = Some(crate::hooks::SramHook::Typed);
    NES_OK
}
