/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

pub const NES_OK: i32 = 0_i32;
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper233;
impl MapperHooks for Mapper233 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        v.load_prgrom_32k(0_u8, 0_u16);
        if v.rom.chr_rom_size > 0 {
            v.load_chrrom_8k(0_u8, 0_u16);
        }
    }

    fn write(&mut self, v: &mut MapperView<'_>, _address: u16, data: u8) {
        let bank: u8 = data & 0x1f;
        if data & 0x20 != 0 {
            v.load_prgrom_16k(0_u8, bank as u16);
            v.load_prgrom_16k(1_u8, bank as u16);
        } else {
            v.load_prgrom_32k(0_u8, u16::from(bank >> 1));
        }
        if v.rom.chr_rom_size > 0 {
            v.load_chrrom_8k(0_u8, u16::from((data >> 6) & 1));
        }
    }
}
pub fn nes_mapper233_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    NES_OK
}
