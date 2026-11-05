/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

pub const NES_OK: i32 = 0_i32;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper3;
impl MapperHooks for Mapper3 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        v.load_prgrom_16k(0_u8, 0_u16);
        v.load_prgrom_16k(1_u8, v.rom.prg_rom_size.wrapping_sub(1));
        v.load_chrrom_8k(0_u8, 0_u16);
    }

    fn write(&mut self, v: &mut MapperView<'_>, _address: u16, data: u8) {
        if v.rom.chr_rom_size == 0 {
            return;
        }
        v.load_chrrom_8k(0_u8, u16::from(data) % v.rom.chr_rom_size);
    }
}
pub fn nes_mapper3_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
